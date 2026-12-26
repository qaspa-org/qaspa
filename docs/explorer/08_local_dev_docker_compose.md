# Stage 8: Local development / Docker Compose

> **Note (17 December 2026).** The `db-filler` service below shows the original Python writer. Compose now runs the
> Rust writer (`services/indexer/rust/docker/Dockerfile`, PR #108); see `services/docker-compose.yml` for the current
> definition. The rest of this page is the original stage plan.

## Goal

Create one `docker-compose.yml` for local development of the whole Qaspa Explorer stack.

---

## Architecture

```
┌─────────────────────────────────────────────────────────────────────┐
│                         Docker Network                               │
├─────────────────────────────────────────────────────────────────────┤
│                                                                      │
│  ┌──────────┐    ┌──────────┐    ┌──────────┐    ┌──────────┐      │
│  │ explorer │    │ rest-api │    │  socket  │    │ db-filler│      │
│  │  :3000   │───>│  :8080   │    │  :8081   │    │          │      │
│  └──────────┘    └──────────┘    └──────────┘    └──────────┘      │
│       │               │               │               │             │
│       │               │               │               │             │
│       │               ▼               │               │             │
│       │         ┌──────────┐          │               │             │
│       │         │ postgres │<─────────┼───────────────┤             │
│       │         │  :5432   │          │               │             │
│       │         └──────────┘          │               │             │
│       │                               │               │             │
│       │                               ▼               ▼             │
│       │                         ┌──────────┐                        │
│       └─────────────────────────│  qaspad  │                        │
│                                 │  :16110  │                        │
│                                 │  :16111  │                        │
│                                 └──────────┘                        │
│                                                                      │
└─────────────────────────────────────────────────────────────────────┘
```

---

## Docker Compose

### docker-compose.yml (in the root of `repos/`)

Important: this is a **template**. We do NOT depend on external images and commands that may not exist.
There are two options for `qaspad`:

1) **Build from this monorepo** (recommended): use a local Dockerfile from `qaspa/docker/` and the start options you need.
2) **External image**: if you already have an image, put it in yourself.

```yaml
version: '3.8'

services:
  # ============================================================
  # PostgreSQL Database
  # ============================================================
  postgres:
    image: postgres:15-alpine
    container_name: qaspa-postgres
    environment:
      POSTGRES_USER: qaspa
      POSTGRES_PASSWORD: qaspa
      POSTGRES_DB: qaspa
    volumes:
      - postgres_data:/var/lib/postgresql/data
    ports:
      - "5432:5432"
    healthcheck:
      test: ["CMD-SHELL", "pg_isready -U qaspa"]
      interval: 5s
      timeout: 5s
      retries: 5
    networks:
      - qaspa-network

  # ============================================================
  # Qaspad Node (for local testing)
  # ============================================================
  qaspad:
    # Option A (recommended): build the image locally from the current `qaspa` monorepo
    # Adjust the path and Dockerfile to your current docker pipeline.
    build:
      context: ..
      dockerfile: docker/Dockerfile.kaspad
    # Option B: if you use an external image, replace build with image:
    # image: <your-registry>/qaspad:<tag>
    container_name: qaspa-node
    command:
      # Adjust the start options to the real `qaspad` in your repository.
      # Critical for the explorer:
      # - enable RPC (gRPC/wRPC as needed)
      # - enable utxoindex (for some APIs/scans)
      - --utxoindex
      - --rpclisten=0.0.0.0:16110
    volumes:
      - qaspad_data:/app/data
    ports:
      - "16110:16110"  # gRPC
      - "16111:16111"  # P2P
      - "17110:17110"  # wRPC (Borsh)
    # The healthcheck is left out of the template: the image may not have grpcurl/nc.
    # A ready healthcheck will be added once the `qaspad` image
    # and the tools in it are fixed.
    networks:
      - qaspa-network

  # ============================================================
  # Database Indexer (fills PostgreSQL from qaspad)
  # ============================================================
  db-filler:
    build:
      context: ./indexer
      dockerfile: Dockerfile
    container_name: qaspa-db-filler
    environment:
      KASPAD_HOST: qaspad:16110
      DATABASE_URL: postgresql://qaspa:qaspa@postgres:5432/qaspa
      ENABLE_STEALTH_INDEXING: "true"
      ENABLE_UTXO_TABLE: "true"
      ENABLE_ADDRESS_TX: "true"
      BATCH_SIZE: "100"
      LOG_LEVEL: info
    depends_on:
      postgres:
        condition: service_healthy
      # The template sets no healthcheck for qaspad, so service_started is used.
      qaspad:
        condition: service_started
    restart: unless-stopped
    networks:
      - qaspa-network

  # ============================================================
  # Go REST API
  # ============================================================
  rest-api:
    build:
      context: ./api
      dockerfile: Dockerfile
    container_name: qaspa-rest-api
    environment:
      DATABASE_URL: postgresql://qaspa:qaspa@postgres:5432/qaspa
      PORT: "8080"
      LOG_LEVEL: debug
      CORS_ALLOWED_ORIGINS: "http://localhost:3000,http://127.0.0.1:3000"
      RATE_LIMIT_RPS: "100"
      RATE_LIMIT_BURST: "200"
    ports:
      - "8080:8080"
    depends_on:
      postgres:
        condition: service_healthy
    healthcheck:
      test: ["CMD", "wget", "-q", "--spider", "http://localhost:8080/ping"]
      interval: 10s
      timeout: 5s
      retries: 3
    restart: unless-stopped
    networks:
      - qaspa-network

  # ============================================================
  # Socket.IO Server (realtime events)
  # ============================================================
  socket-server:
    build:
      context: ./socket
      dockerfile: Dockerfile
    container_name: qaspa-socket-server
    environment:
      KASPAD_HOST: qaspad:16110
      HOST: "0.0.0.0"
      PORT: "8081"
      CORS_ORIGINS: "http://localhost:3000,http://127.0.0.1:3000"
      EMIT_STEALTH_STATS: "true"
    ports:
      - "8081:8081"
    depends_on:
      qaspad:
        condition: service_started
    restart: unless-stopped
    networks:
      - qaspa-network

  # ============================================================
  # Frontend Explorer
  # ============================================================
  explorer:
    build:
      context: ./explorer
      dockerfile: Dockerfile
      args:
        # Important: Vite/React Router reads import.meta.env.* at BUILD time.
        # For a local production build in compose, set VITE_* as build args.
        VITE_API_BASE: http://rest-api:8080
        VITE_SOCKET_URL: http://socket-server:8081
    container_name: qaspa-explorer
    ports:
      - "3000:3000"
    depends_on:
      - rest-api
      - socket-server
    networks:
      - qaspa-network

  # ============================================================
  # Optional: Adminer (DB management UI)
  # ============================================================
  adminer:
    image: adminer:latest
    container_name: qaspa-adminer
    ports:
      - "8888:8080"
    depends_on:
      - postgres
    networks:
      - qaspa-network
    profiles:
      - tools

volumes:
  postgres_data:
  qaspad_data:

networks:
  qaspa-network:
    driver: bridge
```

