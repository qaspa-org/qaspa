-- Qaspa Pool Database Schema
-- Initialize with: psql -f sql/init.sql
-- Or run migrations via npm run db:migrate

-- Extensions
CREATE EXTENSION IF NOT EXISTS "uuid-ossp";

-- =============================================================================
-- MINERS
-- =============================================================================

-- Miners balance and profile
CREATE TABLE IF NOT EXISTS miners_balance (
    id SERIAL PRIMARY KEY,
    miner_id VARCHAR(255) NOT NULL UNIQUE,
    worker_name VARCHAR(255),

    -- Balance tracking (in sompi)
    balance BIGINT NOT NULL DEFAULT 0,
    total_paid BIGINT NOT NULL DEFAULT 0,
    total_earned BIGINT NOT NULL DEFAULT 0,

    -- Stealth address support
    is_stealth BOOLEAN NOT NULL DEFAULT FALSE,
    stealth_scan_pubkey BYTEA,          -- 32 bytes
    stealth_spend_pubkey BYTEA,         -- 32 bytes

    -- Regular address (if not stealth)
    payout_address VARCHAR(255),

    -- Stats
    first_seen_at TIMESTAMP NOT NULL DEFAULT NOW(),
    last_share_at TIMESTAMP,

    -- Constraints
    CONSTRAINT chk_stealth_keys CHECK (
        (is_stealth = FALSE) OR
        (stealth_scan_pubkey IS NOT NULL AND stealth_spend_pubkey IS NOT NULL)
    ),
    CONSTRAINT chk_address CHECK (
        is_stealth = TRUE OR payout_address IS NOT NULL
    )
);

CREATE INDEX IF NOT EXISTS idx_miners_balance_stealth
    ON miners_balance(is_stealth) WHERE is_stealth = TRUE;
CREATE INDEX IF NOT EXISTS idx_miners_balance_last_share
    ON miners_balance(last_share_at);
CREATE INDEX IF NOT EXISTS idx_miners_balance_pending
    ON miners_balance(balance) WHERE balance > 0;

-- =============================================================================
-- SHARES
-- =============================================================================

