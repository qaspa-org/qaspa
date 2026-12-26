-- Existing unresolved records stay reserved until their outcomes are verified.
ALTER TABLE "stealth_payouts"
    ADD COLUMN "broadcast_anchor" VARCHAR(64),
    ADD COLUMN "reservation_released" BOOLEAN NOT NULL DEFAULT FALSE;
