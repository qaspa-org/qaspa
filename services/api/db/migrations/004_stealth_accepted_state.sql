-- +goose Up
-- Separate observed-DAG presence from selected-chain acceptance. Backfill from the indexer's
-- already-maintained transaction/output state before the API starts filtering these rows.
ALTER TABLE stealth_outputs
    ADD COLUMN is_accepted BOOLEAN NOT NULL DEFAULT FALSE;

UPDATE stealth_outputs AS so
SET is_accepted = t.is_accepted
FROM transactions AS t
WHERE t.transaction_id = so.transaction_id;

UPDATE stealth_outputs AS so
SET is_spent = o.is_spent
FROM tx_outputs AS o
WHERE o.transaction_id = so.transaction_id
  AND o.output_index = so.output_index;

CREATE INDEX idx_stealth_outputs_accepted_scan
    ON stealth_outputs(view_tag, block_daa_score)
    WHERE is_accepted = TRUE;

-- +goose Down
DROP INDEX IF EXISTS idx_stealth_outputs_accepted_scan;
ALTER TABLE stealth_outputs DROP COLUMN IF EXISTS is_accepted;
