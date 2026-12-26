-- =============================================================================
-- INFO QUERIES
-- =============================================================================

-- name: GetBlockCount :one
-- Total number of blocks
SELECT COUNT(*)::bigint AS count FROM blocks;

-- name: GetLatestChainBlock :one
-- Latest block of the chain (for BlockDAGInfo)
SELECT
    hash,
    daa_score,
    difficulty
FROM blocks
WHERE is_chain_block = TRUE
ORDER BY daa_score DESC, hash DESC
LIMIT 1;

-- name: GetLatestPruningPoint :one
-- Pruning point from the latest block
SELECT pruning_point
FROM blocks
WHERE pruning_point IS NOT NULL
ORDER BY daa_score DESC, hash DESC
LIMIT 1;

-- name: GetCirculatingSompi :one
-- Circulating supply (sum of all UTXOs)
SELECT COALESCE(SUM(amount), 0)::bigint AS circulating_sompi
FROM utxos;

-- name: GetMaxDAAScore :one
-- Maximum DAA score (for NetworkInfo)
SELECT COALESCE(MAX(daa_score), 0)::bigint AS max_daa_score FROM blocks;
