# Pool payout integration draft

This draft combines the payout changes from PRs 204, 206, 207, 208 and 218 on top of the approved regular-only public history and database pagination work.

The active payout contract uses `reservePayoutBatch`, `settlePayoutBatch`, a persisted `confirmation_anchor` and explicit `CANCELLED` reconciliation. Miner row locks fence competing reservations. The earlier UUID claim-token and `broadcast_anchor`/`reservation_released` alternatives are superseded, so their migrations are not included. Their overlapping test coverage is ported to the active batch API. The transient claim-token test is superseded by concurrent durable reservation tests.

Submission attempts, including intermediate consolidation transactions, stop wallet rebuilding. Reservation writes happen before final submission. The payment worker's old automatic payout retry job remains disabled. Public payout history continues to expose regular payouts only, with database pagination. Global aggregate statistics include stealth payouts and cancellations.

## Remaining qualification

- Acceptance scans retain validated continuation across bounded 64-page polls. A removed continuation restarts from the durable anchor, and continuation retention is limited to 1,024 active scans with a one-hour idle expiry. Full capacity defers new scans without evicting active progress. Reaching the tip, confirmation, RPC failure or reorg releases a slot. Expiry or process restart safely rescans from the persisted anchor. Page-65 settlement, reorg restart and bounded admission have regression coverage. Real-node qualification remains outstanding.
- Old unresolved payouts remain held until their exact chain outcome is reconciled. Follow the README procedure before starting upgraded payment workers.
- Local verification passed for TypeScript checking, both service builds and all 91 unit tests, including concurrent reservation and settlement on a disposable PostgreSQL 17 database with all five migrations applied. Upgrades from populated installations and real-node acceptance and reorg tests remain outstanding.
- These existing service changes do not approve a pool architecture, Stage A release, Mainnet participation policy or launch readiness.
