-- =============================================================================
-- ADDRESSES QUERIES
-- =============================================================================

-- name: GetAddressBalance :one
-- Balance of one address
SELECT COALESCE(SUM(amount), 0)::bigint AS balance
FROM utxos
WHERE address = $1;

-- name: GetAddressBalances :many
-- Balances of several addresses (batch query)
SELECT address, COALESCE(SUM(amount), 0)::bigint AS balance
FROM utxos
WHERE address = ANY(@addresses::text[])
GROUP BY address;

-- name: CountAddressUTXOs :one
-- Number of UTXOs of an address
SELECT COUNT(*)::int AS count
FROM utxos
WHERE address = $1;

-- name: GetAddressUTXOs :many
-- UTXOs of an address, paginated
-- script bytes and version are the actual output script (tx_outputs keeps the version)
SELECT
    u.transaction_id,
    u.output_index,
    u.amount,
    u.script_type,
    u.script_public_key,
    o.script_version,
    u.is_coinbase,
    u.block_daa_score
FROM utxos u
JOIN tx_outputs o ON o.transaction_id = u.transaction_id AND o.output_index = u.output_index
WHERE u.address = $1
ORDER BY u.amount DESC, u.transaction_id, u.output_index
LIMIT $2 OFFSET $3;

-- name: CountAddressTransactions :one
-- Number of transactions for the address (one row per transaction in GetAddressTransactions)
SELECT COUNT(DISTINCT transaction_id)::int AS count
FROM address_tx
WHERE address = $1;

-- name: GetAddressTransactions :many
-- One row per transaction: what the address received and spent in it. address_tx holds up to two rows per
-- transaction (spent and received), so pages and totals count transactions, with a stable tiebreak.
SELECT
    transaction_id,
    MAX(block_daa_score)::bigint AS block_daa_score,
    MAX(block_time)::bigint AS block_time,
    COALESCE(SUM(amount) FILTER (WHERE NOT is_input), 0)::bigint AS received,
    COALESCE(SUM(amount) FILTER (WHERE is_input), 0)::bigint AS spent
FROM address_tx
WHERE address = $1
GROUP BY transaction_id
ORDER BY block_daa_score DESC, transaction_id
LIMIT $2 OFFSET $3;

-- name: GetAddressTransactionCount :one
-- Number of unique transactions of an address
SELECT COUNT(DISTINCT transaction_id)::int AS count
FROM address_tx
WHERE address = $1;

-- name: GetTopAddresses :many
-- Top addresses by balance
SELECT address, SUM(amount)::bigint AS total_amount
FROM utxos
GROUP BY address
ORDER BY total_amount DESC, address
LIMIT $1;

-- name: GetAddressDistribution :many
-- Distribution of addresses by balance tier
-- Tiers: 0 = < 1 KAS, 1 = 1-100 KAS, 2 = 100-10000 KAS, 3 = > 10000 KAS
WITH address_balances AS (
    SELECT address, SUM(amount) AS balance
    FROM utxos
    GROUP BY address
)
SELECT
    CASE
        WHEN balance < @tier1::bigint THEN 0
        WHEN balance < @tier2::bigint THEN 1
        WHEN balance < @tier3::bigint THEN 2
        ELSE 3
    END AS tier,
    COUNT(*)::int AS count,
    COALESCE(SUM(balance), 0)::bigint AS total_amount
FROM address_balances
GROUP BY tier
ORDER BY tier;
