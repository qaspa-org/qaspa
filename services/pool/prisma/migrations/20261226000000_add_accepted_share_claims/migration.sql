-- Permanent work identities prevent replay even if a template is issued again.
CREATE TABLE IF NOT EXISTS accepted_share_claims (
    pow_hash BYTEA PRIMARY KEY
);