-- Individual shares submitted by miners
CREATE TABLE IF NOT EXISTS shares (
    id BIGSERIAL PRIMARY KEY,
    miner_id VARCHAR(255) NOT NULL,
    worker_name VARCHAR(255),

    -- Job info
    job_id VARCHAR(64) NOT NULL,
    nonce VARCHAR(32) NOT NULL,

    -- Difficulty
    difficulty DOUBLE PRECISION NOT NULL,
    share_diff DOUBLE PRECISION NOT NULL,

    -- Status
    is_valid BOOLEAN NOT NULL DEFAULT TRUE,
    is_block BOOLEAN NOT NULL DEFAULT FALSE,

    -- Block info (if is_block = TRUE)
    block_hash VARCHAR(255),
    block_daa_score BIGINT,
    block_reward BIGINT,

    -- Timestamps
    created_at TIMESTAMP NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_shares_miner ON shares(miner_id);
CREATE INDEX IF NOT EXISTS idx_shares_created ON shares(created_at);
CREATE INDEX IF NOT EXISTS idx_shares_blocks ON shares(is_block) WHERE is_block = TRUE;

-- Partition shares by date for better performance (optional)
-- CREATE TABLE shares_2024_01 PARTITION OF shares FOR VALUES FROM ('2024-01-01') TO ('2024-02-01');

CREATE TABLE IF NOT EXISTS accepted_share_claims (
    pow_hash BYTEA PRIMARY KEY,
    claimed_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW()
);
CREATE INDEX IF NOT EXISTS idx_accepted_share_claims_claimed_at ON accepted_share_claims(claimed_at);

-- =============================================================================
-- BLOCKS
-- =============================================================================

-- Blocks found by the pool
CREATE TABLE IF NOT EXISTS blocks (
    id SERIAL PRIMARY KEY,

    -- Block info
    block_hash VARCHAR(255) NOT NULL UNIQUE,
    daa_score BIGINT NOT NULL,
    blue_score BIGINT,

    -- Finder info
    miner_id VARCHAR(255) NOT NULL,
    worker_name VARCHAR(255),

    -- Reward
    reward_amount BIGINT NOT NULL,
    fee_amount BIGINT NOT NULL DEFAULT 0,

    -- Status
    status VARCHAR(20) NOT NULL DEFAULT 'PENDING',
    confirmation_count INTEGER NOT NULL DEFAULT 0,
    maturity_daa_score BIGINT,

    -- Timestamps
    found_at TIMESTAMP NOT NULL DEFAULT NOW(),
    confirmed_at TIMESTAMP,

    CONSTRAINT chk_block_status CHECK (status IN ('PENDING', 'CONFIRMED', 'ORPHANED', 'REJECTED'))
);

CREATE INDEX IF NOT EXISTS idx_blocks_status ON blocks(status);
CREATE INDEX IF NOT EXISTS idx_blocks_miner ON blocks(miner_id);
CREATE INDEX IF NOT EXISTS idx_blocks_daa ON blocks(daa_score);

-- =============================================================================
-- PAYOUTS (Stealth)
-- =============================================================================

-- Stealth payouts tracking
CREATE TABLE IF NOT EXISTS stealth_payouts (
    id SERIAL PRIMARY KEY,

    -- Miner info
    miner_id VARCHAR(255) NOT NULL,
    worker_name VARCHAR(255),

    -- Amount
    amount BIGINT NOT NULL,

    -- Stealth output data
    ephemeral_pubkey BYTEA NOT NULL,       -- 33 bytes compressed
    view_tag SMALLINT NOT NULL,            -- 0-255
    destination_pubkey BYTEA NOT NULL,     -- 32 bytes

    -- Transaction info
    transaction_id VARCHAR(255),
    confirmation_anchor VARCHAR(64),
    output_index INTEGER,
    block_hash VARCHAR(255),
    block_daa_score BIGINT,

    -- Status
    status VARCHAR(20) NOT NULL DEFAULT 'PENDING',
    error_message TEXT,
    retry_count INTEGER NOT NULL DEFAULT 0,

    -- Timestamps
    created_at TIMESTAMP NOT NULL DEFAULT NOW(),
    confirmed_at TIMESTAMP,

    CONSTRAINT chk_stealth_payout_status CHECK (status IN ('PENDING', 'BROADCASTING', 'CONFIRMED', 'FAILED', 'CANCELLED')),
    CONSTRAINT chk_view_tag_range CHECK (view_tag >= 0 AND view_tag <= 255),
    CONSTRAINT chk_ephemeral_pubkey_len CHECK (LENGTH(ephemeral_pubkey) = 33),
    CONSTRAINT chk_destination_pubkey_len CHECK (LENGTH(destination_pubkey) = 32)
);

CREATE INDEX IF NOT EXISTS idx_stealth_payouts_miner ON stealth_payouts(miner_id);
CREATE INDEX IF NOT EXISTS idx_stealth_payouts_status ON stealth_payouts(status);
CREATE INDEX IF NOT EXISTS idx_stealth_payouts_created ON stealth_payouts(created_at);
CREATE INDEX IF NOT EXISTS idx_stealth_payouts_tx ON stealth_payouts(transaction_id) WHERE transaction_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_stealth_payouts_pending ON stealth_payouts(status) WHERE status = 'PENDING';

-- =============================================================================
-- PAYOUTS (Regular)
-- =============================================================================

-- Regular (non-stealth) payouts
CREATE TABLE IF NOT EXISTS regular_payouts (
    id SERIAL PRIMARY KEY,

    -- Miner info
    miner_id VARCHAR(255) NOT NULL,
    worker_name VARCHAR(255),
    address VARCHAR(255) NOT NULL,

    -- Amount
    amount BIGINT NOT NULL,

    -- Transaction info
    transaction_id VARCHAR(255),
    output_index INTEGER,
    block_hash VARCHAR(255),
    block_daa_score BIGINT,

    -- Status
    status VARCHAR(20) NOT NULL DEFAULT 'PENDING',
    error_message TEXT,
    retry_count INTEGER NOT NULL DEFAULT 0,

    -- Timestamps
    created_at TIMESTAMP NOT NULL DEFAULT NOW(),
    confirmed_at TIMESTAMP,

    CONSTRAINT chk_regular_payout_status CHECK (status IN ('PENDING', 'BROADCASTING', 'CONFIRMED', 'FAILED'))
);

CREATE INDEX IF NOT EXISTS idx_regular_payouts_miner ON regular_payouts(miner_id);
CREATE INDEX IF NOT EXISTS idx_regular_payouts_status ON regular_payouts(status);
CREATE INDEX IF NOT EXISTS idx_regular_payouts_address ON regular_payouts(address);
CREATE INDEX IF NOT EXISTS idx_regular_payouts_pending ON regular_payouts(status) WHERE status = 'PENDING';

-- =============================================================================
-- POOL STATS
-- =============================================================================

-- Pool statistics snapshots
CREATE TABLE IF NOT EXISTS pool_stats (
    id SERIAL PRIMARY KEY,

    -- Network info
    network_id VARCHAR(50) NOT NULL,
    network_hashrate DOUBLE PRECISION,
    network_difficulty DOUBLE PRECISION,

    -- Pool info
    pool_hashrate DOUBLE PRECISION NOT NULL,
    connected_miners INTEGER NOT NULL,
    active_workers INTEGER NOT NULL,

    -- Share stats (last period)
    shares_accepted INTEGER NOT NULL DEFAULT 0,
    shares_rejected INTEGER NOT NULL DEFAULT 0,

    -- Block stats (total)
    blocks_found INTEGER NOT NULL DEFAULT 0,
    blocks_confirmed INTEGER NOT NULL DEFAULT 0,

    -- Payout stats (total)
    total_paid BIGINT NOT NULL DEFAULT 0,

    -- Timestamp
    recorded_at TIMESTAMP NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_pool_stats_recorded ON pool_stats(recorded_at);

-- =============================================================================
-- WORKER STATS
-- =============================================================================

-- Per-worker statistics
CREATE TABLE IF NOT EXISTS worker_stats (
    id SERIAL PRIMARY KEY,

    miner_id VARCHAR(255) NOT NULL,
    worker_name VARCHAR(255) NOT NULL,

    -- Hashrate
    hashrate DOUBLE PRECISION NOT NULL,
    reported_hashrate DOUBLE PRECISION,

    -- Shares (last period)
    shares_accepted INTEGER NOT NULL DEFAULT 0,
    shares_rejected INTEGER NOT NULL DEFAULT 0,

    -- Difficulty
    current_difficulty DOUBLE PRECISION NOT NULL,

    -- Status
    is_online BOOLEAN NOT NULL DEFAULT TRUE,
    last_share_at TIMESTAMP,

    -- Timestamp
    recorded_at TIMESTAMP NOT NULL DEFAULT NOW(),

    UNIQUE(miner_id, worker_name, recorded_at)
);

CREATE INDEX IF NOT EXISTS idx_worker_stats_miner ON worker_stats(miner_id);
CREATE INDEX IF NOT EXISTS idx_worker_stats_recorded ON worker_stats(recorded_at);
CREATE INDEX IF NOT EXISTS idx_worker_stats_online ON worker_stats(is_online) WHERE is_online = TRUE;

-- =============================================================================
-- MIGRATIONS
-- =============================================================================

-- Track applied migrations
CREATE TABLE IF NOT EXISTS schema_migrations (
    id SERIAL PRIMARY KEY,
    version VARCHAR(50) NOT NULL UNIQUE,
    applied_at TIMESTAMP NOT NULL DEFAULT NOW()
);

-- Insert initial migration
INSERT INTO schema_migrations (version) VALUES ('001_initial')
ON CONFLICT (version) DO NOTHING;
