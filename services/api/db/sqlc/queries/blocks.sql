-- =============================================================================
-- BLOCKS QUERIES
-- =============================================================================

-- name: GetBlockByHash :one
-- Get a full block by hash
SELECT
    hash,
    version,
    daa_score,
    blue_score,
    blue_work,
    pruning_point,
    timestamp,
    hash_merkle_root,
    accepted_id_merkle_root,
    utxo_commitment,
    bits,
    nonce,
    difficulty,
    selected_parent_hash,
    is_chain_block,
    miner_address,
    miner_info,
    color
FROM blocks
WHERE hash = $1;

-- name: GetDAAScoreByHash :one
-- Get the DAA score of a block by hash (for ListAfterHash)
SELECT daa_score
FROM blocks
WHERE hash = $1;

-- name: ListRecentBlocks :many
-- List of the latest blocks, paginated
SELECT
    hash,
    version,
    daa_score,
    blue_score,
    blue_work,
    timestamp,
    is_chain_block,
    difficulty,
    miner_address
FROM blocks
ORDER BY daa_score DESC, hash DESC
LIMIT $1 OFFSET $2;

-- name: ListBlocksAfterDAAScore :many
-- List of blocks after a given DAA score (for lowHash pagination)
SELECT
    hash,
    version,
    daa_score,
    blue_score,
    blue_work,
    timestamp,
    is_chain_block,
    difficulty,
    miner_address
FROM blocks
-- Keyset (daa_score, hash) > (low_daa_score, low_hash): blocks that share the lowHash block's
-- DAA score but sort after it are returned, not skipped. The daa_score >= bound keeps the index scan.
WHERE daa_score >= sqlc.arg(low_daa_score)
  AND (daa_score > sqlc.arg(low_daa_score) OR hash > sqlc.arg(low_hash))
ORDER BY daa_score ASC, hash ASC
LIMIT sqlc.arg(row_limit);

-- name: ListBlocksFromBlueScore :many
-- List of blocks starting from a given blue score
SELECT
    hash,
    version,
    daa_score,
    blue_score,
    blue_work,
    timestamp,
    is_chain_block,
    difficulty,
    miner_address
FROM blocks
WHERE blue_score >= $1
ORDER BY blue_score ASC, hash ASC
LIMIT $2;

-- name: GetBlockParentHashes :many
-- Get the direct parents of a block; an older index also holds higher levels
SELECT parent_hash
FROM block_parents
WHERE block_hash = $1 AND parent_level = 0
ORDER BY parent_hash;

-- name: GetBlockTransactionIDs :many
-- Get the transaction IDs of a block
SELECT transaction_id
FROM transaction_blocks
WHERE block_hash = $1
ORDER BY transaction_id;

-- name: GetBlocksTransactionIDs :many
-- Batch get of transaction IDs for several blocks (avoids N+1)
SELECT block_hash, transaction_id
FROM transaction_blocks
WHERE block_hash = ANY(@block_hashes::text[])
ORDER BY block_hash, transaction_id;
