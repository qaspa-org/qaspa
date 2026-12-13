package main

import (
	"context"
	"errors"
	"log"
	"net/http"
	"os"
	"os/signal"
	"syscall"
	"time"

	"github.com/jackc/pgx/v5"
	"go.uber.org/zap"

	sqlcdb "github.com/qaspa-org/qaspa/services/api/internal/db/sqlc"
	"github.com/qaspa-org/qaspa/services/api/internal/platform/config"
	"github.com/qaspa-org/qaspa/services/api/internal/platform/db"
	"github.com/qaspa-org/qaspa/services/api/internal/platform/httpserver"
	"github.com/qaspa-org/qaspa/services/api/internal/platform/observability"
	"github.com/qaspa-org/qaspa/services/api/internal/platform/websocket"

	// Blocks
	blocksRepo "github.com/qaspa-org/qaspa/services/api/internal/features/blocks/adapters/postgres"
	blocksApp "github.com/qaspa-org/qaspa/services/api/internal/features/blocks/app"
	blocksHttp "github.com/qaspa-org/qaspa/services/api/internal/features/blocks/transport/http"

	// Transactions
	txRepo "github.com/qaspa-org/qaspa/services/api/internal/features/transactions/adapters/postgres"
	txApp "github.com/qaspa-org/qaspa/services/api/internal/features/transactions/app"
	txHttp "github.com/qaspa-org/qaspa/services/api/internal/features/transactions/transport/http"

	// Addresses
	addrRepo "github.com/qaspa-org/qaspa/services/api/internal/features/addresses/adapters/postgres"
	addrApp "github.com/qaspa-org/qaspa/services/api/internal/features/addresses/app"
	addrHttp "github.com/qaspa-org/qaspa/services/api/internal/features/addresses/transport/http"

	// Stealth
	stealthRepo "github.com/qaspa-org/qaspa/services/api/internal/features/stealth/adapters/postgres"
	stealthApp "github.com/qaspa-org/qaspa/services/api/internal/features/stealth/app"
	stealthHttp "github.com/qaspa-org/qaspa/services/api/internal/features/stealth/transport/http"

	// Info
	infoKaspad "github.com/qaspa-org/qaspa/services/api/internal/features/info/adapters/kaspad"
	infoRepo "github.com/qaspa-org/qaspa/services/api/internal/features/info/adapters/postgres"
	infoApp "github.com/qaspa-org/qaspa/services/api/internal/features/info/app"
	infoHttp "github.com/qaspa-org/qaspa/services/api/internal/features/info/transport/http"

	// Mempool
	mempoolKaspad "github.com/qaspa-org/qaspa/services/api/internal/features/mempool/adapters/kaspad"
	mempoolApp "github.com/qaspa-org/qaspa/services/api/internal/features/mempool/app"
	mempoolHttp "github.com/qaspa-org/qaspa/services/api/internal/features/mempool/transport/http"

	// Search
	searchApp "github.com/qaspa-org/qaspa/services/api/internal/features/search/app"
	searchHttp "github.com/qaspa-org/qaspa/services/api/internal/features/search/transport/http"

	// Stats
	statsRepo "github.com/qaspa-org/qaspa/services/api/internal/features/stats/adapters/postgres"
	statsApp "github.com/qaspa-org/qaspa/services/api/internal/features/stats/app"
	statsHttp "github.com/qaspa-org/qaspa/services/api/internal/features/stats/transport/http"

	// Domain types for adapters
	blocksDomain "github.com/qaspa-org/qaspa/services/api/internal/features/blocks/domain"
	txDomain "github.com/qaspa-org/qaspa/services/api/internal/features/transactions/domain"

	// Kaspad client
	"github.com/qaspa-org/qaspa/services/api/internal/platform/kaspad"
)

