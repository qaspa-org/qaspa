use crate::{
    block::Block,
    header::{CompressedParents, Header},
    subnets::SUBNETWORK_ID_COINBASE,
    tx::Transaction,
};
use kaspa_hashes::{Hash, ZERO_HASH};
use kaspa_muhash::EMPTY_MUHASH;

/// Disposable qualification instance; selected before genesis construction.
pub const PQ_DEVNET_CHAIN_ID: [u8; 32] = [
    57, 98, 214, 91, 41, 2, 170, 135, 27, 11, 175, 238, 96, 165, 121, 178, 233, 188, 27, 44, 23, 54, 217, 62, 203, 70, 253, 114, 207,
    73, 79, 157,
];

// Canonical coinbase metadata: score/subsidy zero, version 1, 32-byte zero
// destination. Genesis has no outputs, so this does not preallocate funds.
const PQ_DEVNET_PAYLOAD: [u8; 100] = {
    let mut payload = [0; 100];
    payload[16] = 1;
    payload[18] = 32;
    let label = *b"Qaspa/PQDevnet/1\0";
    let mut i = 0;
    while i < 17 {
        payload[51 + i] = label[i];
        i += 1;
    }
    i = 0;
    while i < 32 {
        payload[68 + i] = PQ_DEVNET_CHAIN_ID[i];
        i += 1;
    }
    payload
};

/// Reproducible independent genesis, with no identity/hash circularity.
pub fn pq_devnet_genesis() -> GenesisBlock {
    let mut genesis = GenesisBlock {
        hash: ZERO_HASH,
        version: 0,
        hash_merkle_root: ZERO_HASH,
        utxo_commitment: EMPTY_MUHASH,
        timestamp: 1796515200000,
        bits: 0x207fffff,
        nonce: 0,
        daa_score: 0,
        coinbase_payload: &PQ_DEVNET_PAYLOAD,
    };
    genesis.hash_merkle_root = crate::merkle::calc_hash_merkle_root(genesis.build_genesis_transactions().iter());
    genesis.hash = Header::from(&genesis).hash;
    genesis
}

/// Owner-selected MuHash qualification instance under P0-03 section 6.
/// SHA-256("Qaspa/pq-testnet-2/2026-12-20"), fixed before genesis construction.
pub const PQ_TESTNET_CHAIN_ID: [u8; 32] = [
    214, 195, 2, 64, 124, 171, 121, 25, 185, 158, 70, 7, 229, 198, 36, 216, 3, 98, 129, 90, 231, 222, 191, 173, 178, 165, 205, 65, 18,
    105, 35, 215,
];

const PQ_TESTNET_PAYLOAD: [u8; 101] = {
    let mut payload = [0; 101];
    payload[16] = 1;
    payload[18] = 32;
    let label = *b"Qaspa/PQTestnet/2\0";
    let mut i = 0;
    while i < 18 {
        payload[51 + i] = label[i];
        i += 1;
    }
    i = 0;
    while i < 32 {
        payload[69 + i] = PQ_TESTNET_CHAIN_ID[i];
        i += 1;
    }
    payload
};

/// Unfunded Testnet qualification instance; no old pilot or classical history is imported.
pub fn pq_testnet_genesis() -> GenesisBlock {
    let mut genesis = GenesisBlock {
        hash: ZERO_HASH,
        version: 0,
        hash_merkle_root: ZERO_HASH,
        utxo_commitment: EMPTY_MUHASH,
        timestamp: 1797724800000,
        // 10 BPS at the conservative 6 MH/s whole-host estimate supplied by the
        // owner. This is a bootstrap estimate, not a measured full-PoW hashrate.
        bits: 0x1e1bf647,
        nonce: 0,
        daa_score: 0,
        coinbase_payload: &PQ_TESTNET_PAYLOAD,
    };
    genesis.hash_merkle_root = crate::merkle::calc_hash_merkle_root(genesis.build_genesis_transactions().iter());
    genesis.hash = Header::from(&genesis).hash;
    genesis
}

