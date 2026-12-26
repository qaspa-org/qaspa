-- =============================================================================
-- STATS QUERIES
-- =============================================================================

-- Constant for excluding coinbase
-- coinbaseSubnetworkID = "0100000000000000000000000000000000000000"

-- name: GetTransactionCountInRange :one
-- Number of transactions in a period (excluding coinbase)
SELECT COUNT(*)::bigint AS count
FROM transactions
WHERE is_accepted = true
  AND block_time >= @from_time::bigint
  AND block_time <= @to_time::bigint
  AND subnetwork_id != @subnetwork_id;

-- name: GetVolumeInRange :one
-- Total transaction volume in a period
SELECT COALESCE(SUM(o.amount), 0)::bigint AS volume
FROM tx_outputs o
INNER JOIN transactions t ON t.transaction_id = o.transaction_id
WHERE t.is_accepted = true
  AND t.block_time >= @from_time::bigint
  AND t.block_time <= @to_time::bigint
  AND t.subnetwork_id != @subnetwork_id;

-- name: GetActiveAddressesInRange :one
-- Number of unique addresses in a period
SELECT COUNT(DISTINCT at.address)::int AS count
FROM address_tx at
INNER JOIN transactions t ON t.transaction_id = at.transaction_id
WHERE at.block_time >= @from_time::bigint
  AND at.block_time <= @to_time::bigint
  AND t.subnetwork_id != @subnetwork_id;

-- name: GetBlockCountInRange :one
-- Number of blocks in a period
SELECT COUNT(*)::bigint AS count
FROM blocks
WHERE timestamp >= @from_time::bigint
  AND timestamp <= @to_time::bigint;

-- name: GetTPSHistory :many
-- TPS history by day
SELECT
    DATE(TO_TIMESTAMP(block_time / 1000)) AS day,
    (COUNT(*)::float8 / 86400)::float8 AS tps
FROM transactions
WHERE is_accepted = true
  AND block_time >= @from_time::bigint
  AND block_time <= @to_time::bigint
  AND subnetwork_id != @subnetwork_id
GROUP BY DATE(TO_TIMESTAMP(block_time / 1000))
ORDER BY day;

-- name: GetVolumeHistory :many
-- Volume history by day
SELECT
    DATE(TO_TIMESTAMP(t.block_time / 1000)) AS day,
    COALESCE(SUM(o.amount), 0)::float8 AS volume
FROM tx_outputs o
INNER JOIN transactions t ON t.transaction_id = o.transaction_id
WHERE t.is_accepted = true
  AND t.block_time >= @from_time::bigint
  AND t.block_time <= @to_time::bigint
  AND t.subnetwork_id != @subnetwork_id
GROUP BY DATE(TO_TIMESTAMP(t.block_time / 1000))
ORDER BY day;

-- name: GetActiveAddressesHistory :many
-- Active address history by day
SELECT
    DATE(TO_TIMESTAMP(at.block_time / 1000)) AS day,
    COUNT(DISTINCT at.address)::float8 AS active_count
FROM address_tx at
INNER JOIN transactions t ON t.transaction_id = at.transaction_id
WHERE at.block_time >= @from_time::bigint
  AND at.block_time <= @to_time::bigint
  AND t.subnetwork_id != @subnetwork_id
GROUP BY DATE(TO_TIMESTAMP(at.block_time / 1000))
ORDER BY day;
