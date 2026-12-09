# Qaspa Faucet

> Restored development snapshot in the Qaspa monorepo. Production/mainnet readiness is not established; see [service status](../README.md). Historical feature claims below require fresh validation.

A development faucet API for the Qaspa Network, built with Rust using Domain-Driven Design principles.

[![CI](https://github.com/qaspa/faucet/actions/workflows/ci.yml/badge.svg)](https://github.com/qaspa/faucet/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://opensource.org/licenses/MIT)

## Features

- **Multi-Network Support**: Mainnet, Testnet, Devnet
- **Rate Limiting**: Per-IP and per-address limits with Redis
- **CAPTCHA Protection**: Cloudflare Turnstile integration
- **Idempotency**: Duplicate request handling with idempotency keys
- **Health Checks**: Kubernetes-ready liveness and readiness probes
- **Prometheus Metrics**: Full observability with counters, histograms, gauges
- **Admin API**: Rate limit reset, whitelist management, cache control
- **Key Rotation**: Hot-swap signing keys without downtime
- **Security**: Rate limiting, input validation, security headers, audit logging

## Quick Start

### Prerequisites

- Rust 1.75+
- PostgreSQL 15+
- Redis 7+
- Docker (optional)

### Local Development

```bash
# Clone the repository
git clone https://github.com/qaspa-org/qaspa.git
cd qaspa/services/faucet

# Copy example config
cp config/default.toml config/local.toml

# Edit configuration
$EDITOR config/local.toml

# Run with cargo
cargo run -- --config config/local.toml

# Or with Docker Compose
docker-compose -f deploy/compose/docker-compose.dev.yml up
```

### Running Tests

```bash
# Unit tests
cargo test --lib

# E2E tests (mocked)
cargo test --test e2e_tests -- --skip integration::

# Integration tests (requires Docker for testcontainers)
cargo test --test e2e_tests integration::

# All tests
cargo test
```

## API Endpoints

### Public Endpoints

| Method | Endpoint | Description |
|--------|----------|-------------|
| `POST` | `/api/v1/{network}/claim` | Request funds from faucet |
| `GET` | `/api/v1/{network}/claim/{address}/history` | Get claim history |
| `GET` | `/api/v1/{network}/status` | Network status and balance |
| `GET` | `/health` | Liveness probe |
| `GET` | `/ready` | Readiness probe |
| `GET` | `/health/detailed` | Detailed health status |
| `GET` | `/metrics` | Prometheus metrics |

### Admin Endpoints (requires authentication)

| Method | Endpoint | Description |
|--------|----------|-------------|
| `POST` | `/admin/rate-limit/reset` | Reset rate limits |
| `GET` | `/admin/whitelist` | List whitelisted addresses |
| `POST` | `/admin/whitelist` | Add to whitelist |
| `DELETE` | `/admin/whitelist/{address}` | Remove from whitelist |
| `POST` | `/admin/cache/clear` | Clear cache |
| `GET` | `/admin/keys/status` | Key rotation status |
| `POST` | `/admin/keys/rotate` | Initiate key rotation |

### Claim Request

```bash
curl -X POST https://faucet.qaspa.network/api/v1/testnet/claim \
  -H "Content-Type: application/json" \
  -d '{
    "address": "kaspatest:qz...",
    "captcha_token": "cf-turnstile-token",
    "idempotency_key": "unique-request-id"
  }'
```

**Response:**
```json
{
  "claim_id": "550e8400-e29b-41d4-a716-446655440000",
  "transaction_id": "abc123...",
  "amount": "1.0",
  "amount_sompi": 100000000,
  "status": "completed",
  "message": "Successfully sent 1.0 KAS"
}
```

## Configuration

Configuration is loaded from TOML files and can be overridden with environment variables.

```toml
# config/default.toml

[server]
host = "0.0.0.0"
port = 8080

[database]
url = "postgres://user:pass@localhost/faucet"
max_connections = 50
min_connections = 10

[redis]
url = "redis://localhost:6379"

[rate_limit]
requests_per_ip = 10
requests_per_address = 3
window_seconds = 3600

[captcha]
enabled = true
secret_key = "your-turnstile-secret"
verify_url = "https://challenges.cloudflare.com/turnstile/v0/siteverify"

[networks.testnet]
enabled = true
node_url = "ws://localhost:17210"
private_key = "your-private-key"
faucet_address = "kaspatest:qz..."
amount_per_claim = 1.0

[admin]
enabled = true
token = "your-admin-token"
```

### Environment Variables

All config values can be overridden with environment variables using the `FAUCET__` prefix:

```bash
FAUCET__SERVER__PORT=9090
FAUCET__DATABASE__URL=postgres://...
FAUCET__REDIS__URL=redis://...
FAUCET__NETWORKS__TESTNET__ENABLED=true
```

## Architecture

```
src/
├── api/                    # HTTP layer (Axum router, middleware)
├── bootstrap/              # Application startup and DI
├── features/
│   ├── claim/              # Core claim functionality
│   │   ├── domain/         # Entities, Value Objects, Domain Events
│   │   ├── application/    # Use Cases, Commands, Queries
│   │   ├── infrastructure/ # Repositories, External Services
│   │   └── presentation/   # HTTP Handlers, DTOs
│   ├── rate_limit/         # Rate limiting feature
│   ├── health/             # Health checks
│   ├── metrics/            # Prometheus metrics
│   ├── admin/              # Admin API
│   └── keys/               # Key rotation
└── shared/                 # Shared domain and infrastructure
```

### Design Patterns

- **Domain-Driven Design (DDD)**: Bounded contexts, aggregates, value objects
- **Hexagonal Architecture**: Ports and adapters for infrastructure isolation
- **CQRS**: Separate command and query handlers
- **Repository Pattern**: Abstract data persistence
- **Dependency Injection**: Shaku container for compile-time DI

## Deployment

### Docker

```bash
# Build image (from parent qaspa repo)
docker build -f faucet/deploy/docker/Dockerfile -t qaspa-faucet:latest .

# Run container
docker run -p 8080:8080 \
  -e FAUCET__DATABASE__URL=postgres://... \
  -e FAUCET__REDIS__URL=redis://... \
  qaspa-faucet:latest
```

### Kubernetes

```bash
# Deploy to staging
kubectl kustomize deploy/k8s/overlays/staging | kubectl apply -f -

# Deploy to production
kubectl kustomize deploy/k8s/overlays/production | kubectl apply -f -
```

### Kubernetes Resources

- **Deployment**: Auto-scaling with HPA (2-10 replicas)
- **Service**: ClusterIP with health check endpoints
- **Ingress**: TLS termination with cert-manager
- **ConfigMap**: Application configuration
- **Secret**: Sensitive credentials
- **PodDisruptionBudget**: Ensures availability during updates
- **NetworkPolicy**: Restricts pod communication

## Monitoring

### Health Endpoints

```bash
# Liveness (simple)
curl http://localhost:8080/health

# Readiness (checks dependencies)
curl http://localhost:8080/ready

# Detailed (full status)
curl http://localhost:8080/health/detailed
```

### Prometheus Metrics

```bash
curl http://localhost:8080/metrics
```

**Available Metrics:**

| Metric | Type | Description |
|--------|------|-------------|
| `faucet_claims_total` | Counter | Total claims by network/status |
| `faucet_claims_amount_sompi_total` | Counter | Total SOMPI distributed |
| `faucet_errors_total` | Counter | Errors by type |
| `faucet_rate_limit_hits_total` | Counter | Rate limit violations |
| `faucet_claim_duration_seconds` | Histogram | Claim processing time |
| `faucet_request_duration_seconds` | Histogram | HTTP request duration |
| `faucet_balance_sompi` | Gauge | Current faucet balance |

## Backup & Recovery

Automated backups are configured via Kubernetes CronJobs:

- **PostgreSQL**: Daily full backup + WAL archiving
- **Redis**: RDB snapshots every 6 hours

See `deploy/backup/` for scripts and configuration.

Disaster recovery procedures: `docs/disaster-recovery.md`

## Development

### Project Structure

```
faucet/
├── src/                    # Application source code
├── migration/              # Database migrations (SeaORM)
├── tests/                  # Integration and E2E tests
├── config/                 # Configuration files
├── deploy/
│   ├── docker/             # Dockerfiles
│   ├── k8s/                # Kubernetes manifests
│   ├── compose/            # Docker Compose files
│   └── backup/             # Backup scripts
├── docs/                   # Documentation
└── .github/workflows/      # CI/CD pipelines
```

### Running Migrations

```bash
# Run all pending migrations
cargo run -p migration -- up

# Rollback last migration
cargo run -p migration -- down

# Check migration status
cargo run -p migration -- status
```

### Code Quality

```bash
# Format code
cargo fmt

# Lint
cargo clippy --all-targets --all-features -- -D warnings

# Security audit
cargo audit
```

## Test Coverage

| Category | Tests | Coverage |
|----------|-------|----------|
| Unit Tests | 210 | Core business logic |
| E2E API Tests | 90 | HTTP endpoints (mocked) |
| Integration Tests | 30 | PostgreSQL + Redis (testcontainers) |
| **Total** | **330** | |

## Contributing

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Commit your changes (`git commit -m 'Add amazing feature'`)
4. Push to the branch (`git push origin feature/amazing-feature`)
5. Open a Pull Request

### Commit Convention

Follow [Conventional Commits](https://www.conventionalcommits.org/):

- `feat:` New feature
- `fix:` Bug fix
- `docs:` Documentation
- `refactor:` Code refactoring
- `test:` Adding tests
- `chore:` Maintenance

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.

## Support

- **Issues**: [GitHub Issues](https://github.com/qaspa/faucet/issues)
- **Discussions**: [GitHub Discussions](https://github.com/qaspa/faucet/discussions)
