-- +goose Up
-- +goose NO TRANSACTION
-- Compact context-bound ML-DSA-44 commitment (script version 1), the B payment/change/reward class; the node reports
-- it as "pubkeymldsahash". ADD VALUE cannot be used in the same transaction, hence NO TRANSACTION.
ALTER TYPE script_type ADD VALUE IF NOT EXISTS 'pubkey_mldsa_hash';

-- Columns and tables the indexer writes that 001 did not define. Without them the indexer cannot store a
-- transaction in the migrated schema.
ALTER TABLE transactions ADD COLUMN IF NOT EXISTS accepting_block_time BIGINT;

-- indexer key/value state: acceptance cursor and declared history coverage
CREATE TABLE IF NOT EXISTS vars (
    key   VARCHAR PRIMARY KEY,
    value TEXT
);

CREATE TABLE IF NOT EXISTS tx_id_address_mapping (
    id             BIGSERIAL PRIMARY KEY,
    transaction_id VARCHAR NOT NULL,
    address        VARCHAR NOT NULL,
    block_time     BIGINT,
    is_accepted    BOOLEAN DEFAULT FALSE,
    CONSTRAINT tx_id_address_mapping_transaction_id_address_key UNIQUE (transaction_id, address)
);
CREATE INDEX IF NOT EXISTS idx_address_block_time ON tx_id_address_mapping(address, block_time);

-- +goose Down
-- the enum value is kept: PostgreSQL cannot drop an enum value
DROP TABLE IF EXISTS tx_id_address_mapping;
DROP TABLE IF EXISTS vars;
ALTER TABLE transactions DROP COLUMN IF EXISTS accepting_block_time;
