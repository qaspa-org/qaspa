-- =============================================================================
-- TRANSACTIONS QUERIES
-- =============================================================================

-- name: GetTransactionByID :one
-- Получение транзакции по ID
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
-- Batch получение транзакций по ID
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
-- Получение block hashes для транзакции
SELECT block_hash
FROM transaction_blocks
WHERE transaction_id = $1
ORDER BY block_hash;

-- name: GetTransactionsBlockHashes :many
-- Batch получение block hashes для нескольких транзакций
SELECT transaction_id, block_hash
FROM transaction_blocks
WHERE transaction_id = ANY(@tx_ids::text[])
ORDER BY transaction_id, block_hash;

-- name: GetTransactionInputs :many
-- Получение inputs для транзакции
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
-- Batch получение inputs для нескольких транзакций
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
-- Получение outputs для транзакции с stealth data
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
-- Batch получение outputs для нескольких транзакций с stealth data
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
-- Получение amount и address для previous outpoint
SELECT amount, script_public_key_address, script_public_key, script_version, script_type
FROM tx_outputs
WHERE transaction_id = $1 AND output_index = $2;

-- name: GetAcceptedTransactionCount :one
-- Общее количество принятых транзакций
SELECT COUNT(*)::bigint FROM transactions WHERE is_accepted = true;

-- name: GetTransactionCounts :one
-- Количество regular и coinbase транзакций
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
-- Количество транзакций за конкретную дату
SELECT
    COUNT(*) FILTER (WHERE EXISTS (
        SELECT 1 FROM tx_inputs WHERE tx_inputs.transaction_id = transactions.transaction_id
    ))::bigint AS regular_count,
    COUNT(*) FILTER (WHERE NOT EXISTS (
        SELECT 1 FROM tx_inputs WHERE tx_inputs.transaction_id = transactions.transaction_id
    ))::bigint AS coinbase_count
FROM transactions
WHERE is_accepted = true
  AND DATE(TO_TIMESTAMP(block_time / 1000)) = @date::date;

-- name: GetTransactionCountsByDays :many
-- Количество транзакций по дням за последние N дней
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
