-- +goose Up
-- qaspa-migration: {"rebuilds":[],"changes":["indexed_supply"],"measured":null}
-- Keep the first sum and installation of the triggers atomic with writes of the UTXO set.
SET LOCAL lock_timeout = '5s';
LOCK TABLE utxos IN SHARE ROW EXCLUSIVE MODE;

-- No limits on the total: an impossible sum must fail the reader, not the write of the indexer.
CREATE TABLE indexed_supply (
    singleton BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (singleton),
    total_sompi NUMERIC NOT NULL
);

INSERT INTO indexed_supply (total_sompi) SELECT COALESCE(sum(amount), 0) FROM utxos;

-- +goose StatementBegin
CREATE FUNCTION maintain_indexed_supply() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'TRUNCATE' THEN
        UPDATE indexed_supply SET total_sompi = 0;
    ELSIF TG_OP = 'INSERT' THEN
        UPDATE indexed_supply SET total_sompi = total_sompi + (SELECT sum(amount) FROM new_utxos)
        WHERE EXISTS (SELECT 1 FROM new_utxos);
    ELSIF TG_OP = 'DELETE' THEN
        UPDATE indexed_supply SET total_sompi = total_sompi - (SELECT sum(amount) FROM old_utxos)
        WHERE EXISTS (SELECT 1 FROM old_utxos);
    ELSE
        UPDATE indexed_supply SET total_sompi = total_sompi
            + (SELECT sum(amount) FROM new_utxos) - (SELECT sum(amount) FROM old_utxos)
        WHERE EXISTS (SELECT 1 FROM new_utxos);
    END IF;
    RETURN NULL;
END;
$$;
-- +goose StatementEnd

CREATE TRIGGER sum_inserted_utxos AFTER INSERT ON utxos
    REFERENCING NEW TABLE AS new_utxos FOR EACH STATEMENT
    EXECUTE FUNCTION maintain_indexed_supply();
CREATE TRIGGER sum_updated_utxos AFTER UPDATE ON utxos
    REFERENCING OLD TABLE AS old_utxos NEW TABLE AS new_utxos FOR EACH STATEMENT
    EXECUTE FUNCTION maintain_indexed_supply();
CREATE TRIGGER sum_deleted_utxos AFTER DELETE ON utxos
    REFERENCING OLD TABLE AS old_utxos FOR EACH STATEMENT
    EXECUTE FUNCTION maintain_indexed_supply();
CREATE TRIGGER sum_truncated_utxos AFTER TRUNCATE ON utxos
    FOR EACH STATEMENT EXECUTE FUNCTION maintain_indexed_supply();

-- +goose Down
DROP TRIGGER sum_truncated_utxos ON utxos;
DROP TRIGGER sum_deleted_utxos ON utxos;
DROP TRIGGER sum_updated_utxos ON utxos;
DROP TRIGGER sum_inserted_utxos ON utxos;
DROP FUNCTION maintain_indexed_supply();
DROP TABLE indexed_supply;
