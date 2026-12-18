# Qaspa Explorer E2E Tests

End-to-end тесты для Qaspa Explorer. Тесты проверяют полный цикл работы:
майнинг блоков → индексация db-filler → доступ через REST API.

## Требования

- Docker & Docker Compose
- Python 3.11+
- Make
- `EXPECTED_GENESIS_HASH` (the pq-devnet-1 Genesis hash). db-filler is the Rust indexer writer
  (`services/indexer/rust`); it accepts only a pq-devnet-1 node, so the testnet stack's nodes must run `--pq-devnet`
  (today `testnet/compose/docker-compose.devnet.yml` runs `--devnet`; changing it is a C/N decision).

## Структура

```
explorer/
├── docker-compose.e2e.yml    # Расширяет testnet compose
├── pytest.ini                # Конфигурация pytest
├── conftest.py               # Pytest fixtures
├── requirements.txt          # Python зависимости
├── Makefile                  # Команды запуска
├── helpers/
│   ├── api_client.py         # HTTP клиент REST API
│   └── testnet_client.py     # Клиент testnet controller
└── tests/
    ├── test_api_endpoints.py     # Тесты API endpoints
    ├── test_blocks_indexing.py   # Тесты индексации блоков
    ├── test_transactions.py      # Тесты транзакций
    └── test_data_consistency.py  # Тесты консистентности данных
```

## Быстрый старт

```bash
# Установить Python зависимости
make install

# Запустить полный цикл тестов (up -> test -> down)
make test
```

## Команды

| Команда | Описание |
|---------|----------|
| `make install` | Установить Python зависимости |
| `make up` | Запустить testnet + db-filler + rest-api |
| `make down` | Остановить все сервисы |
| `make test` | Полный цикл: up → test → down |
| `make test-only` | Только тесты (окружение уже запущено) |
| `make logs` | Показать логи всех сервисов |
| `make logs-filler` | Логи db-filler |
| `make logs-api` | Логи rest-api |
| `make clean` | Полная очистка всех данных |
| `make status` | Статус сервисов |
| `make health` | Проверка здоровья сервисов |

## Архитектура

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

## Тесты

### test_api_endpoints.py
Базовые тесты API endpoints:
- `test_ping` - GET /ping
- `test_health` - GET /health
- `test_blockdag_info` - GET /info/blockdag
- `test_blocks_list` - GET /blocks
- `test_block_by_hash` - GET /blocks/{hash}
- `test_transactions_list` - GET /transactions
- `test_transaction_search` - POST /transactions/search

### test_blocks_indexing.py
Тесты индексации блоков:
- `test_blocks_are_mined_and_indexed` - полный цикл майнинг → API
- `test_block_daa_score_increases` - DAA score растёт
- `test_blocks_have_required_fields` - все поля присутствуют
- `test_continuous_block_production` - непрерывный майнинг (slow)

### test_transactions.py
Тесты транзакций:
- `test_coinbase_transactions_indexed` - coinbase транзакции
- `test_transaction_has_required_fields` - обязательные поля
- `test_transaction_outputs_have_amounts` - суммы в outputs
- `test_transaction_search_returns_matching` - поиск работает

### test_data_consistency.py
Тесты консистентности данных:
- `test_block_count_matches_db` - количество блоков API == DB
- `test_transactions_linked_to_blocks` - транзакции привязаны к блокам
- `test_no_duplicate_blocks` - нет дубликатов блоков
- `test_no_duplicate_transactions` - нет дубликатов транзакций

## Конфигурация

Переменные окружения:

| Переменная | Default | Описание |
|------------|---------|----------|
| `API_URL` | `http://localhost:8080` | URL REST API |
| `TESTNET_API` | `http://localhost:8081` | URL testnet controller |
| `DB_URL` | `postgresql://qaspa:qaspa_dev@localhost:5434/qaspa_testnet` | PostgreSQL URL |

## Troubleshooting

### Тесты падают с timeout
```bash
# Проверить что сервисы запущены
make status

# Проверить здоровье
make health

# Посмотреть логи
make logs
```

### db-filler не индексирует
```bash
# Проверить логи db-filler
make logs-filler

# Проверить что kaspad доступен
docker exec e2e_db_filler ping -c 1 172.28.0.10
```

### REST API не отвечает
```bash
# Проверить логи API
make logs-api

# Проверить здоровье PostgreSQL
docker exec -it postgres psql -U qaspa -d qaspa_testnet -c "SELECT 1"
```

### Полный сброс
```bash
make clean
make up
```
