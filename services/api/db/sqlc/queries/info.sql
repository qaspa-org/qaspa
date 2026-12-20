-- =============================================================================
-- INFO QUERIES
-- =============================================================================

-- name: GetBlockCount :one
-- Общее количество блоков
SELECT COUNT(*)::bigint AS count FROM blocks;

-- name: GetLatestChainBlock :one
-- Последний блок в цепи (для BlockDAGInfo)
SELECT
    hash,
    daa_score,
    difficulty
FROM blocks
WHERE is_chain_block = TRUE
ORDER BY daa_score DESC, hash DESC
LIMIT 1;

-- name: GetLatestPruningPoint :one
-- Точка pruning из последнего блока
SELECT pruning_point
FROM blocks
WHERE pruning_point IS NOT NULL
ORDER BY daa_score DESC, hash DESC
LIMIT 1;

-- name: GetCirculatingSompi :one
-- Циркулирующий supply (сумма всех UTXO)
SELECT COALESCE(SUM(amount), 0)::bigint AS circulating_sompi
FROM utxos;

-- name: GetMaxDAAScore :one
-- Максимальный DAA score (для NetworkInfo)
SELECT COALESCE(MAX(daa_score), 0)::bigint AS max_daa_score FROM blocks;