func main() {
	// Load configuration
	cfg := config.Load()

	// Validate required configuration
	if cfg.Database.URL == "" {
		log.Fatal("DATABASE_URL environment variable is required")
	}

	if len(os.Args) > 1 && os.Args[1] == "migrate" {
		if err := runMigrations(cfg.Database.URL); err != nil {
			log.Fatalf("migrate: %v", err)
		}
		return
	}

	// Initialize logger
	logger, err := observability.NewLogger(cfg.LogLevel)
	if err != nil {
		log.Fatalf("failed to create logger: %v", err)
	}
	defer logger.Sync()

	zap.ReplaceGlobals(logger)

	logger.Info("Starting Qaspa REST API",
		zap.String("log_level", cfg.LogLevel),
		zap.Int("port", cfg.Server.Port),
		zap.Bool("stealth_enabled", cfg.Features.EnableStealth),
		zap.Bool("websocket_enabled", cfg.WebSocket.Enabled),
		zap.Bool("kaspad_enabled", cfg.Kaspad.Enabled),
	)

	switch cfg.Readiness.AddressProfile {
	case "":
	case "pq-devnet-1":
		addrApp.PQOnly = true
	default:
		logger.Fatal("unsupported ADDRESS_PROFILE", zap.String("value", cfg.Readiness.AddressProfile))
	}

	// Connect to database
	ctx := context.Background()
	database, err := db.NewPostgresDB(ctx, cfg.Database.URL, logger)
	if err != nil {
		logger.Fatal("Failed to connect to database", zap.Error(err))
	}
	defer database.Close()

	// Connect to kaspad (if enabled)
	var kaspadClient *kaspad.Client
	if cfg.Kaspad.Enabled {
		kaspadClient, err = kaspad.NewClient(cfg.Kaspad.RPCAddress, logger.Named("kaspad"))
		if err != nil {
			logger.Error("Failed to connect to kaspad", zap.Error(err))
			// Don't fatal - continue without kaspad
		} else {
			defer kaspadClient.Close()
			logger.Info("Kaspad client initialized; transport readiness is monitored", zap.String("address", cfg.Kaspad.RPCAddress))
		}
	}

	// Create HTTP server
	server := httpserver.NewServer(cfg, logger)

	// Create WebSocket server (if enabled)
	var wsServer *websocket.Server
	var wsBroadcaster *websocket.EventBroadcaster
	if cfg.WebSocket.Enabled {
		wsServer, err = websocket.NewServer(logger, cfg.CORS.AllowedOrigins)
		if err != nil {
			logger.Fatal("Failed to create WebSocket server", zap.Error(err))
		}
		wsBroadcaster = websocket.NewEventBroadcaster(wsServer, logger)

		// Mount WebSocket handler on router
		// Socket.io expects /socket.io/ path internally, so we strip /ws prefix
		server.Router().Handle("/ws/*", http.StripPrefix("/ws", wsServer.Handler()))
		logger.Info("WebSocket server enabled", zap.String("path", "/ws/socket.io"))
	}

	// Register routes
	registerRoutes(server, database, cfg, logger, wsBroadcaster, kaspadClient)

	// Start server in goroutine
	go func() {
		if err := server.Start(); err != nil {
			logger.Fatal("Failed to start server", zap.Error(err))
		}
	}()

	// Wait for interrupt signal
	quit := make(chan os.Signal, 1)
	signal.Notify(quit, syscall.SIGINT, syscall.SIGTERM)
	<-quit

	logger.Info("Shutting down server...")

	// Graceful shutdown with timeout
	ctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
	defer cancel()

	// Close WebSocket server first
	if wsServer != nil {
		if err := wsServer.Close(); err != nil {
			logger.Error("WebSocket server shutdown error", zap.Error(err))
		}
	}

	if err := server.Shutdown(ctx); err != nil {
		logger.Error("Server shutdown error", zap.Error(err))
	}

	logger.Info("Server stopped")
}

