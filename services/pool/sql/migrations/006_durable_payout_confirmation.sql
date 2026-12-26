ALTER TABLE stealth_payouts ADD COLUMN IF NOT EXISTS confirmation_anchor VARCHAR(64);
ALTER TABLE stealth_payouts DROP CONSTRAINT IF EXISTS chk_stealth_payout_status,
    ADD CONSTRAINT chk_stealth_payout_status
    CHECK (status IN ('PENDING', 'BROADCASTING', 'CONFIRMED', 'FAILED', 'CANCELLED'));
