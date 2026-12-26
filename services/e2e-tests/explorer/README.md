# Qaspa Explorer E2E Tests

End-to-end tests for Qaspa Explorer. The tests check the full cycle:
block mining → indexing by db-filler → access through the REST API.

## Requirements

- Docker & Docker Compose
- Python 3.11+
- Make
- `EXPECTED_GENESIS_HASH` (the pq-devnet-1 Genesis hash). db-filler is the Rust indexer writer
  (`services/indexer/rust`); it accepts only a pq-devnet-1 node, so the testnet stack's nodes must run `--pq-devnet`
  (today `testnet/compose/docker-compose.devnet.yml` runs `--devnet`; changing it is a C/N decision).

## Structure

```
explorer/
├── docker-compose.e2e.yml    # Extends the testnet compose
├── pytest.ini                # pytest configuration
├── conftest.py               # Pytest fixtures
├── requirements.txt          # Python dependencies
├── Makefile                  # Run commands
├── helpers/
│   ├── api_client.py         # REST API HTTP client
│   └── testnet_client.py     # Testnet controller client
└── tests/
    ├── test_api_endpoints.py     # API endpoint tests
    ├── test_blocks_indexing.py   # Block indexing tests
    ├── test_transactions.py      # Transaction tests
    └── test_data_consistency.py  # Data consistency tests
```

## Quick start

```bash
# Install Python dependencies
make install

# Run the full test cycle (up -> test -> down)
make test
```

## Commands

| Command | Description |
|---------|----------|
| `make install` | Install Python dependencies |
| `make up` | Start testnet + db-filler + rest-api |
| `make down` | Stop all services |
| `make test` | Full cycle: up → test → down |
| `make test-only` | Tests only (the environment is already running) |
| `make logs` | Show the logs of all services |
| `make logs-filler` | db-filler logs |
| `make logs-api` | rest-api logs |
| `make clean` | Delete all data |
| `make status` | Status of the services |
| `make health` | Health check of the services |

## Architecture

```
┌─────────────────────────────────────────────────────────────┐
│                      E2E Test Suite                          │
│  ┌─────────────────────────────────────────────────────┐    │
│  │                  pytest + httpx                       │    │
│  └──────────────────────┬──────────────────────────────┘    │
│                          │                                   │
│     ┌────────────────────┼────────────────────┐             │
│     ▼                    ▼                    ▼             │
│  REST API            DB (direct)        Testnet             │
│  :8080               :5434              Controller          │
│                                          :8081              │
└──────────────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────────────┐
│                     Docker Services                          │
│                                                              │
│  ┌──────────────┐   ┌──────────────┐   ┌──────────────┐    │
│  │   rest-api   │   │  db-filler   │   │   postgres   │    │
│  │  172.28.0.31 │   │  172.28.0.30 │   │  172.28.0.5  │    │
│  └──────┬───────┘   └──────┬───────┘   └──────────────┘    │
│         │                   │                                │
│         └───────────┬───────┘                               │
│                     ▼                                        │
│  ┌─────────────────────────────────────────────────────┐    │
│  │                    Testnet                           │    │
│  │  ┌────────┐    ┌────────┐    ┌────────┐             │    │
│  │  │  seed  │◄──►│ peer-1 │◄──►│ peer-2 │             │    │
│  │  │  :16210│    │  :16310│    │  :16410│             │    │
│  │  └────────┘    └────────┘    └────────┘             │    │
│  │        ▲                                             │    │
│  │        │                                             │    │
│  │  ┌─────┴──────┐                                     │    │
│  │  │ controller │                                      │    │
│  │  │    :8081   │                                      │    │
│  │  └────────────┘                                      │    │
│  └─────────────────────────────────────────────────────┘    │
└─────────────────────────────────────────────────────────────┘
```

## Tests

### test_api_endpoints.py
Basic API endpoint tests:
- `test_ping` - GET /ping
- `test_health` - GET /health
- `test_blockdag_info` - GET /info/blockdag
- `test_blocks_list` - GET /blocks
- `test_block_by_hash` - GET /blocks/{hash}
- `test_transactions_list` - GET /transactions
- `test_transaction_search` - POST /transactions/search

### test_blocks_indexing.py
Block indexing tests:
- `test_blocks_are_mined_and_indexed` - full cycle mining → API
- `test_block_daa_score_increases` - the DAA score grows
- `test_blocks_have_required_fields` - all fields are present
- `test_continuous_block_production` - continuous mining (slow)

### test_transactions.py
Transaction tests:
- `test_coinbase_transactions_indexed` - coinbase transactions
- `test_transaction_has_required_fields` - required fields
- `test_transaction_outputs_have_amounts` - amounts in outputs
- `test_transaction_search_returns_matching` - search works

### test_data_consistency.py
Data consistency tests:
- `test_block_count_matches_db` - number of blocks in the API == DB
- `test_transactions_linked_to_blocks` - transactions are linked to blocks
- `test_no_duplicate_blocks` - no duplicate blocks
- `test_no_duplicate_transactions` - no duplicate transactions

## Configuration

Environment variables:

| Variable | Default | Description |
|------------|---------|----------|
| `API_URL` | `http://localhost:8080` | URL REST API |
| `TESTNET_API` | `http://localhost:8081` | URL testnet controller |
| `DB_URL` | `postgresql://qaspa:qaspa_dev@localhost:5434/qaspa_testnet` | PostgreSQL URL |

## Troubleshooting

### Tests fail with a timeout
```bash
# Check that the services are running
make status

# Check their health
make health

# Look at the logs
make logs
```

### db-filler does not index
```bash
# Check the db-filler logs
make logs-filler

# Check that kaspad is reachable
docker exec e2e_db_filler ping -c 1 172.28.0.10
```

### The REST API does not answer
```bash
# Check the API logs
make logs-api

# Check the health of PostgreSQL
docker exec -it postgres psql -U qaspa -d qaspa_testnet -c "SELECT 1"
```

### Full reset
```bash
make clean
make up
```
