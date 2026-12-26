# Stage 0: Scope and non-goals

## Purpose of this document

Fix the boundaries of the Qaspa Explorer project, so the team knows what we do and what we do not.

---

## Scope (what we do)

### Required (MVP)

1. **Block Explorer**
   - View a block by hash
   - List of the latest blocks
   - DAG visualisation (if upstream has it)
   - Information: daa_score, blue_score, timestamp, miner, transactions count

2. **Transaction Explorer**
   - View a transaction by txid
   - Inputs/outputs with previous outpoints resolved
   - Status: accepted/pending/rejected
   - Support for stealth outputs (view_tag, ephemeral_pubkey, destination_pubkey)

3. **Address Explorer (for non-stealth)**
   - Address balance
   - UTXO list
   - Transaction history (paginated)
   - Support for all address types: `PubKey`, `PubKeyECDSA`, `PubKeyMLDSA`, `ScriptHash`

4. **Stealth Support**
   - Show stealth outputs in a block or transaction
   - List view tags of a block
   - Scan endpoint for wallets (by view_tag + from_daa)
   - Correct handling of a `null` address for stealth outputs

5. **Network Info**
   - BlockDAG info (tip hashes, virtual info)
   - Coin supply
   - Network stats (hashrate estimate, difficulty)
   - Health/ping endpoint

6. **Realtime**
   - WebSocket/Socket.io for new blocks
   - Virtual chain changed events

### Desirable (post-MVP)

1. **MLDSA Anchors/Delegations**
   - Page listing registered anchors
   - Delegations by anchor
   - Requires either indexing or a proxy to RPC

2. **Mempool**
   - Current pending transactions
   - Mempool statistics

3. **Rich Analytics**
   - TPS charts
   - Distribution of transaction sizes
   - Stealth vs non-stealth ratio

4. **Search**
   - Search by txid, block hash, address
   - Fuzzy search (if the txid is incomplete)

---

## Non-goals (what we do NOT do)

1. **Wallet features**
   - No private keys
   - No signing
   - No "connect wallet"

2. **Stealth address tracking**
   - A public explorer CANNOT show the "history of a stealth address"
   - This is private information that needs the scan key
   - The UI must explain this to the user explicitly

3. **Token/NFT explorer (Kasplex and similar)**
   - Not in scope for now
   - Can be added later as a separate module

4. **Mining pool dashboard**
   - Not our task

5. **Mobile app**
   - Web only (responsive)

---

## Technical constraints

### Performance

| Metric | Target |
|---------|------|
| GET /transactions/:id | < 100ms p95 |
| GET /blocks/:hash | < 50ms p95 |
| GET /addresses/:addr/balance | < 50ms p95 |
| GET /addresses/:addr/full-transactions | < 200ms p95 |
| Concurrent requests | 1000 RPS sustained |

### Data

- Keep the **whole history** (not pruned)
- Index only **accepted** transactions (not orphaned)
- Index stealth outputs separately for fast scanning

### Compatibility

- REST API **mostly compatible** with `api.kaspa.org`
- The frontend works with minimal changes
- Extending the fields is allowed (adding nullable fields does not break clients)

---

## Decisions made

| Question | Decision | Reason |
|--------|---------|-------------|
| REST vs GraphQL | REST | Compatible with the existing frontend |
| Database | PostgreSQL | Proven on kaspa-explorer, scales well |
| API language | Go | Performance, simple deployment |
| Database schema | New | Stealth/mldsa support is needed, the old schema does not fit |
| Indexer | Fork of kaspa-db-filler | Adapt it instead of rewriting from scratch |

---

## Stakeholders

- **Backend**: Go REST API, indexer
- **Frontend**: React (kaspa-explorer-ng fork)
- **DevOps**: Docker Compose, possibly K8s later
- **QA**: Integration tests, contract tests

---

## Stage completion checklist

- [ ] The team agreed on this document
- [ ] Non-goals stated explicitly to stakeholders
- [ ] Performance metrics fixed
- [ ] Technical decisions documented