/// SHA-256 of ASCII Qaspa/pq-testnet-3/2026-12-26. Private instance only.
pub const PQ_TESTNET3_CHAIN_ID: [u8; 32] = [
    205, 45, 145, 167, 19, 250, 41, 147, 49, 98, 61, 163, 178, 194, 158, 172, 201, 67, 119, 150, 51, 158, 145, 48, 110, 163, 11, 24,
    157, 43, 235, 206,
];

/// Fresh zero-output anchor. The digest is the initial QuHash cursor, before any updates.
pub fn pq_testnet3_genesis() -> GenesisBlock {
    const PAYLOAD: [u8; 101] = {
        let mut bytes = [0; 101];
        bytes[16] = 1;
        bytes[18] = 32;
        let label = b"Qaspa/PQTestnet/3\0";
        let mut i = 0;
        while i < label.len() {
            bytes[51 + i] = label[i];
            i += 1;
        }
        i = 0;
        while i < PQ_TESTNET3_CHAIN_ID.len() {
            bytes[51 + label.len() + i] = PQ_TESTNET3_CHAIN_ID[i];
            i += 1;
        }
        bytes
    };
    let mut genesis = GenesisBlock {
        hash: ZERO_HASH,
        version: 0,
        hash_merkle_root: ZERO_HASH,
        utxo_commitment: Hash::from_bytes([
            0x05, 0x01, 0xb8, 0xc5, 0x15, 0x61, 0x1c, 0xd1, 0x23, 0xba, 0x16, 0xb2, 0x58, 0x72, 0x25, 0x0c, 0x2c, 0x5d, 0x72, 0x59,
            0xb6, 0x4f, 0x7f, 0xbd, 0x4c, 0x66, 0x9f, 0xff, 0xce, 0x5e, 0xd1, 0x33,
        ]),
        timestamp: 1_798_243_200_000,
        bits: 0x1e1bf647,
        nonce: 0,
        daa_score: 0,
        coinbase_payload: &PAYLOAD,
    };
    genesis.hash_merkle_root = crate::merkle::calc_hash_merkle_root(genesis.build_genesis_transactions().iter());
    genesis.hash = Header::from(&genesis).hash;
    genesis
}

/// The constants uniquely representing the genesis block
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GenesisBlock {
    pub hash: Hash,
    pub version: u16,
    pub hash_merkle_root: Hash,
    pub utxo_commitment: Hash,
    pub timestamp: u64,
    pub bits: u32,
    pub nonce: u64,
    pub daa_score: u64,
    pub coinbase_payload: &'static [u8],
}

impl GenesisBlock {
    pub fn build_genesis_transactions(&self) -> Vec<Transaction> {
        vec![Transaction::new(0, Vec::new(), Vec::new(), 0, SUBNETWORK_ID_COINBASE, 0, self.coinbase_payload.to_vec())]
    }
}

impl From<&GenesisBlock> for Header {
    fn from(genesis: &GenesisBlock) -> Self {
        Header::new_finalized(
            genesis.version,
            CompressedParents::default(),
            genesis.hash_merkle_root,
            ZERO_HASH,
            genesis.utxo_commitment,
            genesis.timestamp,
            genesis.bits,
            genesis.nonce,
            genesis.daa_score,
            0.into(),
            0,
            ZERO_HASH,
        )
    }
}

impl From<&GenesisBlock> for Block {
    fn from(genesis: &GenesisBlock) -> Self {
        Block::new(genesis.into(), genesis.build_genesis_transactions())
    }
}

