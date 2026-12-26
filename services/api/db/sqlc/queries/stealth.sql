-- =============================================================================
-- STEALTH QUERIES
-- =============================================================================

-- name: GetBlockDAAScore :one
-- Get the DAA score of a block by hash
SELECT daa_score
FROM blocks
WHERE hash = $1;

-- name: GetBlockViewTags :many
-- Get the view tags of a block
SELECT
    transaction_id,
    output_index,
    view_tag,
    ephemeral_pubkey,
    destination_pubkey,
    amount,
    block_daa_score,
    is_coinbase,
    anchor_hint,
    is_spent
FROM stealth_outputs
WHERE is_accepted = TRUE AND block_hash = $1
ORDER BY transaction_id, output_index;

-- name: ScanByViewTag :many
-- Scan stealth outputs by view tag
SELECT
    transaction_id,
    output_index,
    view_tag,
    ephemeral_pubkey,
    destination_pubkey,
    amount,
    block_hash,
    block_daa_score,
    block_time,
    anchor_hint,
    is_coinbase,
    is_spent
FROM stealth_outputs
WHERE is_accepted = TRUE AND view_tag = $1 AND block_daa_score >= $2
ORDER BY block_daa_score ASC, transaction_id, output_index
LIMIT $3;

-- name: ScanByViewTagWithCursor :many
-- Continue a view-tag scan after an exact output, including other outputs in the same DAA score.
SELECT
    transaction_id,
    output_index,
    view_tag,
    ephemeral_pubkey,
    destination_pubkey,
    amount,
    block_hash,
    block_daa_score,
    block_time,
    anchor_hint,
    is_coinbase,
    is_spent
FROM stealth_outputs
WHERE is_accepted = TRUE AND view_tag = $1 AND block_daa_score >= $2
  AND (block_daa_score > $3 OR (block_daa_score = $3 AND (transaction_id > $4 OR (transaction_id = $4 AND output_index > $5))))
ORDER BY block_daa_score ASC, transaction_id, output_index
LIMIT $6;

-- name: GetStealthStats :one
-- Aggregated statistics of stealth outputs
SELECT
    COUNT(*)::bigint AS total_outputs,
    COUNT(*) FILTER (WHERE NOT is_spent)::bigint AS total_unspent,
    COALESCE(SUM(amount), 0)::bigint AS total_amount,
    COALESCE(SUM(amount) FILTER (WHERE NOT is_spent), 0)::bigint AS unspent_amount
FROM stealth_outputs WHERE is_accepted = TRUE;

-- =============================================================================
-- LIST OUTPUTS - Static queries for different filter combinations
-- =============================================================================

-- name: ListStealthOutputsAll :many
-- List of all stealth outputs (no filters)
SELECT
    transaction_id,
    output_index,
    view_tag,
    ephemeral_pubkey,
    destination_pubkey,
    amount,
    block_hash,
    block_daa_score,
    block_time,
    anchor_hint,
    is_coinbase,
    is_spent
FROM stealth_outputs
WHERE is_accepted = TRUE
ORDER BY block_daa_score DESC, transaction_id, output_index
LIMIT $1;

-- name: ListStealthOutputsAllWithCursor :many
-- List of all stealth outputs with a cursor
SELECT
    transaction_id,
    output_index,
    view_tag,
    ephemeral_pubkey,
    destination_pubkey,
    amount,
    block_hash,
    block_daa_score,
    block_time,
    anchor_hint,
    is_coinbase,
    is_spent
FROM stealth_outputs
WHERE is_accepted = TRUE
  AND (block_daa_score < $1 OR (block_daa_score = $1 AND (transaction_id > $2 OR (transaction_id = $2 AND output_index > $3))))
ORDER BY block_daa_score DESC, transaction_id, output_index
LIMIT $4;

-- name: ListStealthOutputsUnspent :many
-- List of unspent stealth outputs
SELECT
    transaction_id,
    output_index,
    view_tag,
    ephemeral_pubkey,
    destination_pubkey,
    amount,
    block_hash,
    block_daa_score,
    block_time,
    anchor_hint,
    is_coinbase,
    is_spent
FROM stealth_outputs
WHERE is_accepted = TRUE AND is_spent = FALSE
ORDER BY block_daa_score DESC, transaction_id, output_index
LIMIT $1;

-- name: ListStealthOutputsUnspentWithCursor :many
-- List of unspent stealth outputs with a cursor
SELECT
    transaction_id,
    output_index,
    view_tag,
    ephemeral_pubkey,
    destination_pubkey,
    amount,
    block_hash,
    block_daa_score,
    block_time,
    anchor_hint,
    is_coinbase,
    is_spent
FROM stealth_outputs
WHERE is_accepted = TRUE AND is_spent = FALSE
  AND (block_daa_score < $1 OR (block_daa_score = $1 AND (transaction_id > $2 OR (transaction_id = $2 AND output_index > $3))))
ORDER BY block_daa_score DESC, transaction_id, output_index
LIMIT $4;

-- name: ListStealthOutputsByAnchor :many
-- List of stealth outputs by anchor hint
SELECT
    transaction_id,
    output_index,
    view_tag,
    ephemeral_pubkey,
    destination_pubkey,
    amount,
    block_hash,
    block_daa_score,
    block_time,
    anchor_hint,
    is_coinbase,
    is_spent
FROM stealth_outputs
WHERE is_accepted = TRUE AND anchor_hint = $1
ORDER BY block_daa_score DESC, transaction_id, output_index
LIMIT $2;

-- name: ListStealthOutputsByAnchorWithCursor :many
-- List of stealth outputs by anchor hint with a cursor
SELECT
    transaction_id,
    output_index,
    view_tag,
    ephemeral_pubkey,
    destination_pubkey,
    amount,
    block_hash,
    block_daa_score,
    block_time,
    anchor_hint,
    is_coinbase,
    is_spent
FROM stealth_outputs
WHERE is_accepted = TRUE AND anchor_hint = $1
  AND (block_daa_score < $2 OR (block_daa_score = $2 AND (transaction_id > $3 OR (transaction_id = $3 AND output_index > $4))))
ORDER BY block_daa_score DESC, transaction_id, output_index
LIMIT $5;

-- name: ListStealthOutputsUnspentByAnchor :many
-- List of unspent stealth outputs by anchor hint
SELECT
    transaction_id,
    output_index,
    view_tag,
    ephemeral_pubkey,
    destination_pubkey,
    amount,
    block_hash,
    block_daa_score,
    block_time,
    anchor_hint,
    is_coinbase,
    is_spent
FROM stealth_outputs
WHERE is_accepted = TRUE AND is_spent = FALSE AND anchor_hint = $1
ORDER BY block_daa_score DESC, transaction_id, output_index
LIMIT $2;

-- name: ListStealthOutputsUnspentByAnchorWithCursor :many
-- List of unspent stealth outputs by anchor hint with a cursor
SELECT
    transaction_id,
    output_index,
    view_tag,
    ephemeral_pubkey,
    destination_pubkey,
    amount,
    block_hash,
    block_daa_score,
    block_time,
    anchor_hint,
    is_coinbase,
    is_spent
FROM stealth_outputs
WHERE is_accepted = TRUE AND is_spent = FALSE
  AND anchor_hint = $1
  AND (block_daa_score < $2 OR (block_daa_score = $2 AND (transaction_id > $3 OR (transaction_id = $3 AND output_index > $4))))
ORDER BY block_daa_score DESC, transaction_id, output_index
LIMIT $5;
