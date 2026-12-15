package config

import (
	"fmt"
	"os"
	"strconv"
	"strings"

	"github.com/qaspa-org/qaspa/services/api/internal/shared/types"
)

type Config struct {
	Database  DatabaseConfig
	Server    ServerConfig
	WebSocket WebSocketConfig
	CORS      CORSConfig
	RateLimit RateLimitConfig
	Features  FeaturesConfig
	Kaspad    KaspadConfig
	Readiness ReadinessConfig
	LogLevel  string
}

// ReadinessConfig is what /ready checks the indexed view against.
type ReadinessConfig struct {
	// ExpectedGenesisHash is the genesis of the chain this deployment serves; without it the chain cannot be
	// verified and the service is not ready.
	ExpectedGenesisHash string
	// MaxDAALag is the largest accepted distance between the node's virtual DAA score and the indexed cursor.
	MaxDAALag uint64
	// AddressProfile selects one exact supported compact PQ identity (ADDRESS_PROFILE).
	// Empty retains generic Services handling and does not assert PQ readiness.
	AddressProfile string
}

// ValidateAddressProfile rejects a named address namespace that disagrees with
// the trusted genesis before startup opens a database or serves requests.
func (cfg ReadinessConfig) ValidateAddressProfile() error {
	if cfg.AddressProfile == "" {
		return nil
	}
	_, genesis, known := types.KnownPQProfile(cfg.AddressProfile)
	if !known {
		return fmt.Errorf("unsupported ADDRESS_PROFILE %q", cfg.AddressProfile)
	}
	if cfg.ExpectedGenesisHash != genesis {
		return fmt.Errorf("ADDRESS_PROFILE %q requires its exact EXPECTED_GENESIS_HASH", cfg.AddressProfile)
	}
	return nil
}

type KaspadConfig struct {
	RPCAddress string
	Enabled    bool
}

type WebSocketConfig struct {
	Enabled bool
	Path    string
}

type DatabaseConfig struct {
	URL string
}

type ServerConfig struct {
	Host string
	Port int
}

type CORSConfig struct {
	AllowedOrigins []string
}

type RateLimitConfig struct {
	Enabled bool
	RPS     int
	Burst   int
}

type FeaturesConfig struct {
	EnableStealth bool
}

func Load() *Config {
	return &Config{
		Database: DatabaseConfig{
			// DATABASE_URL must be set in environment - no default credentials
			URL: getEnv("DATABASE_URL", ""),
		},
		Server: ServerConfig{
			Host: getEnv("HOST", "0.0.0.0"),
			Port: getEnvInt("PORT", 8080),
		},
		WebSocket: WebSocketConfig{
			Enabled: getEnvBool("WEBSOCKET_ENABLED", true),
			Path:    getEnv("WEBSOCKET_PATH", "/ws/socket.io"),
		},
		CORS: CORSConfig{
			AllowedOrigins: getEnvSlice("CORS_ALLOWED_ORIGINS", []string{"*"}),
		},
		RateLimit: RateLimitConfig{
			Enabled: getEnvBool("RATE_LIMIT_ENABLED", true),
			RPS:     getEnvInt("RATE_LIMIT_RPS", 100),
			Burst:   getEnvInt("RATE_LIMIT_BURST", 200),
		},
		Features: FeaturesConfig{
			EnableStealth: getEnvBool("ENABLE_STEALTH", true),
		},
		Kaspad: KaspadConfig{
			RPCAddress: getEnv("KASPAD_RPC_ADDRESS", "localhost:16110"),
			Enabled:    getEnvBool("KASPAD_ENABLED", false),
		},
		Readiness: ReadinessConfig{
			ExpectedGenesisHash: strings.ToLower(getEnv("EXPECTED_GENESIS_HASH", "")),
			MaxDAALag:           uint64(getEnvInt("READY_MAX_DAA_LAG", 600)),
			AddressProfile:      getEnv("ADDRESS_PROFILE", ""),
		},
		LogLevel: getEnv("LOG_LEVEL", "info"),
	}
}

func getEnv(key, defaultValue string) string {
	if value := os.Getenv(key); value != "" {
		return value
	}
	return defaultValue
}

func getEnvInt(key string, defaultValue int) int {
	if value := os.Getenv(key); value != "" {
		if i, err := strconv.Atoi(value); err == nil {
			return i
		}
	}
	return defaultValue
}

func getEnvBool(key string, defaultValue bool) bool {
	if value := os.Getenv(key); value != "" {
		return strings.ToLower(value) == "true" || value == "1"
	}
	return defaultValue
}

func getEnvSlice(key string, defaultValue []string) []string {
	if value := os.Getenv(key); value != "" {
		parts := strings.Split(value, ",")
		result := make([]string, 0, len(parts))
		for _, p := range parts {
			if trimmed := strings.TrimSpace(p); trimmed != "" {
				result = append(result, trimmed)
			}
		}
		if len(result) > 0 {
			return result
		}
	}
	return defaultValue
}