func registerRoutes(server *httpserver.Server, database *db.PostgresDB, cfg *config.Config, logger *zap.Logger, wsBroadcaster *websocket.EventBroadcaster, kaspadClient *kaspad.Client) {
	r := server.Router()
	queries := sqlcdb.New(database.Pool)

	// Health endpoints
	r.Get("/ping", func(w http.ResponseWriter, r *http.Request) {
		httpserver.PlainText(w, http.StatusOK, "pong")
	})

	r.Get("/health", func(w http.ResponseWriter, r *http.Request) {
		ctx := r.Context()

		status := "healthy"
		dbStatus := "connected"

		if err := database.Health(ctx); err != nil {
			status = "unhealthy"
			dbStatus = "disconnected"
		}

		httpserver.JSON(w, http.StatusOK, map[string]interface{}{
			"status":   status,
			"database": dbStatus,
			"version":  "1.0.0",
			"features": map[string]bool{
				"stealth":   cfg.Features.EnableStealth,
				"websocket": cfg.WebSocket.Enabled,
			},
		})
	})

	// Readiness: the indexed view is current for the expected chain (/health and /ping only report liveness)
	nodeDAACache := &daaCache{ttl: 2 * time.Second, now: time.Now}
	checkReadiness := func(ctx context.Context) (readiness, int) {
		dbErr := database.Health(ctx)
		var st indexState
		if dbErr == nil {
			st, dbErr = loadIndexState(ctx, database.Pool)
		}
		var nodeDAA *uint64
		if dbErr == nil && kaspadClient != nil {
			if epoch := kaspadClient.ConnectionEpoch(); epoch != 0 {
				key := daaCacheKey{network: st.NetworkName, genesis: cfg.Readiness.ExpectedGenesisHash, epoch: epoch}
				nodeDAA = nodeDAACache.getAtLeast(ctx, key, st.CursorDAAScore, func(ctx context.Context) (uint64, error) {
					if key.genesis == "" {
						// Legacy unconfigured test networks may observe lag but never report ready.
						return kaspadClient.GetVirtualDAAScore(ctx)
					}
					return kaspadClient.GetVerifiedVirtualDAAScore(ctx, key.network, key.genesis, epoch)
				})
				if kaspadClient.ConnectionEpoch() != epoch {
					nodeDAA = nil
				}
			}
		}
		return evaluateReadiness(dbErr, st, cfg.Readiness.ExpectedGenesisHash, nodeDAA, cfg.Readiness.MaxDAALag)
	}
	r.Get("/ready", func(w http.ResponseWriter, r *http.Request) {
		body, code := checkReadiness(r.Context())
		httpserver.JSON(w, code, body)
	})

	// WebSocket stats endpoint
	if wsBroadcaster != nil {
		r.Get("/ws/stats", func(w http.ResponseWriter, r *http.Request) {
			httpserver.JSON(w, http.StatusOK, map[string]interface{}{
				"connected_clients": wsBroadcaster.GetClientCount(),
				"rooms": map[string]int{
					"blocks":     wsBroadcaster.GetRoomClientCount(websocket.RoomBlocks),
					"stealth":    wsBroadcaster.GetRoomClientCount(websocket.RoomStealth),
					"mempool":    wsBroadcaster.GetRoomClientCount(websocket.RoomMempool),
					"coinsupply": wsBroadcaster.GetRoomClientCount(websocket.RoomCoinSupply),
					"blockdag":   wsBroadcaster.GetRoomClientCount(websocket.RoomBlockDAG),
					"bluescore":  wsBroadcaster.GetRoomClientCount(websocket.RoomBlueScore),
				},
			})
		})
	}

	// Wire up Blocks feature
	blocksRepository := blocksRepo.NewRepository(queries, logger.Named("blocks-repo"))
	getBlockUC := blocksApp.NewGetBlockUseCase(blocksRepository)
	listBlocksUC := blocksApp.NewListBlocksUseCase(blocksRepository)
	listFromBlueScoreUC := blocksApp.NewListFromBlueScoreUseCase(blocksRepository)
	blocksHandler := blocksHttp.NewHandler(getBlockUC, listBlocksUC, listFromBlueScoreUC)
	blocksHandler.RegisterRoutes(r)

	// Wire up Transactions feature
	txRepository := txRepo.NewRepository(queries, logger.Named("tx-repo"))
	getTxUC := txApp.NewGetTransactionUseCase(txRepository)
	searchTxUC := txApp.NewSearchTransactionsUseCase(txRepository)
	getTxCountUC := txApp.NewGetTransactionCountUseCase(txRepository)
	txHandler := txHttp.NewHandler(getTxUC, searchTxUC, getTxCountUC)
	txHandler.RegisterRoutes(r)

	// Wire up Addresses feature
	addrRepository := addrRepo.NewRepository(queries)
	getBalanceUC := addrApp.NewGetBalanceUseCase(addrRepository)
	searchBalancesUC := addrApp.NewSearchBalancesUseCase(addrRepository)
	getUtxosUC := addrApp.NewGetUtxosUseCase(addrRepository)
	getAddrTxUC := addrApp.NewGetTransactionsUseCase(addrRepository)
	getAddrTxCountUC := addrApp.NewGetTransactionCountUseCase(addrRepository)
	addrHandler := addrHttp.NewHandler(getBalanceUC, searchBalancesUC, getUtxosUC, getAddrTxUC, getAddrTxCountUC, addrRepository)
	addrHandler.RegisterRoutes(r)

	// Wire up Stealth feature (if enabled)
	if cfg.Features.EnableStealth {
		stealthRepository := stealthRepo.NewRepository(queries)
		getViewTagsUC := stealthApp.NewGetViewTagsUseCase(stealthRepository)
		scanOutputsUC := stealthApp.NewScanOutputsUseCase(stealthRepository)
		listOutputsUC := stealthApp.NewListOutputsUseCase(stealthRepository)
		getStatsUC := stealthApp.NewGetStatsUseCase(stealthRepository)
		stealthHandler := stealthHttp.NewHandler(getViewTagsUC, scanOutputsUC, listOutputsUC, getStatsUC)
		stealthHandler.RegisterRoutes(r)
		logger.Info("Stealth feature enabled")
	}

	// Wire up Mempool feature (if kaspad is connected)
	// Create fee estimator first as it's also used by Info feature
	var getFeeEstimateUC *mempoolApp.GetFeeEstimateUseCase
	if kaspadClient != nil {
		mempoolRepository := mempoolKaspad.NewRepository(kaspadClient, logger.Named("mempool-repo"))
		getMempoolUC := mempoolApp.NewGetMempoolUseCase(mempoolRepository)
		getFeeEstimateUC = mempoolApp.NewGetFeeEstimateUseCase(mempoolRepository)
		mempoolHandler := mempoolHttp.NewHandler(getMempoolUC)
		mempoolHandler.RegisterRoutes(r)
		logger.Info("Mempool feature enabled")
	}

	// Wire up Info feature
	// Pass fee estimator for real mempool-based fee estimation (nil if kaspad not connected)
	infoRepository := infoRepo.NewRepository(queries)
	getBlockDAGUC := infoApp.NewGetBlockDAGUseCase(infoRepository)
	getCoinSupplyUC := infoApp.NewGetCoinSupplyUseCase(infoRepository)
	getNetworkUC := infoApp.NewGetNetworkUseCase(infoRepository)

	// Create fee estimator adapter if mempool is available
	var feeEstimator infoHttp.FeeEstimator
	if getFeeEstimateUC != nil {
		feeEstimator = &feeEstimatorAdapter{uc: getFeeEstimateUC}
	}

	// Create hash rate use case with kaspad adapter (nil if not connected)
	var getHashRateUC *infoApp.GetHashRateUseCase
	if kaspadClient != nil {
		hashRateRepo := infoKaspad.NewRepository(kaspadClient, logger.Named("hashrate-repo"))
		getHashRateUC = infoApp.NewGetHashRateUseCase(hashRateRepo, infoRepository)
	}

	infoHandler := infoHttp.NewHandler(getBlockDAGUC, getCoinSupplyUC, getNetworkUC, getHashRateUC, feeEstimator, logger.Named("info-handler"))
	infoHandler.RegisterRoutes(r)
	if cfg.Readiness.AddressProfile == "pq-devnet-1" && validDAGHash(cfg.Readiness.ExpectedGenesisHash) {
		// Same node estimator used by the Info feature; avoid a rate cached
		// across a connection epoch for this identity-verified projection.
		var readRate landingMetricReader
		epoch := func() uint64 { return 0 }
		if kaspadClient != nil {
			epoch = kaspadClient.ConnectionEpoch
			readRate = func(ctx context.Context) (uint64, error) {
				return kaspadClient.GetVerifiedNetworkHashRate(ctx, "kaspa-devnet", cfg.Readiness.ExpectedGenesisHash, infoApp.DefaultHashRateWindowSize)
			}
		}
		readSupply := func(ctx context.Context) (uint64, error) {
			value, err := getCoinSupplyUC.Execute(ctx)
			if err != nil { return 0, err }
			return value.CirculatingSompi, nil
		}
		r.Get("/api/landing-dag", newLandingDAGHandler(database.Pool, cfg.Readiness.ExpectedGenesisHash, checkReadiness,
			epoch, readRate, readSupply, logger.Named("landing-dag")))
	}

	// Wire up Search feature
	searchUC := searchApp.NewSearchUseCase(
		&blockSearcherAdapter{repo: blocksRepository},
		&txSearcherAdapter{repo: txRepository},
		&addressSearcherAdapter{repo: addrRepository},
	)
	searchHandler := searchHttp.NewHandler(searchUC, logger.Named("search-handler"))
	searchHandler.RegisterRoutes(r)
	logger.Info("Search feature enabled")

	// Wire up Stats feature
	statsCache := statsApp.NewStatsCache(5*time.Minute, 100)
	statsRepository := statsRepo.NewRepository(queries)
	getNetworkStatsUC := statsApp.NewGetNetworkStatsUseCase(statsRepository, statsCache)
	getHistoryUC := statsApp.NewGetHistoryUseCase(statsRepository, statsCache)
	statsHandler := statsHttp.NewHandler(getNetworkStatsUC, getHistoryUC)
	statsHandler.RegisterRoutes(r)
	logger.Info("Stats feature enabled")

	logger.Info("Routes registered",
		zap.Int("features_count", 9),
	)
}

