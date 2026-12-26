-- =============================================================================
-- SEARCH QUERIES
-- =============================================================================

-- name: ExistsByBlockHash :one
-- Checks whether a block exists by hash (fast EXISTS query)
SELECT EXISTS(SELECT 1 FROM blocks WHERE hash = $1) AS exists;

-- name: ExistsByTransactionID :one
-- Checks whether a transaction exists by ID
SELECT EXISTS(SELECT 1 FROM transactions WHERE transaction_id = $1) AS exists;

-- name: HasAddressUTXO :one
-- Checks whether an address has UTXOs
SELECT EXISTS(SELECT 1 FROM utxos WHERE address = $1 LIMIT 1) AS exists;

-- name: HasAddressTransaction :one
-- Checks whether an address has transactions
SELECT EXISTS(SELECT 1 FROM address_tx WHERE address = $1 LIMIT 1) AS exists;