impl From<(&Header, &'static [u8])> for GenesisBlock {
    fn from((header, payload): (&Header, &'static [u8])) -> Self {
        Self {
            hash: header.hash,
            version: header.version,
            hash_merkle_root: header.hash_merkle_root,
            utxo_commitment: header.utxo_commitment,
            timestamp: header.timestamp,
            bits: header.bits,
            nonce: header.nonce,
            daa_score: header.daa_score,
            coinbase_payload: payload,
        }
    }
}

/// The genesis block of the block-DAG which serves as the public transaction ledger for the main network.
pub const GENESIS: GenesisBlock = GenesisBlock {
    hash: Hash::from_bytes([
        0x58, 0xc2, 0xd4, 0x19, 0x9e, 0x21, 0xf9, 0x10, 0xd1, 0x57, 0x1d, 0x11, 0x49, 0x69, 0xce, 0xce, 0xf4, 0x8f, 0x9, 0xf9, 0x34,
        0xd4, 0x2c, 0xcb, 0x6a, 0x28, 0x1a, 0x15, 0x86, 0x8f, 0x29, 0x99,
    ]),
    version: 0,
    hash_merkle_root: Hash::from_bytes([
        0x8e, 0xc8, 0x98, 0x56, 0x8c, 0x68, 0x1, 0xd1, 0x3d, 0xf4, 0xee, 0x6e, 0x2a, 0x1b, 0x54, 0xb7, 0xe6, 0x23, 0x6f, 0x67, 0x1f,
        0x20, 0x95, 0x4f, 0x5, 0x30, 0x64, 0x10, 0x51, 0x8e, 0xeb, 0x32,
    ]),
    utxo_commitment: Hash::from_bytes([
        0x71, 0x0f, 0x27, 0xdf, 0x42, 0x3e, 0x63, 0xaa, 0x6c, 0xdb, 0x72, 0xb8, 0x9e, 0xa5, 0xa0, 0x6c, 0xff, 0xa3, 0x99, 0xd6, 0x6f,
        0x16, 0x77, 0x04, 0x45, 0x5b, 0x5a, 0xf5, 0x9d, 0xef, 0x8e, 0x20,
    ]),
    timestamp: 1637609671037,
    bits: 486722099,
    nonce: 0x3392c,
    daa_score: 1312860, // Checkpoint DAA score
    #[rustfmt::skip]
    coinbase_payload: &[
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // Blue score
        0x00, 0xE1, 0xF5, 0x05, 0x00, 0x00, 0x00, 0x00, // Subsidy
        0x00, 0x00, //script version
        0x01,                                           // Varint
        0x00,                                           // OP-FALSE
        0xd7, 0x95, 0xd7, 0x9e, 0xd7, 0x94, 0x20, 0xd7, // ומה די עליך ועל אחיך ייטב בשאר כספא ודהבה למעבד כרעות אלהכם תעבדון
        0x93, 0xd7, 0x99, 0x20, 0xd7, 0xa2, 0xd7, 0x9c,
        0xd7, 0x99, 0xd7, 0x9a, 0x20, 0xd7, 0x95, 0xd7,
        0xa2, 0xd7, 0x9c, 0x20, 0xd7, 0x90, 0xd7, 0x97,
        0xd7, 0x99, 0xd7, 0x9a, 0x20, 0xd7, 0x99, 0xd7,
        0x99, 0xd7, 0x98, 0xd7, 0x91, 0x20, 0xd7, 0x91,
        0xd7, 0xa9, 0xd7, 0x90, 0xd7, 0xa8, 0x20, 0xd7,
        0x9b, 0xd7, 0xa1, 0xd7, 0xa4, 0xd7, 0x90, 0x20,
        0xd7, 0x95, 0xd7, 0x93, 0xd7, 0x94, 0xd7, 0x91,
        0xd7, 0x94, 0x20, 0xd7, 0x9c, 0xd7, 0x9e, 0xd7,
        0xa2, 0xd7, 0x91, 0xd7, 0x93, 0x20, 0xd7, 0x9b,
        0xd7, 0xa8, 0xd7, 0xa2, 0xd7, 0x95, 0xd7, 0xaa,
        0x20, 0xd7, 0x90, 0xd7, 0x9c, 0xd7, 0x94, 0xd7,
        0x9b, 0xd7, 0x9d, 0x20, 0xd7, 0xaa, 0xd7, 0xa2,
        0xd7, 0x91, 0xd7, 0x93, 0xd7, 0x95, 0xd7, 0x9f,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // Bitcoin block hash 0000000000000000000b1f8e1c17b0133d439174e52efbb0c41c3583a8aa66b0
        0x00, 0x0b, 0x1f, 0x8e, 0x1c, 0x17, 0xb0, 0x13,
        0x3d, 0x43, 0x91, 0x74, 0xe5, 0x2e, 0xfb, 0xb0,
        0xc4, 0x1c, 0x35, 0x83, 0xa8, 0xaa, 0x66, 0xb0,
        0x0f, 0xca, 0x37, 0xca, 0x66, 0x7c, 0x2d, 0x55, // Checkpoint block hash 0fca37ca667c2d550a6c4416dad9717e50927128c424fa4edbebc436ab13aeef
        0x0a, 0x6c, 0x44, 0x16, 0xda, 0xd9, 0x71, 0x7e,
        0x50, 0x92, 0x71, 0x28, 0xc4, 0x24, 0xfa, 0x4e,
        0xdb, 0xeb, 0xc4, 0x36, 0xab, 0x13, 0xae, 0xef,
    ],
};

pub const TESTNET_GENESIS: GenesisBlock = GenesisBlock {
    hash: Hash::from_bytes([
        0xf8, 0x96, 0xa3, 0x03, 0x48, 0x73, 0xbe, 0x17, 0x39, 0xfc, 0x43, 0x59, 0x23, 0x68, 0x99, 0xfd, 0x3d, 0x65, 0xd2, 0xbc, 0x94,
        0xf9, 0x78, 0x0d, 0xf0, 0xd0, 0xda, 0x3e, 0xb1, 0xcc, 0x43, 0x70,
    ]),
    version: 0,
    hash_merkle_root: Hash::from_bytes([
        0x17, 0x34, 0x14, 0x08, 0xa5, 0x72, 0x45, 0x56, 0x50, 0x4d, 0xf4, 0xd6, 0xcf, 0x51, 0x5c, 0xbf, 0xbb, 0x22, 0x04, 0x30, 0xdc,
        0x45, 0x1c, 0x74, 0x3c, 0x22, 0xd5, 0xe9, 0x11, 0x72, 0x0c, 0x2a,
    ]),
    utxo_commitment: EMPTY_MUHASH,
    timestamp: 0x17c5f62fbb6,
    bits: 0x1e7fffff,
    nonce: 0x14582,
    daa_score: 0,
    #[rustfmt::skip]
    coinbase_payload: &[
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // Blue score
        0x00, 0xE1, 0xF5, 0x05, 0x00, 0x00, 0x00, 0x00, // Subsidy
        0x00, 0x00, // Script version
        0x01,                                                                         // Varint
        0x00,                                                                         // OP-FALSE
        0x6b, 0x61, 0x73, 0x70, 0x61, 0x2d, 0x74, 0x65, 0x73, 0x74, 0x6e, 0x65, 0x74, // kaspa-testnet
    ],
};

pub const TESTNET11_GENESIS: GenesisBlock = GenesisBlock {
    hash: Hash::from_bytes([
        0xcf, 0xa2, 0xa7, 0xeb, 0xfb, 0x8b, 0x4e, 0xa3, 0x45, 0x30, 0x7b, 0xc2, 0x5e, 0xf9, 0x42, 0x1b, 0x23, 0x91, 0xf0, 0x9c, 0x8b,
        0x2c, 0xf2, 0x15, 0xf0, 0x75, 0x60, 0xaf, 0x0d, 0x4d, 0x71, 0x64,
    ]),
    hash_merkle_root: Hash::from_bytes([
        0x3c, 0x35, 0xdb, 0x98, 0x02, 0x7e, 0x84, 0x6e, 0x02, 0xcc, 0x60, 0xb7, 0xa7, 0xfa, 0xb1, 0x6d, 0x6c, 0xf2, 0xa5, 0x42, 0xd8,
        0xe1, 0x60, 0xad, 0x9c, 0xd9, 0x08, 0x5f, 0x51, 0x0c, 0x47, 0xbb,
    ]),
    bits: 504155340, // see `gen_testnet11_genesis`
    #[rustfmt::skip]
    coinbase_payload: &[
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // Blue score
        0x00, 0xE1, 0xF5, 0x05, 0x00, 0x00, 0x00, 0x00, // Subsidy
        0x00, 0x00, // Script version
        0x01,                                                                         // Varint
        0x00,                                                                         // OP-FALSE
        0x6b, 0x61, 0x73, 0x70, 0x61, 0x2d, 0x74, 0x65, 0x73, 0x74, 0x6e, 0x65, 0x74, // kaspa-testnet
        11, 4                                                                         // TN11, Relaunch 4
    ],
    ..TESTNET_GENESIS
};

pub const SIMNET_GENESIS: GenesisBlock = GenesisBlock {
    hash: Hash::from_bytes([
        0x41, 0x1f, 0x8c, 0xd2, 0x6f, 0x3d, 0x41, 0xae, 0xa3, 0x9e, 0x78, 0x57, 0x39, 0x27, 0xda, 0x24, 0xd2, 0x39, 0x95, 0x70, 0x5b,
        0x57, 0x9f, 0x30, 0x95, 0x9b, 0x91, 0x27, 0xe9, 0x6b, 0x79, 0xe3,
    ]),
    version: 0,
    hash_merkle_root: Hash::from_bytes([
        0x19, 0x46, 0xd6, 0x29, 0xf7, 0xe9, 0x22, 0xa7, 0xbc, 0xed, 0x59, 0x19, 0x05, 0x21, 0xc3, 0x77, 0x1f, 0x73, 0xd3, 0x52, 0xdd,
        0xbb, 0xb6, 0x86, 0x56, 0x4a, 0xd7, 0xfd, 0x56, 0x85, 0x7c, 0x1b,
    ]),
    utxo_commitment: EMPTY_MUHASH,
    timestamp: 0x17c5f62fbb6,
    bits: 0x207fffff,
    nonce: 0x2,
    daa_score: 0,
    #[rustfmt::skip]
    coinbase_payload: &[
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // Blue score
        0x00, 0xE1, 0xF5, 0x05, 0x00, 0x00, 0x00, 0x00, // Subsidy
        0x00, 0x00, // Script version
        0x01,                                                                   // Varint
        0x00,                                                                   // OP-FALSE
        0x6b, 0x61, 0x73, 0x70, 0x61, 0x2d, 0x73, 0x69, 0x6d, 0x6e, 0x65, 0x74, // kaspa-simnet
    ],
};

pub const DEVNET_GENESIS: GenesisBlock = GenesisBlock {
    hash: Hash::from_bytes([
        // Golang devnet genesis hash
        // 0xb3, 0x13, 0x87, 0x0a, 0x32, 0xc7, 0x04, 0xbd, 0xf1, 0x21, 0x4a, 0x3b, 0x27, 0x0c, 0xc4, 0x75, 0xd9, 0x42, 0xc2, 0x09, 0x2d,
        // 0x37, 0x9b, 0xc8, 0x70, 0x0a, 0xb0, 0x43, 0x31, 0x9e, 0xf8,
        // 0x46,
        // New rust devnet genesis hash updated according to the modified bits field (see below)
        0x4c, 0xb4, 0x8d, 0x0b, 0x20, 0x73, 0xb8, 0x02, 0x36, 0x01, 0x45, 0xa1, 0x5a, 0xd1, 0xab, 0xdc, 0x01, 0xd8, 0x9b, 0x5c, 0x2f,
        0xe4, 0x72, 0x26, 0x30, 0xab, 0x9b, 0x5f, 0xe9, 0xdf, 0xc4, 0xf2,
    ]),
    version: 0,
    hash_merkle_root: Hash::from_bytes([
        0x58, 0xab, 0xf2, 0x03, 0x21, 0xd7, 0x07, 0x16, 0x16, 0x2b, 0x6b, 0xf8, 0xd9, 0xf5, 0x89, 0xca, 0x33, 0xae, 0x6e, 0x32, 0xb3,
        0xb1, 0x9a, 0xbb, 0x7f, 0xa6, 0x5d, 0x11, 0x41, 0xa3, 0xf9, 0x4d,
    ]),
    utxo_commitment: EMPTY_MUHASH,
    timestamp: 0x11e9db49828,
    // bits: 525264379, // Golang devnet genesis bits
    bits: 0x1e21bc1c, // Bits with ~testnet-like difficulty for slow devnet start
    nonce: 0x48e5e,
    daa_score: 0,
    #[rustfmt::skip]
    coinbase_payload: &[
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // Blue score
        0x00, 0xE1, 0xF5, 0x05, 0x00, 0x00, 0x00, 0x00, // Subsidy
        0x00, 0x00, // Script version
        0x01,                                                                   // Varint
        0x00,                                                                   // OP-FALSE
        0x6b, 0x61, 0x73, 0x70, 0x61, 0x2d, 0x64, 0x65, 0x76, 0x6e, 0x65, 0x74, // kaspa-devnet
    ],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::bps::TenBps, merkle::calc_hash_merkle_root};

    #[test]
    fn test_genesis_hashes() {
        [GENESIS, TESTNET_GENESIS, TESTNET11_GENESIS, SIMNET_GENESIS, DEVNET_GENESIS].into_iter().for_each(|genesis| {
            let block: Block = (&genesis).into();
            assert_hashes_eq(calc_hash_merkle_root(block.transactions.iter()), block.header.hash_merkle_root);
            assert_hashes_eq(block.hash(), genesis.hash);
        });
    }

    #[test]
    fn gen_testnet11_genesis() {
        let bps = TenBps::bps();
        let mut genesis = TESTNET_GENESIS;
        let target = kaspa_math::Uint256::from_compact_target_bits(genesis.bits);
        let scaled_target = target * bps / 100;
        let scaled_bits = scaled_target.compact_target_bits();
        genesis.bits = scaled_bits;
        if genesis.bits != TESTNET11_GENESIS.bits {
            panic!("Testnet 11: new bits: {}\nnew hash: {:#04x?}", scaled_bits, Block::from(&genesis).hash().as_bytes());
        }
    }

    fn assert_hashes_eq(got: Hash, expected: Hash) {
        if got != expected {
            // Special hex print to ease changing the genesis hash according to the print if needed
            panic!("Got hash {:#04x?} while expecting {:#04x?}", got.as_bytes(), expected.as_bytes());
        }
    }
}

