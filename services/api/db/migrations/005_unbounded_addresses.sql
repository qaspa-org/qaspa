-- +goose Up
-- An address has no fixed width. A raw ML-DSA-44 key (1312 bytes) is a valid output address under every regular
-- prefix but qaspa-dev1, up to 2,119 characters ("kaspatest:" + 2,109), so VARCHAR(128) refused the first such output
-- and stopped the indexer on every restart. tx_id_address_mapping.address (003) is already unbounded.
-- Lifting a VARCHAR length limit changes the catalog only: no table is rewritten. PostgreSQL still rebuilds an index
-- whose predicate names the altered column: idx_tx_outputs_address and idx_tx_outputs_unspent (WHERE
-- script_public_key_address IS NOT NULL), a scan of tx_outputs under its exclusive lock while the services are
-- stopped for the upgrade. The longest address still fits a B-tree entry (at most 2,704 bytes), alone and with
-- (transaction_id, is_input) in address_tx.
ALTER TABLE blocks ALTER COLUMN miner_address TYPE VARCHAR;
ALTER TABLE tx_outputs ALTER COLUMN script_public_key_address TYPE VARCHAR;
ALTER TABLE utxos ALTER COLUMN address TYPE VARCHAR;
ALTER TABLE address_tx ALTER COLUMN address TYPE VARCHAR;

-- +goose Down
-- Refused (value too long) while a longer address is stored: narrowing must not truncate one.
ALTER TABLE address_tx ALTER COLUMN address TYPE VARCHAR(128);
ALTER TABLE utxos ALTER COLUMN address TYPE VARCHAR(128);
ALTER TABLE tx_outputs ALTER COLUMN script_public_key_address TYPE VARCHAR(128);
ALTER TABLE blocks ALTER COLUMN miner_address TYPE VARCHAR(128);