// feeEstimatorAdapter adapts GetFeeEstimateUseCase to infoHttp.FeeEstimator interface.
// This allows info feature to use mempool fee estimation without direct dependency.
type feeEstimatorAdapter struct {
	uc *mempoolApp.GetFeeEstimateUseCase
}

func (a *feeEstimatorAdapter) Execute(ctx context.Context) (*infoHttp.FeeEstimateResult, error) {
	estimate, err := a.uc.Execute(ctx)
	if err != nil {
		return nil, err
	}
	return &infoHttp.FeeEstimateResult{
		Low:         estimate.Low,
		Normal:      estimate.Normal,
		High:        estimate.High,
		MempoolSize: estimate.MempoolSize,
		LastUpdated: estimate.LastUpdated,
	}, nil
}

// ======= Adapters for Search feature =======

// blockSearcherAdapter adapts blocksRepo to searchApp.BlockSearcher
type blockSearcherAdapter struct {
	repo *blocksRepo.Repository
}

func (a *blockSearcherAdapter) ExistsByHash(ctx context.Context, hash string) (bool, error) {
	block, err := a.repo.GetByHash(ctx, hash)
	if err != nil {
		// Check if it's a "not found" error - this is expected, not an error
		if errors.Is(err, pgx.ErrNoRows) || errors.Is(err, blocksDomain.ErrBlockNotFound) {
			return false, nil
		}
		// Real database error - propagate it
		return false, err
	}
	return block != nil, nil
}