#[cfg(test)]
mod pq_profile_tests {
    use super::*;
    use crate::config::params::{DEVNET_PARAMS, PqProfile, pq_devnet_params, pq_testnet_params};
    use kaspa_addresses::{Address, Prefix, Version};

    #[test]
    fn pq_genesis_is_reproducible_independent_and_unfunded() {
        let genesis = pq_devnet_genesis();
        // Independently encoded coinbase/header goldens: testing/fixtures/pq_genesis_reference.py.
        assert_eq!(genesis.hash.to_string(), "1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8");
        assert_eq!(genesis.hash_merkle_root.to_string(), "c2d6bda9f3051c4cfa51f0b83f59aa1782e6f7413a0b010ccbd399fbbf7cfa7e");
        assert_eq!(genesis.hash, pq_devnet_genesis().hash);
        assert_ne!(genesis.hash, DEVNET_GENESIS.hash);
        assert_eq!(&genesis.coinbase_payload[68..], &PQ_DEVNET_CHAIN_ID);
        let txs = genesis.build_genesis_transactions();
        assert_eq!(txs.len(), 1);
        assert!(txs[0].outputs.is_empty());
        assert!(txs[0].inputs.is_empty());
        assert_eq!(genesis.hash_merkle_root, crate::merkle::calc_hash_merkle_root(txs.iter()));
        assert_eq!(genesis.hash, Header::from(&genesis).hash);
    }

