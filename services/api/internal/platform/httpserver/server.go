package httpserver

import (
	"context"
	"fmt"
	"net/http"
	"time"

	"github.com/go-chi/chi/v5"
	"github.com/go-chi/chi/v5/middleware"
	"github.com/go-chi/cors"
	"go.uber.org/zap"

	"github.com/qaspa-org/qaspa/services/api/internal/platform/config"
)

type Server struct {
	router      *chi.Mux
	httpServer  *http.Server
	logger      *zap.Logger
	config      *config.Config
	rateLimiter *RateLimiter
}

func NewServer(cfg *config.Config, logger *zap.Logger) *Server {
	r := chi.NewRouter()

	// Global middleware
	r.Use(middleware.RequestID)
	// No middleware.RealIP: RemoteAddr must stay the socket peer so forwarding headers cannot rotate the
	// rate-limit identity (see peerIP).
	r.Use(middleware.Recoverer)
	r.Use(RequestLogger(logger))
	r.Use(SecurityHeaders)

	// CORS
	r.Use(cors.Handler(cors.Options{
		AllowedOrigins:   cfg.CORS.AllowedOrigins,
		AllowedMethods:   []string{"GET", "POST", "OPTIONS"},
		AllowedHeaders:   []string{"Accept", "Content-Type", "X-Request-ID", "Cache-Control", "Authorization"},
		ExposedHeaders:   []string{"X-Request-ID", "X-Next-Page-Before", "X-Next-Page-After", "X-Page-Count", "X-RateLimit-Limit", "X-RateLimit-Remaining", "X-RateLimit-Reset", "Retry-After"},
		AllowCredentials: false,
		MaxAge:           300,
	}))

	// Rate limiting (can be disabled via RATE_LIMIT_ENABLED=false)
	var rateLimiter *RateLimiter
	if cfg.RateLimit.Enabled {
		rateLimiter = NewRateLimiter(cfg.RateLimit.RPS, cfg.RateLimit.Burst)
		r.Use(rateLimiter.Middleware)
	} else {
		logger.Warn("Rate limiting is disabled")
	}

	// Warn if CORS allows all origins
	for _, origin := range cfg.CORS.AllowedOrigins {
		if origin == "*" {
			logger.Warn("CORS is configured to allow all origins (*). Consider restricting this in production.")
			break
		}
	}

	return &Server{
		router:      r,
		logger:      logger,
		config:      cfg,
		rateLimiter: rateLimiter,
	}
}

func (s *Server) Router() *chi.Mux {
	return s.router
}

func (s *Server) Start() error {
	addr := fmt.Sprintf("%s:%d", s.config.Server.Host, s.config.Server.Port)

	s.httpServer = &http.Server{
		Addr:         addr,
		Handler:      s.router,
		ReadTimeout:  15 * time.Second,
		WriteTimeout: 30 * time.Second,
		IdleTimeout:  60 * time.Second,
	}

	s.logger.Info("Starting HTTP server", zap.String("addr", addr))

	if err := s.httpServer.ListenAndServe(); err != nil && err != http.ErrServerClosed {
		return fmt.Errorf("server error: %w", err)
	}

	return nil
}

func (s *Server) Shutdown(ctx context.Context) error {
	s.logger.Info("Shutting down HTTP server")

	// Stop rate limiter cleanup goroutine
	if s.rateLimiter != nil {
		s.rateLimiter.Stop()
	}

	if s.httpServer == nil {
		return nil
	}
	return s.httpServer.Shutdown(ctx)
}
