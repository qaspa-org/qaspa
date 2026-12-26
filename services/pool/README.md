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

<!-- coderabbit-ai-generated:v1 -->

<!-- coderabbit-ai-generated-section:v1:015e2ef97fc6c68b39651b9d603361c98a3ea98769c610120ee744a54431be94 -->

## Payout reconciliation

Before upgrading a payment worker, stop all workers that use the pool database and apply the payout confirmation migration through the deployment's existing Prisma or SQL migration path. Restart workers only after the schema has the `confirmation_anchor` column. Do not run old payment workers against this database after the upgrade.

The worker records each output and its transaction before broadcasting the payout. It debits all associated balances together when the node reports that the transaction was accepted. An RPC error, a missing transaction, or the payout timeout leaves the affected miners reserved; the timeout only triggers a log message.

Review outstanding rows from before the upgrade and transactions the node can no longer verify, for example if it has pruned the anchor. For older rows, verify each intended output on chain: the old worker could lose the transaction ID or store a batch ID without proving the output was paid. For a verified payment, record confirmation and debit the balance once in the same database transaction. Use `CANCELLED` only after establishing that the payout did not and cannot settle. Leave uncertain rows reserved. Use a trusted historical node or equivalent chain data when the configured node no longer has the evidence.

## Configuration

<!-- /coderabbit-ai-generated:v1 -->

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

## License

MIT