    #[test]
    fn pq_profile_identity_and_rules_are_distinct_and_explicit() {
        let params = pq_devnet_params();
        assert!(!params.skip_proof_of_work);
        assert_eq!(params.coinbase_maturity(), 10);
        assert_eq!(params.prefix(), Prefix::PqDevnet);
        assert!(!params.mldsa_master_enabled(0));
        assert!(params.dns_seeders.is_empty());
        assert_ne!(params.network_name(), DEVNET_PARAMS.network_name());
        let mut other = params.clone();
        other.pq_chain_id = Some([1; 32]);
        assert_ne!(params.network_name(), other.network_name());
        other = params.clone();
        other.genesis.hash = Hash::from_bytes([1; 32]);
        assert_ne!(params.network_name(), other.network_name());
    }

    #[test]
    fn public_testnet_genesis_is_distinct_and_unfunded() {
        let genesis = pq_testnet_genesis();
        assert_eq!(genesis.hash.to_string(), "b6ef956032fadb5190a0a02d2f22efaf5e6310f9743313656a1b940d409b4db4");
        assert_eq!(genesis.hash_merkle_root.to_string(), "cda6393b39be9bf4ed09a1d2d5aa5c2eadb3bb919d4f4ecea7518a4522dd4873");
        assert_eq!(genesis.utxo_commitment.to_string(), "544eb3142c000f0ad2c76ac41f4222abbababed830eeafee4b6dc56b52d5cac0");
        assert_eq!(genesis.timestamp, 1_797_724_800_000);
        assert_eq!(genesis.bits, 0x1e1bf647);
        assert_eq!(&genesis.coinbase_payload[69..], &PQ_TESTNET_CHAIN_ID);
        assert_ne!(genesis.hash, pq_devnet_genesis().hash);
        assert_eq!(genesis.hash, pq_testnet_params().genesis.hash);
        let transactions = genesis.build_genesis_transactions();
        assert_eq!(transactions.len(), 1);
        assert!(transactions[0].inputs.is_empty() && transactions[0].outputs.is_empty());
        assert_eq!(genesis.hash, Header::from(&genesis).hash);
    }