---

## Dockerfiles for each service

### qaspa-rest-api/Dockerfile

```dockerfile
# Build stage
FROM golang:1.22-alpine AS builder

WORKDIR /app

# Install build dependencies
RUN apk add --no-cache git

# Download dependencies
COPY go.mod go.sum ./
RUN go mod download

# Copy source
COPY . .

# Build
RUN CGO_ENABLED=0 GOOS=linux go build -ldflags="-w -s" -o /api ./cmd/api

# Runtime stage
FROM alpine:3.19

RUN apk --no-cache add ca-certificates tzdata wget

WORKDIR /app

COPY --from=builder /api /app/api
COPY --from=builder /app/db/migrations /app/migrations

EXPOSE 8080

ENTRYPOINT ["/app/api"]
```

### qaspa-db-filler/Dockerfile

```dockerfile
FROM python:3.11-slim

WORKDIR /app

# Install dependencies
RUN apt-get update && apt-get install -y --no-install-recommends \
    libpq-dev \
    && rm -rf /var/lib/apt/lists/*

COPY requirements.txt .
RUN pip install --no-cache-dir -r requirements.txt

COPY . .

CMD ["python", "main.py"]
```

### qaspa-socket-server/Dockerfile

```dockerfile
FROM python:3.11-slim

WORKDIR /app

COPY requirements.txt .
RUN pip install --no-cache-dir -r requirements.txt

COPY . .

EXPOSE 8081

CMD ["python", "server.py"]
```

### qaspa-explorer-ng/Dockerfile

```dockerfile
# Important: upstream `kaspa-explorer-ng` is React Router (not Next.js).

FROM node:20-alpine AS development-dependencies-env
COPY . /app
WORKDIR /app
RUN npm ci

FROM node:20-alpine AS production-dependencies-env
COPY ./package.json package-lock.json /app/
WORKDIR /app
RUN npm ci --omit=dev

FROM node:20-alpine AS build-env
COPY . /app/
COPY --from=development-dependencies-env /app/node_modules /app/node_modules
WORKDIR /app
# Build-time env for Vite
ARG VITE_API_BASE
ARG VITE_SOCKET_URL
ENV VITE_API_BASE=$VITE_API_BASE
ENV VITE_SOCKET_URL=$VITE_SOCKET_URL
RUN npm run build

FROM node:20-alpine
COPY ./package.json package-lock.json /app/
COPY --from=production-dependencies-env /app/node_modules /app/node_modules
COPY --from=build-env /app/build /app/build
WORKDIR /app
CMD ["npm", "run", "start"]
```

---

## Makefile for convenience

### repos/Makefile

