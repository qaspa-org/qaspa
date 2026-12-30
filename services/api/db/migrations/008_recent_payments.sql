-- +goose NO TRANSACTION
-- +goose Up
-- qaspa-migration: {"rebuilds":[],"changes":["idx_transactions_recent_payments"],"measured":null}
CREATE INDEX CONCURRENTLY idx_transactions_recent_payments
    ON transactions (block_time DESC, transaction_id DESC)
    WHERE is_accepted = TRUE AND subnetwork_id <> '0100000000000000000000000000000000000000';

-- +goose Down
DROP INDEX CONCURRENTLY IF EXISTS idx_transactions_recent_payments;
