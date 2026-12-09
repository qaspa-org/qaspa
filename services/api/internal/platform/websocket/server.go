package websocket

import (
	"encoding/json"
	"net/http"

	socketio "github.com/googollee/go-socket.io"
	"github.com/googollee/go-socket.io/engineio"
	"github.com/googollee/go-socket.io/engineio/transport"
	"github.com/googollee/go-socket.io/engineio/transport/polling"
	"github.com/googollee/go-socket.io/engineio/transport/websocket"
	"go.uber.org/zap"
)

// Server wraps the Socket.io server and provides broadcasting capabilities
// Implements Broadcaster interface (Interface Segregation)
type Server struct {
	io     *socketio.Server
	hub    *Hub
	logger *zap.Logger
}

// NewServer creates a new WebSocket server
func NewServer(logger *zap.Logger, allowedOrigins []string) (*Server, error) {
	// Configure transports with CORS
	opts := &engineio.Options{
		Transports: []transport.Transport{
			&polling.Transport{
				CheckOrigin: checkOrigin(allowedOrigins),
			},
			&websocket.Transport{
				CheckOrigin: checkOrigin(allowedOrigins),
			},
		},
	}

	io := socketio.NewServer(opts)

	hub := NewHub(logger)
	go hub.Run()

	server := &Server{
		io:     io,
		hub:    hub,
		logger: logger.Named("ws-server"),
	}

	server.setupHandlers()

	go func() {
		if err := io.Serve(); err != nil {
			logger.Error("Socket.io serve error", zap.Error(err))
		}
	}()

	return server, nil
}

// checkOrigin creates an origin checker function
func checkOrigin(allowedOrigins []string) func(r *http.Request) bool {
	return func(r *http.Request) bool {
		origin := r.Header.Get("Origin")
		if origin == "" {
			return true
		}
		for _, allowed := range allowedOrigins {
			if allowed == "*" || allowed == origin {
				return true
			}
		}
		return false
	}
}

// setupHandlers configures Socket.io event handlers
func (s *Server) setupHandlers() {
	s.io.OnConnect("/", func(conn socketio.Conn) error {
		client := NewClient(conn.ID())
		s.hub.Register(client)

		// Store client reference in context
		conn.SetContext(client)

		s.logger.Info("Socket.io client connected",
			zap.String("id", conn.ID()),
			zap.String("remote_addr", conn.RemoteAddr().String()))

		return nil
	})

	s.io.OnDisconnect("/", func(conn socketio.Conn, reason string) {
		if client, ok := conn.Context().(*Client); ok {
			s.hub.Unregister(client)
		}

		s.logger.Info("Socket.io client disconnected",
			zap.String("id", conn.ID()),
			zap.String("reason", reason))
	})

	// Handle room join requests
	s.io.OnEvent("/", "join-room", func(conn socketio.Conn, roomName string) {
		room := Room(roomName)
		if !isValidRoom(room) {
			s.logger.Warn("Invalid room join attempt",
				zap.String("client_id", conn.ID()),
				zap.String("room", roomName))
			return
		}

		if client, ok := conn.Context().(*Client); ok {
			s.hub.JoinRoom(client, room)
			conn.Join(roomName)
		}
	})

	// Handle room leave requests
	s.io.OnEvent("/", "leave-room", func(conn socketio.Conn, roomName string) {
		room := Room(roomName)
		if client, ok := conn.Context().(*Client); ok {
			s.hub.LeaveRoom(client, room)
			conn.Leave(roomName)
		}
	})

	// Handle last-blocks request (client requests cached blocks)
	s.io.OnEvent("/", "last-blocks", func(conn socketio.Conn, _ string) {
		// This would be handled by a separate service that caches recent blocks
		s.logger.Debug("Last blocks requested", zap.String("client_id", conn.ID()))
	})

	s.io.OnError("/", func(conn socketio.Conn, err error) {
		s.logger.Error("Socket.io error",
			zap.String("client_id", conn.ID()),
			zap.Error(err))
	})
}

// isValidRoom checks if a room name is valid
func isValidRoom(room Room) bool {
	switch room {
	case RoomBlocks, RoomStealth, RoomCoinSupply, RoomBlockDAG, RoomBlueScore, RoomMempool:
		return true
	default:
		return false
	}
}

// BroadcastToRoom sends an event to all clients in a room
// Implements Broadcaster interface
func (s *Server) BroadcastToRoom(room Room, event string, data interface{}) {
	jsonData, err := json.Marshal(data)
	if err != nil {
		s.logger.Error("Failed to marshal broadcast data", zap.Error(err))
		return
	}

	s.io.BroadcastToRoom("/", string(room), event, string(jsonData))

	s.logger.Debug("Broadcast to room",
		zap.String("room", string(room)),
		zap.String("event", event),
		zap.Int("clients", s.hub.GetRoomClientCount(room)))
}

// BroadcastToAll sends an event to all connected clients
func (s *Server) BroadcastToAll(event string, data interface{}) {
	jsonData, err := json.Marshal(data)
	if err != nil {
		s.logger.Error("Failed to marshal broadcast data", zap.Error(err))
		return
	}

	s.io.BroadcastToNamespace("/", event, string(jsonData))

	s.logger.Debug("Broadcast to all",
		zap.String("event", event),
		zap.Int("clients", s.hub.GetTotalClientCount()))
}

// Handler returns the HTTP handler for Socket.io
func (s *Server) Handler() http.Handler {
	return s.io
}

// Close shuts down the server
func (s *Server) Close() error {
	return s.io.Close()
}

// GetClientCount returns the total number of connected clients
func (s *Server) GetClientCount() int {
	return s.hub.GetTotalClientCount()
}

// GetRoomClientCount returns the number of clients in a specific room
func (s *Server) GetRoomClientCount(room Room) int {
	return s.hub.GetRoomClientCount(room)
}
