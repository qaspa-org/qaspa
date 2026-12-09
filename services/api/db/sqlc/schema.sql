-- ============================================================================
-- QASPA REST API - Database Schema for sqlc
-- Generated from migrations
-- ============================================================================

-- ============================================================================
-- BLOCKS
-- ============================================================================
CREATE TABLE blocks (
    hash              VARCHAR(64) PRIMARY KEY,
    version           SMALLINT NOT NULL,

    -- DAG info
    daa_score         BIGINT NOT NULL,
    blue_score        BIGINT NOT NULL,
    blue_work         VARCHAR(64) NOT NULL,
    pruning_point     VARCHAR(64),

    -- Timestamps
    timestamp         BIGINT NOT NULL,  -- Unix milliseconds

    -- Merkle roots
    hash_merkle_root       VARCHAR(64) NOT NULL,
    accepted_id_merkle_root VARCHAR(64) NOT NULL,
    utxo_commitment        VARCHAR(64) NOT NULL,

    -- Mining
    bits              BIGINT NOT NULL,
    nonce             NUMERIC(20, 0) NOT NULL,

    -- Verbose data
    difficulty        DOUBLE PRECISION,
    selected_parent_hash VARCHAR(64),
    is_chain_block    BOOLEAN NOT NULL DEFAULT FALSE,

    -- Extra (from kaspa-explorer)
    miner_address     VARCHAR(128),
    miner_info        TEXT,
    color             VARCHAR(16),

    -- Metadata
    created_at        TIMESTAMP WITH TIME ZONE DEFAULT NOW()
);

CREATE INDEX idx_blocks_daa_score ON blocks(daa_score DESC);
CREATE INDEX idx_blocks_blue_score ON blocks(blue_score DESC);
CREATE INDEX idx_blocks_timestamp ON blocks(timestamp DESC);
CREATE INDEX idx_blocks_is_chain_block ON blocks(is_chain_block) WHERE is_chain_block = TRUE;

-- Parent hashes (many-to-many)
CREATE TABLE block_parents (
    block_hash   VARCHAR(64) NOT NULL REFERENCES blocks(hash) ON DELETE CASCADE,
    parent_hash  VARCHAR(64) NOT NULL,
    parent_level SMALLINT NOT NULL DEFAULT 0,
    PRIMARY KEY (block_hash, parent_hash)
);

CREATE INDEX idx_block_parents_parent ON block_parents(parent_hash);

-- ============================================================================
-- TRANSACTIONS
-- ============================================================================
CREATE TABLE transactions (
    transaction_id    VARCHAR(64) PRIMARY KEY,
    hash              VARCHAR(64) NOT NULL,  -- witness hash

    -- Transaction data
    version           SMALLINT NOT NULL,
    lock_time         BIGINT NOT NULL,
    subnetwork_id     VARCHAR(40) NOT NULL,
    gas               BIGINT NOT NULL DEFAULT 0,
    payload           BYTEA,
    mass              BIGINT NOT NULL,

    -- Acceptance info
    is_accepted       BOOLEAN NOT NULL DEFAULT FALSE,
    accepting_block_hash VARCHAR(64),
    accepting_block_blue_score BIGINT,
    block_time        BIGINT,  -- from accepting block

    -- Metadata
    created_at        TIMESTAMP WITH TIME ZONE DEFAULT NOW()
);

CREATE INDEX idx_transactions_accepting_block ON transactions(accepting_block_hash);
CREATE INDEX idx_transactions_block_time ON transactions(block_time DESC) WHERE is_accepted = TRUE;
CREATE INDEX idx_transactions_hash ON transactions(hash);

-- Transaction <-> Block (many-to-many, tx can be in multiple blocks)
CREATE TABLE transaction_blocks (
    transaction_id VARCHAR(64) NOT NULL REFERENCES transactions(transaction_id) ON DELETE CASCADE,
    block_hash     VARCHAR(64) NOT NULL REFERENCES blocks(hash) ON DELETE CASCADE,
    PRIMARY KEY (transaction_id, block_hash)
);

CREATE INDEX idx_transaction_blocks_block ON transaction_blocks(block_hash);

