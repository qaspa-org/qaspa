# Stage 5: REST API endpoint contract

## Goal

Fix the REST API contract for Qaspa Explorer. It is mostly compatible with `api.kaspa.org`, with extensions for stealth and MLDSA.

---

## Base URL

```
Production: https://api.qaspa.org
Local:      http://localhost:8080
```

---

## General rules

### Response format

All responses are JSON. Successful responses return the data directly, without a wrapper.

### Address prefixes (display vs accepted input)

Project approach:
- **API responses and the UI show** regular addresses with `qaspa*` prefixes (for example `qaspa:...`, `qaspatest:...`).
- **Input (path/query/body) accepts** both `kaspa*` and `qaspa*` as aliases of the same network prefix.
- **Stealth prefixes do not change**: `qs` / `qstest` (they are not aliases of regular prefixes).

### Naming convention (matters for compatibility with `qaspa-explorer-ng`)

The frontend currently expects **two styles** (as in `api.kaspa.org`):
- **Blocks/info** often use the kaspad RPC format (camelCase inside objects, for example `header.hashMerkleRoot`).
- **Transactions/addresses** use the REST format (snake_case, for example `transaction_id`, `script_public_key_address`).

The Qaspa REST API keeps these expectations so that the frontend needs few changes.

### Errors

```json
{
  "error": "Block not found",
  "code": "NOT_FOUND"
}
```

HTTP codes:
- `200`: success
- `400`: invalid request (bad hash format, etc.)
- `404`: not found
- `429` — rate limit
- `500`: internal error

### Pagination

Query parameters:
- `limit`: number of records (default: 20, max: 100)
- `offset`: offset (default: 0)

A paginated response is NOT wrapped (as in the original); an array is returned.

### Nullable fields

**Important for Qaspa**: the `script_public_key_address` field can be `null` for:
- Stealth outputs (script_version = 16)
- Non-standard scripts

Clients must handle this correctly.

---

## Endpoints

### Blocks

#### GET /blocks/:hash

Get a block by hash.

**Query params:**
- `includeColor` (bool, default: false): include the block colour

**Response:**

```json
{
  "header": {
    "version": 1,
    "hashMerkleRoot": "abc123...",
    "acceptedIdMerkleRoot": "def456...",
    "utxoCommitment": "ghi789...",
    "timestamp": "1703001234567",
    "bits": 453115127,
    "nonce": "12345678901234567890",
    "daaScore": "50000000",
    "blueWork": "1a2b3c...",
    "blueScore": "49999000",
    "pruningPoint": "xyz...",
    "parents": [
      {
        "parentHashes": ["parent1hash...", "parent2hash..."]
      }
    ]
  },
  "transactions": [
    {
      "inputs": [...],
      "outputs": [...],
      "subnetworkId": "0000...",
      "payload": "",
      "verboseData": {
        "transactionId": "tx123...",
        "hash": "tx123...",
        "computeMass": 1234,
        "blockHash": "block...",
        "blockTime": 1703001234567
      },
      "lockTime": 0,
      "gas": 0,
      "mass": 1234,
      "version": 0
    }
  ],
  "verboseData": {
    "hash": "blockhash...",
    "difficulty": 1234567890.12,
    "selectedParentHash": "parent...",
    "transactionIds": ["tx1...", "tx2..."],
    "blueScore": "49999000",
    "childrenHashes": [],
    "mergeSetBluesHashes": [],
    "mergeSetRedsHashes": [],
    "isChainBlock": true
  },
  "extra": {
    "color": "#ff0000",
    "minerAddress": "qaspa:...",
    "minerInfo": "pool-name"
  }
}
```

#### GET /blocks

List of the latest blocks.

**Query params:**
- `limit` (int, default: 20)
- `offset` (int, default: 0)
- `lowHash` (string, optional): start after this hash

**Response:** array of blocks (simplified format)

```json
[
  {
    "hash": "abc123...",
    "daaScore": 50000000,
    "blueScore": 49999000,
    "timestamp": "1703001234567",
    "isChainBlock": true,
    "txCount": 5,
    "minerAddress": "qaspa:..."
  }
]
```

---

### Transactions

#### GET /transactions/:txid

Get a transaction by ID.

**Query params:**
- `resolve_previous_outpoints` (string: "no" | "light" | "full", default: "no")
  - `no`: do not resolve prevouts
  - `light`: address + amount only
  - `full`: the full output (not implemented, falls back to light)

**Response:**

