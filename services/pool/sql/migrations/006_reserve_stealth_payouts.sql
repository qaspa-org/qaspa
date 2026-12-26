-- Also support deployments that manage the pool schema through SQL scripts.
ALTER TABLE "stealth_payouts"
    ADD COLUMN IF NOT EXISTS "broadcast_anchor" VARCHAR(64),
    ADD COLUMN IF NOT EXISTS "reservation_released" BOOLEAN NOT NULL DEFAULT FALSE;