    #[test]
    fn pq_testnet3_matches_independent_anchor_and_address_vectors() {
        let vector: serde_json::Value = serde_json::from_str(include_str!("../../../../testing/fixtures/pq_testnet3.json")).unwrap();
        let params = PqProfile::Testnet3.params();
        let genesis = &params.genesis;
        let txs = genesis.build_genesis_transactions();
        assert_eq!(txs.len(), 1);
        assert!(txs[0].inputs.is_empty() && txs[0].outputs.is_empty());
        assert_eq!(vector["coinbase_transaction_id"], txs[0].id().to_string());
        assert_eq!(vector["coinbase_payload_hex"], faster_hex::hex_string(genesis.coinbase_payload));
        assert_eq!(vector["hash_merkle_root"], genesis.hash_merkle_root.to_string());
        assert_eq!(vector["genesis_hash"], Header::from(genesis).hash.to_string());
        assert_eq!(vector["utxo_commitment"], genesis.utxo_commitment.to_string());
        assert_eq!(vector["network_name"], params.network_name());
        assert_eq!(vector["chain_id"], Hash::from_bytes(PQ_TESTNET3_CHAIN_ID).to_string());
        assert_eq!(vector["hrp"], params.prefix().to_string());
        let mut wrong = genesis.clone();
        wrong.utxo_commitment = EMPTY_MUHASH;
        assert_ne!(genesis.hash, Header::from(&wrong).hash);
        let payload_offset = vector["hrp"].as_str().unwrap().len() + 1;
        assert_eq!(vector["addresses"].as_array().unwrap().len(), 3);
        for (sample, byte) in vector["addresses"].as_array().unwrap().iter().zip([0, 7, 255]) {
            let text = sample["address"].as_str().unwrap();
            let expected = Address::new(Prefix::PqTestnet3, Version::PubKeyMLDSAHash, &[byte; 32]);
            assert_eq!(expected.to_string(), text);
            assert_eq!(Address::try_from(text).unwrap(), expected);
            assert_eq!(Address::try_from(text.to_ascii_uppercase().as_str()).unwrap(), expected);
            assert_eq!(borsh::from_slice::<Address>(&borsh::to_vec(&expected).unwrap()).unwrap(), expected);
            let structured = serde_json::json!({"prefix": "qaspa-test2", "payload": &text[payload_offset..]});
            assert!(serde_json::from_value::<Address>(structured).is_err());
        }
        for invalid in vector["reject"].as_array().unwrap() {
            assert!(Address::try_from(invalid.as_str().unwrap()).is_err());
        }
    }

