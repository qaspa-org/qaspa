# Qaspa Pool

> Restored development snapshot in the Qaspa monorepo. Production/mainnet readiness is not established; see [service status](../README.md). Historical feature claims below require fresh validation.

Mining pool for Qaspa (Kaspa fork with stealth addresses and MLDSA post-quantum signatures).

## Features

- **Stratum Protocol** - Compatible with standard mining software
- **Stealth Addresses** - Privacy-preserving payouts using `qs1`/`qstest1` addresses
- **Variable Difficulty** - Automatic difficulty adjustment per miner
- **Crescendo Ready** - Supports 10 BPS with proper mass field handling
- **Operations tooling** - Health checks, Prometheus metrics, Grafana dashboards

## Requirements

- Node.js 22+
- PostgreSQL 16+
- Redis 7+
- Qaspa node with RPC enabled

## Quick Start

```bash
# Install dependencies
npm install

# Copy environment config
cp docker/.env.example .env
# Edit .env with your settings

# Run in development mode
npm run dev

# Run tests
npm test

# Build for production
npm run build
```

## Docker Deployment

```bash
# Build and start all services
make build
make start

# View logs
make logs

# Stop
make stop
```

## Configuration

See `.env.example` for all configuration options.

Key settings:

| Variable | Description | Default |
|----------|-------------|---------|
| `QASPA_WRPC_URL` | Qaspa node wRPC endpoint | `ws://localhost:17210` |
| `POOL_ADDRESS` | Pool payout address | Required |
| `STRATUM_PORT` | Stratum server port | `3333` |
| `STEALTH_PAYOUTS_ENABLED` | Enable stealth address payouts | `true` |

## Project Structure

```
src/
├── index.ts          # Entry point
├── config/           # Configuration loader
├── stratum/          # Stratum server
├── pool/             # Pool logic
├── stealth/          # Stealth address support
├── treasury/         # Payout management
├── database/         # PostgreSQL
├── monitoring/       # Prometheus metrics
├── types/            # TypeScript types
└── utils/            # Utilities (logger, shutdown)
```

## Development

```bash
# Lint
npm run lint

# Format
npm run format

# Type check
npm run type-check

# Run tests with coverage
npm run test:coverage
```

<!-- coderabbit-ai-generated:v1 -->

<!-- coderabbit-ai-generated-section:v1:88085a056b1325e8bf90a596c33fde61ce3003dcdf1730bcb998dd7214fc0128 -->

## Stealth payout upgrade

Stop every payout worker before updating and apply the database migration before restarting them. The migration keeps all old unconfirmed rows reserved, including rows marked failed. Audit the old payout history and wallet transactions for unresolved payments and any duplicates that already settled.

New payouts are settled only after the node reports the stored transaction ID as accepted. A timeout, a missing transaction, or a lost RPC response does not release the reservation. If the node no longer has the required chain history, reconcile the transaction against a node that has it. Keep unresolved rows held until you can verify the outcome. With payout workers stopped, reconcile accepted outputs with the ledger exactly once. For a transfer independently verified never to have paid and unable to settle later, operators can mark its rows failed and set `reservation_released` to true so the balance is eligible again.

## License

<!-- /coderabbit-ai-generated:v1 -->

MIT
