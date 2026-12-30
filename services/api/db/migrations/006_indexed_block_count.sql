-- +goose Up
-- qaspa-migration: {"rebuilds":[],"changes":["indexed_block_count"],"measured":null}
-- Keep the bootstrap count and installation of the triggers atomic with block writes.
SET LOCAL lock_timeout = '5s';
LOCK TABLE blocks IN SHARE ROW EXCLUSIVE MODE;

CREATE TABLE indexed_block_count (
    singleton BOOLEAN PRIMARY KEY DEFAULT TRUE CHECK (singleton),
    total BIGINT NOT NULL CHECK (total >= 0)
);

INSERT INTO indexed_block_count (total) SELECT count(*) FROM blocks;

-- +goose StatementBegin
CREATE FUNCTION maintain_indexed_block_count() RETURNS trigger
LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'TRUNCATE' THEN
        UPDATE indexed_block_count SET total = 0;
    ELSIF TG_OP = 'INSERT' THEN
        UPDATE indexed_block_count SET total = total + (SELECT count(*) FROM inserted_blocks)
        WHERE EXISTS (SELECT 1 FROM inserted_blocks);
    ELSE
        UPDATE indexed_block_count SET total = total - (SELECT count(*) FROM deleted_blocks)
        WHERE EXISTS (SELECT 1 FROM deleted_blocks);
    END IF;
    RETURN NULL;
END;
$$;
-- +goose StatementEnd

CREATE TRIGGER count_inserted_blocks AFTER INSERT ON blocks
    REFERENCING NEW TABLE AS inserted_blocks FOR EACH STATEMENT
    EXECUTE FUNCTION maintain_indexed_block_count();
CREATE TRIGGER count_deleted_blocks AFTER DELETE ON blocks
    REFERENCING OLD TABLE AS deleted_blocks FOR EACH STATEMENT
    EXECUTE FUNCTION maintain_indexed_block_count();
CREATE TRIGGER count_truncated_blocks AFTER TRUNCATE ON blocks
    FOR EACH STATEMENT EXECUTE FUNCTION maintain_indexed_block_count();

-- +goose Down
DROP TRIGGER count_truncated_blocks ON blocks;
DROP TRIGGER count_deleted_blocks ON blocks;
DROP TRIGGER count_inserted_blocks ON blocks;
DROP FUNCTION maintain_indexed_block_count();
DROP TABLE indexed_block_count;