-- ============================================================================
-- TRANSACTION INPUTS
-- ============================================================================
CREATE TABLE tx_inputs (
    id                       BIGSERIAL PRIMARY KEY,
    transaction_id           VARCHAR(64) NOT NULL REFERENCES transactions(transaction_id) ON DELETE CASCADE,
    input_index              INT NOT NULL,

    -- Previous outpoint
    previous_outpoint_hash   VARCHAR(64) NOT NULL,
    previous_outpoint_index  INT NOT NULL,

    -- Script
    signature_script         BYTEA NOT NULL,
    sig_op_count             INT NOT NULL DEFAULT 0,
    sequence                 BIGINT NOT NULL DEFAULT 0,

    UNIQUE (transaction_id, input_index)
);

CREATE INDEX idx_tx_inputs_tx ON tx_inputs(transaction_id);
CREATE INDEX idx_tx_inputs_prevout ON tx_inputs(previous_outpoint_hash, previous_outpoint_index);

-- ============================================================================
-- TRANSACTION OUTPUTS
-- ============================================================================

-- Script types enum
CREATE TYPE script_type AS ENUM (
    'pubkey',
    'pubkey_ecdsa',
    'pubkey_mldsa',
    'script_hash',
    'stealth',
    'non_standard',
    'pubkey_mldsa_hash'  -- added by migration 003
);

CREATE TABLE tx_outputs (
    id                       BIGSERIAL PRIMARY KEY,
    transaction_id           VARCHAR(64) NOT NULL REFERENCES transactions(transaction_id) ON DELETE CASCADE,
    output_index             INT NOT NULL,

    -- Value
    amount                   BIGINT NOT NULL,

    -- Script
    script_public_key        BYTEA NOT NULL,
    script_version           SMALLINT NOT NULL DEFAULT 0,
    script_type              script_type NOT NULL,

    -- Address (NULL for stealth and non_standard)
    script_public_key_address VARCHAR(128),

    -- Spending info
    is_spent                 BOOLEAN NOT NULL DEFAULT FALSE,
    spending_tx_id           VARCHAR(64),
    spending_input_index     INT,

    UNIQUE (transaction_id, output_index)
);

CREATE INDEX idx_tx_outputs_tx ON tx_outputs(transaction_id);
CREATE INDEX idx_tx_outputs_address ON tx_outputs(script_public_key_address)
    WHERE script_public_key_address IS NOT NULL;
CREATE INDEX idx_tx_outputs_unspent ON tx_outputs(script_public_key_address)
    WHERE is_spent = FALSE AND script_public_key_address IS NOT NULL;
CREATE INDEX idx_tx_outputs_script_version ON tx_outputs(script_version)
    WHERE script_version = 16;  -- stealth

-- ============================================================================
-- STEALTH OUTPUTS (separate table for fast scanning)
-- ============================================================================
CREATE TABLE stealth_outputs (
    id                   BIGSERIAL PRIMARY KEY,

    -- Reference to tx_outputs
    transaction_id       VARCHAR(64) NOT NULL,
    output_index         INT NOT NULL,

    -- Stealth-specific data
    view_tag             SMALLINT NOT NULL,  -- 0-255
    ephemeral_pubkey     VARCHAR(66) NOT NULL,  -- 33 bytes hex (compressed)
    destination_pubkey   VARCHAR(66) NOT NULL,  -- 33 bytes hex

    -- Value (denormalized for fast access)
    amount               BIGINT NOT NULL,

    -- Block info (denormalized for scanning)
    block_hash           VARCHAR(64) NOT NULL,
    block_daa_score      BIGINT NOT NULL,
    block_time           BIGINT NOT NULL,

    -- MLDSA anchor hint (optional)
    anchor_hint          VARCHAR(64),

    -- Is coinbase?
    is_coinbase          BOOLEAN NOT NULL DEFAULT FALSE,

    -- Selected-chain membership
    is_accepted          BOOLEAN NOT NULL DEFAULT FALSE,

    -- Spending info
    is_spent             BOOLEAN NOT NULL DEFAULT FALSE,

    UNIQUE (transaction_id, output_index),
    FOREIGN KEY (transaction_id, output_index)
        REFERENCES tx_outputs(transaction_id, output_index) ON DELETE CASCADE
);

-- Index for scanning by view_tag
CREATE INDEX idx_stealth_outputs_scan ON stealth_outputs(view_tag, block_daa_score);
CREATE INDEX idx_stealth_outputs_daa ON stealth_outputs(block_daa_score);
CREATE INDEX idx_stealth_outputs_unspent ON stealth_outputs(is_spent) WHERE is_spent = FALSE;
CREATE INDEX idx_stealth_outputs_anchor ON stealth_outputs(anchor_hint) WHERE anchor_hint IS NOT NULL;

