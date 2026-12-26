-- The primary key makes one share claimable once across all pool instances.
CREATE TABLE IF NOT EXISTS accepted_share_claims (
    pow_hash BYTEA PRIMARY KEY
);
-- Lets the pool delete claims of jobs that can no longer be submitted.
ALTER TABLE accepted_share_claims
    ADD COLUMN IF NOT EXISTS claimed_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW();
CREATE INDEX IF NOT EXISTS idx_accepted_share_claims_claimed_at ON accepted_share_claims(claimed_at);
