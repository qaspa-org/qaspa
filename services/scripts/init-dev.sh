#!/bin/bash
set -e

echo "=== Initializing Qaspa Explorer Development Environment ==="

# Check Docker
if ! command -v docker &> /dev/null; then
    echo "Error: Docker is not installed"
    exit 1
fi

if ! command -v docker compose &> /dev/null; then
    echo "Error: Docker Compose is not installed"
    exit 1
fi

# Navigate to repos directory
cd "$(dirname "$0")/.."

# Create .env if not exists
if [ ! -f .env ]; then
    echo "Creating .env file..."
    cat > .env << EOF
# Database
POSTGRES_USER=qaspa
POSTGRES_PASSWORD=qaspa
POSTGRES_DB=qaspa

# API
LOG_LEVEL=debug
CORS_ALLOWED_ORIGINS=http://localhost:3000

# Network: the Compose node runs the pq-devnet-1 profile; the indexer, API and socket server verify its Genesis
# (consensus/core/src/config/genesis.rs, docs/protocol/PQ_PAYMENT_V1.md)
NETWORK=pq-devnet-1
EXPECTED_GENESIS_HASH=1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8

# Features (the Rust indexer refuses stealth indexing)
ENABLE_STEALTH_INDEXING=false
EMIT_STEALTH_STATS=true
EOF
fi

# Pull/Build images
echo "Building images..."
docker compose build

# Start services
echo "Starting services..."
docker compose up -d

# Wait for postgres
echo "Waiting for PostgreSQL..."
until docker compose exec -T postgres pg_isready -U qaspa 2>/dev/null; do
    echo "  PostgreSQL not ready yet..."
    sleep 2
done
echo "PostgreSQL is ready!"

# Wait for qaspad
echo "Waiting for qaspad to start..."
echo "(a fresh pq-devnet-1 chain has only Genesis: the indexer waits until a miner, e.g. miner-agent against 127.0.0.1:16110, mines)"
sleep 10

# Health check
echo ""
echo "=== Services Status ==="
docker compose ps

echo ""
echo "=== Access Points ==="
echo "Explorer:      http://localhost:3000"
echo "REST API:      http://localhost:8080"
echo "Socket Server: http://localhost:8081"
echo "Adminer:       http://localhost:8888 (run 'make tools' first)"
echo ""
echo "Done! Happy developing!"