```json
{
  "subnetwork_id": "0000...",
  "transaction_id": "tx123...",
  "hash": "tx123...",
  "mass": "1234",
  "payload": "",
  "block_hash": ["block1...", "block2..."],
  "block_time": 1703001234567,
  "is_accepted": true,
  "accepting_block_hash": "block1...",
  "accepting_block_blue_score": 49999000,
  "accepting_block_time": 1703001234567,
  "inputs": [
    {
      "transaction_id": "tx123...",
      "index": 0,
      "previous_outpoint_hash": "prevtx...",
      "previous_outpoint_index": "0",
      "previous_outpoint_resolved": {
        "transaction_id": "prevtx...",
        "index": 0,
        "amount": 100000000,
        "script_public_key": "20abc...",
        "script_public_key_address": "qaspa:...",
        "script_public_key_type": "pubkey",
        "accepting_block_hash": "..."
      },
      "previous_outpoint_address": "qaspa:...",
      "previous_outpoint_amount": 100000000,
      "signature_script": "41abc...",
      "sig_op_count": "1"
    }
  ],
  "outputs": [
    {
      "transaction_id": "tx123...",
      "index": 0,
      "amount": 50000000,
      "script_public_key": "20def...",
      "script_public_key_address": "qaspa:...",
      "script_public_key_type": "pubkey",
      "accepting_block_hash": "block1..."
    },
    {
      "transaction_id": "tx123...",
      "index": 1,
      "amount": 49990000,
      "script_public_key": "10ghi...",
      "script_public_key_address": null,
      "script_public_key_type": "stealth",
      "accepting_block_hash": "block1...",
      "stealth_data": {
        "view_tag": 42,
        "ephemeral_pubkey": "02abc...",
        "destination_pubkey": "03def...",
        "anchor_hint": "anchor123..."
      }
    }
  ]
}
```

**Important**: `script_public_key_address` can be `null` for stealth outputs!

#### POST /transactions/search

Search for transactions.

**Request body:**

```json
{
  "transactionIds": ["tx1...", "tx2...", "tx3..."]
}
```

**Response:** array of transactions (as in GET)

#### GET /addresses/:address/full-transactions-page (compatibility with the current hooks)

`qaspa-explorer-ng` currently uses an endpoint that paginates through headers:
- `X-Next-Page-Before`
- `X-Next-Page-After`
- `X-Page-Count`

**Query params (as in the hook):**
- `limit` (int)
- `before` (int)
- `after` (int)
- `fields` (string)
- `resolve_previous_outpoints` ("no"|"light"|"full")

**Response:** array of transactions (snake_case, as `Transaction` in the hook).

---

### Addresses

#### GET /addresses/:address/balance

Address balance (non-stealth addresses only).

**Response:**

```json
{
  "address": "qaspa:qz...",
  "balance": 123456789000
}
```

**Note**: for stealth addresses (`qs:...`) it returns `400 Bad Request` with an explanation.

#### GET /addresses/:address/utxos

UTXOs of an address.

**Response:**

```json
[
  {
    "address": "qaspa:qz...",
    "outpoint": {
      "transactionId": "tx123...",
      "index": 0
    },
    "utxoEntry": {
      "amount": "50000000",
      "scriptPublicKey": {
        "scriptPublicKey": "20abc...",
        "version": 0
      },
      "blockDaaScore": "50000000",
      "isCoinbase": false
    }
  }
]
```

#### GET /addresses/:address/transactions-count

Number of transactions of an address.

**Response:**

```json
{
  "total": 42
}
```

#### GET /addresses/:address/full-transactions

Transaction history of an address.

**Query params:**
- `limit` (int, default: 20)
- `offset` (int, default: 0)
- `resolve_previous_outpoints` (string, default: "light")

**Response:** array of transactions (as in GET /transactions/:txid)

---

### Stealth (Qaspa-specific)

#### GET /blocks/:hash/view-tags

Stealth outputs of one block.

**Response:**

```json
{
  "block_hash": "abc123...",
  "block_daa_score": 50000000,
  "stealth_outputs": [
    {
      "transaction_id": "tx123...",
      "output_index": 1,
      "view_tag": 42,
      "ephemeral_pubkey": "02abc...",
      "destination_pubkey": "03def...",
      "amount": 100000000,
      "is_coinbase": false,
      "anchor_hint": "anchor123..."
    }
  ],
  "total_count": 15
}
```

#### GET /stealth/outputs

List of all stealth outputs (paginated).

**Query params:**
- `limit` (int, default: 100)
- `cursor` (string, optional): pagination cursor
- `unspent_only` (bool, default: false)

**Response:**

```json
{
  "outputs": [
    {
      "transaction_id": "tx123...",
      "output_index": 1,
      "view_tag": 42,
      "ephemeral_pubkey": "02abc...",
      "destination_pubkey": "03def...",
      "amount": 100000000,
      "block_hash": "block...",
      "block_daa_score": 50000000,
      "block_time": 1703001234567,
      "is_coinbase": false,
      "is_spent": false,
      "anchor_hint": "anchor123..."
    }
  ],
  "next_cursor": "cursor_abc123"
}
```

#### GET /stealth/scan

Scan stealth outputs by view tag (for wallets).