func (a *blockSearcherAdapter) GetByHash(ctx context.Context, hash string) (interface{}, error) {
	block, err := a.repo.GetByHash(ctx, hash)
	if err != nil {
		return nil, err
	}
	return block, nil
}

// Ensure interface compliance
var _ searchApp.BlockSearcher = (*blockSearcherAdapter)(nil)

// txSearcherAdapter adapts txRepo to searchApp.TransactionSearcher
type txSearcherAdapter struct {
	repo *txRepo.Repository
}

func (a *txSearcherAdapter) ExistsByID(ctx context.Context, txID string) (bool, error) {
	tx, err := a.repo.GetByID(ctx, txID, false)
	if err != nil {
		// Check if it's a "not found" error - this is expected, not an error
		if errors.Is(err, pgx.ErrNoRows) || errors.Is(err, txDomain.ErrTransactionNotFound) {
			return false, nil
		}
		// Real database error - propagate it
		return false, err
	}
	return tx != nil, nil
}

func (a *txSearcherAdapter) GetByID(ctx context.Context, txID string) (interface{}, error) {
	tx, err := a.repo.GetByID(ctx, txID, true)
	if err != nil {
		return nil, err
	}
	return tx, nil
}

// Ensure interface compliance
var _ searchApp.TransactionSearcher = (*txSearcherAdapter)(nil)

// addressSearcherAdapter adapts addrRepo to searchApp.AddressSearcher
type addressSearcherAdapter struct {
	repo *addrRepo.Repository
}

func (a *addressSearcherAdapter) HasActivity(ctx context.Context, address string) (bool, error) {
	balance, err := a.repo.GetBalance(ctx, address)
	if err != nil {
		// Check if it's a "not found" error - no activity
		if errors.Is(err, pgx.ErrNoRows) {
			return false, nil
		}
		// Real database error - propagate it
		return false, err
	}
	return balance != nil, nil
}

func (a *addressSearcherAdapter) GetBalance(ctx context.Context, address string) (uint64, error) {
	balance, err := a.repo.GetBalance(ctx, address)
	if err != nil {
		return 0, err
	}
	// Nil check to prevent panic
	if balance == nil {
		return 0, nil
	}
	return balance.Balance, nil
}

func (a *addressSearcherAdapter) GetTransactionCount(ctx context.Context, address string) (int, error) {
	count, err := a.repo.GetTransactionCount(ctx, address)
	return count, err
}

// Ensure interface compliance
var _ searchApp.AddressSearcher = (*addressSearcherAdapter)(nil)

// Compile-time check for domain type conversions
var (
	_ *blocksDomain.Block   = (*blocksDomain.Block)(nil)
	_ *txDomain.Transaction = (*txDomain.Transaction)(nil)
)
