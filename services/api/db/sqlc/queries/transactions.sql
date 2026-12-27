-- =============================================================================
-- TRANSACTIONS QUERIES
-- =============================================================================

-- name: GetTransactionByID :one
-- Get a transaction by ID
SELECT
    transaction_id,
    hash,
    subnetwork_id,
    COALESCE(mass, 0)::bigint AS mass,
    payload,
    is_accepted,
    accepting_block_hash,
    accepting_block_blue_score,
    block_time
FROM transactions
WHERE transaction_id = $1;

-- name: GetTransactionsByIDs :many
-- Batch get of transactions by ID
SELECT
    transaction_id,
    hash,
    subnetwork_id,
    COALESCE(mass, 0)::bigint AS mass,
    payload,
    is_accepted,
    accepting_block_hash,
    accepting_block_blue_score,
    block_time
FROM transactions
WHERE transaction_id = ANY(@tx_ids::text[]);

-- name: GetTransactionBlockHashes :many
-- Get the block hashes of a transaction
SELECT block_hash
FROM transaction_blocks
WHERE transaction_id = $1
ORDER BY block_hash;

-- name: GetTransactionsBlockHashes :many
-- Batch get of block hashes for several transactions
SELECT transaction_id, block_hash
FROM transaction_blocks
WHERE transaction_id = ANY(@tx_ids::text[])
ORDER BY transaction_id, block_hash;

-- name: GetTransactionInputs :many
-- Get the inputs of a transaction
SELECT
    input_index,
    previous_outpoint_hash,
    previous_outpoint_index,
    signature_script,
    sig_op_count
FROM tx_inputs
WHERE transaction_id = $1
ORDER BY input_index;

-- name: GetTransactionsInputs :many
-- Batch get of inputs for several transactions
SELECT
    transaction_id,
    input_index,
    previous_outpoint_hash,
    previous_outpoint_index,
    signature_script,
    sig_op_count
FROM tx_inputs
WHERE transaction_id = ANY(@tx_ids::text[])
ORDER BY transaction_id, input_index;

-- name: GetTransactionOutputs :many
-- Get the outputs of a transaction with stealth data
SELECT
    o.output_index,
    o.amount,
    o.script_public_key,
    o.script_version,
    o.script_type,
    o.script_public_key_address,
    o.is_spent,
    o.spending_tx_id,
    o.spending_input_index,
    s.view_tag,
    s.ephemeral_pubkey,
    s.destination_pubkey,
    s.anchor_hint
FROM tx_outputs o
LEFT JOIN stealth_outputs s ON o.transaction_id = s.transaction_id AND o.output_index = s.output_index
WHERE o.transaction_id = $1
ORDER BY o.output_index;

-- name: GetTransactionsOutputs :many
-- Batch get of outputs for several transactions with stealth data
SELECT
    o.transaction_id,
    o.output_index,
    o.amount,
    o.script_public_key,
    o.script_version,
    o.script_type,
    o.script_public_key_address,
    o.is_spent,
    o.spending_tx_id,
    o.spending_input_index,
    s.view_tag,
    s.ephemeral_pubkey,
    s.destination_pubkey,
    s.anchor_hint
FROM tx_outputs o
LEFT JOIN stealth_outputs s ON o.transaction_id = s.transaction_id AND o.output_index = s.output_index
WHERE o.transaction_id = ANY(@tx_ids::text[])
ORDER BY o.transaction_id, o.output_index;

-- name: ResolvePreviousOutpoint :one
-- Get the amount and address of a previous outpoint
SELECT amount, script_public_key_address, script_public_key, script_version, script_type
FROM tx_outputs
WHERE transaction_id = $1 AND output_index = $2;

-- name: GetAcceptedTransactionCount :one
-- Total number of accepted transactions
SELECT COUNT(*)::bigint FROM transactions WHERE is_accepted = true;

-- name: GetTransactionCounts :one
-- Number of regular and coinbase transactions
SELECT
    COUNT(*) FILTER (WHERE EXISTS (
        SELECT 1 FROM tx_inputs WHERE tx_inputs.transaction_id = transactions.transaction_id
    ))::bigint AS regular_count,
    COUNT(*) FILTER (WHERE NOT EXISTS (
        SELECT 1 FROM tx_inputs WHERE tx_inputs.transaction_id = transactions.transaction_id
    ))::bigint AS coinbase_count
FROM transactions
WHERE is_accepted = true;

-- name: GetTransactionCountsByDate :one
-- Number of transactions on a given UTC date; the range uses the block_time index
SELECT
    COUNT(*) FILTER (WHERE EXISTS (
        SELECT 1 FROM tx_inputs WHERE tx_inputs.transaction_id = transactions.transaction_id
    ))::bigint AS regular_count,
    COUNT(*) FILTER (WHERE NOT EXISTS (
        SELECT 1 FROM tx_inputs WHERE tx_inputs.transaction_id = transactions.transaction_id
    ))::bigint AS coinbase_count
FROM transactions
WHERE is_accepted = true
  AND block_time >= EXTRACT(EPOCH FROM @date::date)::bigint * 1000
  AND block_time < EXTRACT(EPOCH FROM @date::date + 1)::bigint * 1000;

-- name: GetTransactionCountsByDays :many
-- Number of transactions by day for the last N days
SELECT
    DATE(TO_TIMESTAMP(block_time / 1000)) AS date,
    COUNT(*) FILTER (WHERE EXISTS (
        SELECT 1 FROM tx_inputs WHERE tx_inputs.transaction_id = transactions.transaction_id
    ))::bigint AS regular_count,
    COUNT(*) FILTER (WHERE NOT EXISTS (
        SELECT 1 FROM tx_inputs WHERE tx_inputs.transaction_id = transactions.transaction_id
    ))::bigint AS coinbase_count
FROM transactions
WHERE is_accepted = true
  AND block_time >= EXTRACT(EPOCH FROM NOW() - INTERVAL '1 day' * @days::int) * 1000
GROUP BY DATE(TO_TIMESTAMP(block_time / 1000))
ORDER BY date ASC;