**Query params:**
- `view_tag` (int, required) — 0-255
- `from_daa` (int, default: 0): start from this DAA score
- `limit` (int, default: 1000)

**Response:**

```json
{
  "outputs": [
    {
      "transaction_id": "tx123...",
      "output_index": 1,
      "view_tag": 42,
      "ephemeral_pubkey": "02abc...",
      "destination_pubkey": "03def...",
      "amount": 100000000,
      "block_hash": "block...",
      "block_daa_score": 50000000,
      "block_time": 1703001234567,
      "anchor_hint": "anchor123..."
    }
  ],
  "last_daa_score": 50001000,
  "has_more": true
}
```

---

### MLDSA (Qaspa-specific, optional)

#### GET /mldsa/anchors

List of registered MLDSA anchors.

**Response:**

```json
{
  "anchors": [
    {
      "anchor": "anchor123...",
      "level": 3,
      "registered_at_daa": 49000000,
      "delegation_count": 5
    }
  ]
}
```

#### GET /mldsa/anchors/:anchor/delegations

Delegations by anchor.

**Response:**

```json
{
  "anchor": "anchor123...",
  "delegations": [
    {
      "account_id": "acc123",
      "spend_pubkey": "02abc...",
      "scan_pubkey": "03def...",
      "valid_from_daa": 49000000,
      "valid_until_daa": 99999999,
      "nonce": 1,
      "status": "active"
    }
  ]
}
```

---

### Info

#### GET /info/blockdag

Current state of the DAG.

**Response:**

```json
{
  "networkName": "qaspa-mainnet",
  "blockCount": "50000000",
  "headerCount": "50000000",
  "tipHashes": ["tip1...", "tip2..."],
  "difficulty": 1234567890.12,
  "pastMedianTime": "1703001234567",
  "virtualParentHashes": ["vp1...", "vp2..."],
  "pruningPointHash": "pp...",
  "virtualDaaScore": "50000000"
}
```

#### GET /info/coinsupply

Supply information.

**Response:**

```json
{
  "circulatingSupply": "28000000000000000",
  "maxSupply": "28700000000000000"
}
```

#### GET /info/coinsupply/circulating

Circulating supply only (plain text).

**Response:**

```
28000000000000000
```

#### GET /info/coinsupply/total

Maximum supply only (plain text).

**Response:**

```
28700000000000000
```

#### GET /info/network

Network statistics.

**Response:**

```json
{
  "networkName": "qaspa-mainnet",
  "tps": 2.5,
  "bps": 10.0,
  "mempoolSize": 42,
  "difficulty": 1234567890.12,
  "hashrate": "1.23 PH/s"
}
```

#### GET /info/halving

Halving information (if applicable).

**Response:**

```json
{
  "nextHalvingTimestamp": 1735689600000,
  "nextHalvingDate": "2025-01-01T00:00:00Z",
  "nextHalvingAmount": 150
}
```

---

### Health

#### GET /ping

Health check.

**Response:**

```
pong
```

#### GET /health

Detailed health check.

**Response:**

```json
{
  "status": "healthy",
  "database": "connected",
  "synced": true,
  "version": "1.0.0"
}
```

---

## Comparison with api.kaspa.org

| Endpoint | api.kaspa.org | Qaspa API | Changes |
|----------|---------------|-----------|-----------|
| GET /blocks/:hash | ✅ | ✅ | No changes |
| GET /transactions/:txid | ✅ | ✅ | + stealth_data in outputs |
| GET /addresses/:addr/balance | ✅ | ✅ | Error for stealth addresses |
| GET /addresses/:addr/utxos | ✅ | ✅ | No changes |
| GET /addresses/:addr/full-transactions | ✅ | ✅ | + stealth_data |
| GET /blocks/:hash/view-tags | ❌ | ✅ | **New** |
| GET /stealth/outputs | ❌ | ✅ | **New** |
| GET /stealth/scan | ❌ | ✅ | **New** |
| GET /mldsa/anchors | ❌ | ✅ | **New** |
| GET /info/* | ✅ | ✅ | No changes |

---

## OpenAPI Spec

The full OpenAPI 3.0 specification will be generated and placed in:
- `services/api/api/openapi.yaml`
- Available at `/docs` (Swagger UI)

---

## Socket.io (realtime) compatibility note

The frontend connects to socket.io with a custom path:
- URL: `VITE_SOCKET_URL` (example: `http://localhost:8081` or `wss://api.qaspa.org`)
- path: `/ws/socket.io`

`qaspa-socket-server` must keep this, otherwise realtime updates in the UI will not work without frontend changes.

---

## Stage completion checklist

- [ ] All endpoints documented
- [ ] Request and response examples checked
- [ ] Handling of null addresses for stealth described
- [ ] Backward compatibility with kaspa-explorer-ng checked
- [ ] OpenAPI spec generated
- [ ] Swagger UI works

