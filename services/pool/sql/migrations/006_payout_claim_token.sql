BEGIN;

ALTER TABLE miners_balance ADD COLUMN IF NOT EXISTS payout_claim_token UUID;

INSERT INTO schema_migrations (version)
VALUES ('006_payout_claim_token')
ON CONFLICT (version) DO NOTHING;

COMMIT;