```makefile
.PHONY: up down logs restart clean build

# Start all services
up:
	docker compose up -d

# Start with build
up-build:
	docker compose up -d --build

# Stop all services
down:
	docker compose down

# View logs
logs:
	docker compose logs -f

logs-api:
	docker compose logs -f rest-api

logs-filler:
	docker compose logs -f db-filler

logs-socket:
	docker compose logs -f socket-server

logs-explorer:
	docker compose logs -f explorer

# Restart specific service
restart-api:
	docker compose restart rest-api

restart-filler:
	docker compose restart db-filler

restart-socket:
	docker compose restart socket-server

restart-explorer:
	docker compose restart explorer

# Clean volumes
clean:
	docker compose down -v
	docker volume rm qaspa_postgres_data qaspa_qaspad_data 2>/dev/null || true

# Build images
build:
	docker compose build

build-api:
	docker compose build rest-api

build-filler:
	docker compose build db-filler

build-socket:
	docker compose build socket-server

build-explorer:
	docker compose build explorer

# Database
db-shell:
	docker compose exec postgres psql -U qaspa -d qaspa

db-migrate:
	@echo "Migrations run with goose (to be added to qaspa-rest-api at the implementation stage)."

# Status
status:
	docker compose ps

# Health check
health:
	@echo "=== REST API ==="
	@curl -s http://localhost:8080/ping || echo "REST API not responding"
	@echo "\n=== Socket Server ==="
	@curl -s http://localhost:8081/health || echo "Socket server not responding"
	@echo "\n=== Explorer ==="
	@curl -s -o /dev/null -w "%{http_code}" http://localhost:3000 || echo "Explorer not responding"

# Tools profile (Adminer)
tools:
	docker compose --profile tools up -d adminer
```

---

## Scripts

### services/scripts/init-dev.sh

```bash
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

# Network
NETWORK=testnet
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
until docker compose exec -T postgres pg_isready -U qaspa; do
    sleep 2
done

# Migrations: run by hand at the early stage (see docs/explorer/02_data_model_and_queries.md).
# Automation comes after `qaspa-rest-api` is implemented (goose in a container or a separate migrate job).

# Wait for qaspad sync
echo "Waiting for qaspad to sync..."
echo "(This may take a while on first run)"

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
```

### services/scripts/reset-db.sh

```bash
#!/bin/bash
set -e

echo "=== Resetting Database ==="
echo "WARNING: This will delete all indexed data!"
read -p "Are you sure? (y/N) " -n 1 -r
echo

if [[ $REPLY =~ ^[Yy]$ ]]; then
    # Stop db-filler first
    docker compose stop db-filler
    
    # Drop and recreate database
    docker compose exec postgres psql -U qaspa -c "DROP DATABASE IF EXISTS qaspa;"
    docker compose exec postgres psql -U qaspa -c "CREATE DATABASE qaspa;"
    
    # Migrations are run by hand (see docs/explorer/02_data_model_and_queries.md).
    
    # Restart db-filler
    docker compose start db-filler
    
    echo "Database reset complete!"
else
    echo "Cancelled."
fi
```

---

## Local development without Docker

To develop separate components:

### REST API

```bash
cd api

# Install dependencies
go mod download

# Start PostgreSQL locally or with Docker
docker run -d --name postgres \
    -e POSTGRES_USER=qaspa \
    -e POSTGRES_PASSWORD=qaspa \
    -e POSTGRES_DB=qaspa \
    -p 5432:5432 \
    postgres:15-alpine

# Set up the environment
export DATABASE_URL="postgresql://qaspa:qaspa@localhost:5432/qaspa"
export PORT=8080
export LOG_LEVEL=debug

# Run migrations
goose -dir db/migrations postgres "$DATABASE_URL" up

# Start the API
go run ./cmd/api
```

### Frontend

```bash
cd explorer

# Install dependencies
npm install

# Set up the environment
cp .env.example .env.local
# Edit .env.local

# Start the dev server
npm run dev
```

### Socket Server

```bash
cd socket

# Create a venv
python -m venv venv
source venv/bin/activate

# Install dependencies
pip install -r requirements.txt

# Set up the environment
export KASPAD_HOST=localhost:16110
export PORT=8081

# Start
python server.py
```

---

## Troubleshooting

### PostgreSQL does not start

```bash
# Check the logs
docker compose logs postgres

# Check whether the port is in use
lsof -i :5432

# Reset the volume
docker compose down -v
docker volume rm qaspa_postgres_data
```

### qaspad does not sync

```bash
# Check the logs
docker compose logs qaspad

# Check the connection
docker compose exec qaspad grpcurl -plaintext localhost:16110 list

# Delete the data and sync again
docker compose down
docker volume rm qaspa_qaspad_data
docker compose up -d qaspad
```

### The REST API does not answer

```bash
# Check the logs
docker compose logs rest-api

# Check the database connection
docker compose exec rest-api wget -q -O- http://localhost:8080/health

# Restart
docker compose restart rest-api
```

### Frontend CORS errors

Check that `CORS_ALLOWED_ORIGINS` in `.env` includes the frontend origin.

---

## Stage completion checklist

- [ ] docker-compose.yml created and working
- [ ] All Dockerfiles created
- [ ] Makefile with commands created
- [ ] Init script created and working
- [ ] All services start
- [ ] Health checks pass
- [ ] The frontend opens and shows data
- [ ] Realtime events arrive
- [ ] Troubleshooting documentation written

