# Pool payout integration draft

This draft combines the payout changes from PRs 204, 206, 207, 208 and 218 on top of the approved regular-only public history and database pagination work.

The active payout contract uses `reservePayoutBatch`, `settlePayoutBatch`, a persisted `confirmation_anchor` and explicit `CANCELLED` reconciliation. Miner row locks fence competing reservations. The earlier UUID claim-token and `broadcast_anchor`/`reservation_released` alternatives are superseded, so their migrations are not included. Their overlapping test coverage is ported to the active batch API. The transient claim-token test is superseded by concurrent durable reservation tests.

Submission attempts, including intermediate consolidation transactions, stop wallet rebuilding. Reservation writes happen before final submission. The payment worker's old automatic payout retry job remains disabled. Public payout history continues to expose regular payouts only, with database pagination. Global aggregate statistics include stealth payouts and cancellations.

## Remaining qualification

- The inherited 64-page acceptance scan restarts from the saved anchor on every poll. A payout accepted beyond that budget cannot settle automatically until continuation is implemented or operators reconcile it. The review finding on PR 218 remains open.
- Old unresolved payouts remain held until their exact chain outcome is reconciled. Follow the README procedure before starting upgraded payment workers.
- No dependencies were installed. Full TypeScript checking, Vitest, PostgreSQL migrations and real-node acceptance/reorg tests still need execution in a prepared test environment.
- These existing service changes do not approve a pool architecture, Stage A release, Mainnet participation policy or launch readiness.