-- ============================================================================
-- UTXOS (materialized table for fast balance/list queries)
-- Only for NON-STEALTH addresses
-- ============================================================================
CREATE TABLE utxos (
    id                       BIGSERIAL PRIMARY KEY,

    -- Outpoint
    transaction_id           VARCHAR(64) NOT NULL,
    output_index             INT NOT NULL,

    -- Address (NOT NULL - only for addressable outputs)
    address                  VARCHAR(128) NOT NULL,

    -- Value
    amount                   BIGINT NOT NULL,

    -- Script info
    script_public_key        BYTEA NOT NULL,
    script_type              script_type NOT NULL,

    -- Is coinbase (for maturity check)?
    is_coinbase              BOOLEAN NOT NULL DEFAULT FALSE,

    -- Block info
    block_daa_score          BIGINT NOT NULL,

    UNIQUE (transaction_id, output_index)
);

CREATE INDEX idx_utxos_address ON utxos(address);
CREATE INDEX idx_utxos_address_amount ON utxos(address, amount DESC);

-- ============================================================================
-- ADDRESS_TX (denormalized transaction feed by address)
-- ============================================================================
CREATE TABLE address_tx (
    id                       BIGSERIAL PRIMARY KEY,

    address                  VARCHAR(128) NOT NULL,
    transaction_id           VARCHAR(64) NOT NULL,

    -- Direction
    is_input                 BOOLEAN NOT NULL,  -- true = spent from, false = received to

    -- Value (sum for this address in this tx)
    amount                   BIGINT NOT NULL,

    -- Block info
    block_daa_score          BIGINT NOT NULL,
    block_time               BIGINT NOT NULL,

    UNIQUE (address, transaction_id, is_input)
);

CREATE INDEX idx_address_tx_lookup ON address_tx(address, block_daa_score DESC);
CREATE INDEX idx_address_tx_tx ON address_tx(transaction_id);
CREATE INDEX idx_address_tx_block_time ON address_tx(block_time);

-- ============================================================================
-- MLDSA ANCHORS (optional, for future)
-- ============================================================================
CREATE TABLE mldsa_anchors (
    anchor           VARCHAR(64) PRIMARY KEY,  -- BLAKE2b hash
    master_pubkey    BYTEA NOT NULL,           -- 1952 bytes for Level 3
    level            SMALLINT NOT NULL,        -- 2, 3, or 5
    registered_at    BIGINT NOT NULL,          -- block_daa_score
    metadata         JSONB,

    created_at       TIMESTAMP WITH TIME ZONE DEFAULT NOW()
);

CREATE TABLE mldsa_delegations (
    id               BIGSERIAL PRIMARY KEY,

    anchor           VARCHAR(64) NOT NULL REFERENCES mldsa_anchors(anchor),
    account_id       VARCHAR(64) NOT NULL,

    -- Delegated keys
    spend_pubkey     VARCHAR(66) NOT NULL,
    scan_pubkey      VARCHAR(66) NOT NULL,

    -- Validity
    valid_from_daa   BIGINT NOT NULL,
    valid_until_daa  BIGINT NOT NULL,
    nonce            BIGINT NOT NULL,

    -- Signature
    signature        BYTEA NOT NULL,

    -- Status
    status           VARCHAR(16) NOT NULL DEFAULT 'active',  -- active, revoked, expired

    created_at       TIMESTAMP WITH TIME ZONE DEFAULT NOW(),

    UNIQUE (anchor, account_id, nonce)
);

CREATE INDEX idx_mldsa_delegations_anchor ON mldsa_delegations(anchor);
CREATE INDEX idx_mldsa_delegations_status ON mldsa_delegations(status) WHERE status = 'active';

-- ============================================================================
-- NETWORK INFO (singleton table for caching)
-- ============================================================================
CREATE TABLE network_info (
    id                       INT PRIMARY KEY DEFAULT 1,

    -- Virtual info
    virtual_daa_score        BIGINT,
    virtual_parent_hashes    TEXT[],

    -- Supply
    circulating_supply       BIGINT,
    max_supply               BIGINT,

    -- Stats
    tip_count                INT,
    difficulty               DOUBLE PRECISION,
    past_median_time         BIGINT,

    -- Sync status
    is_synced                BOOLEAN DEFAULT FALSE,

    updated_at               TIMESTAMP WITH TIME ZONE DEFAULT NOW(),

    CONSTRAINT single_row CHECK (id = 1)
);