    #[test]
    fn known_profile_addresses_match_independent_shared_vectors() {
        let corpus: serde_json::Value =
            serde_json::from_str(include_str!("../../../../testing/fixtures/pq_address_profiles_v1.json")).unwrap();
        assert_eq!(corpus["revision"], "pq-address-profiles-v1-r1");
        assert_eq!(corpus["profiles"].as_array().unwrap().len(), 2);
        for vector in corpus["profiles"].as_array().unwrap() {
            assert_eq!(vector["addresses"].as_array().unwrap().len(), 3);
            let hrp = vector["hrp"].as_str().unwrap();
            let prefix = Prefix::try_from(hrp).unwrap();
            let profile = PqProfile::from_prefix(prefix).unwrap();
            let params = profile.params();
            assert_eq!(vector["profile"], profile.name());
            assert_eq!(vector["network_id"], params.net.to_string());
            assert_eq!(vector["chain_id"], Hash::from_bytes(params.pq_chain_id.unwrap()).to_string());
            assert_eq!(vector["genesis_hash"], params.genesis.hash.to_string());
            assert_eq!(borsh::to_vec(&prefix).unwrap(), [vector["prefix_discriminant"].as_u64().unwrap() as u8]);
            for sample in vector["addresses"].as_array().unwrap() {
                let commitment = sample["commitment_hex"]
                    .as_str()
                    .unwrap()
                    .as_bytes()
                    .chunks_exact(2)
                    .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
                    .collect::<Vec<_>>();
                let expected = Address::try_new(prefix, Version::PubKeyMLDSAHash, &commitment).unwrap();
                let text = sample["address"].as_str().unwrap();
                assert_eq!(expected.to_string(), text);
                assert_eq!(text.len(), hrp.len() + 60);
                assert_eq!(Address::try_from(text).unwrap(), expected);
                assert_eq!(Address::try_from(text.to_ascii_uppercase().as_str()).unwrap(), expected);
                assert_eq!(borsh::from_slice::<Address>(&borsh::to_vec(&expected).unwrap()).unwrap(), expected);
                let structured = serde_json::json!({"prefix": hrp, "payload": &text[hrp.len() + 1..]});
                assert_eq!(serde_json::from_value::<Address>(structured).unwrap(), expected);
            }
        }
        assert_eq!(corpus["reject"].as_array().unwrap().len(), 9);
        for rejected in corpus["reject"].as_array().unwrap() {
            assert!(Address::try_from(rejected["text"].as_str().unwrap()).is_err(), "{}", rejected["reason"]);
        }
    }
}
