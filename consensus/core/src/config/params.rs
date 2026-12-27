pub use super::{
    bps::{Bps, TenBps},
    constants::consensus::*,
    genesis::{DEVNET_GENESIS, GENESIS, GenesisBlock, SIMNET_GENESIS, TESTNET_GENESIS, TESTNET11_GENESIS},
};
use crate::{
    BlockLevel, KType,
    constants::{PQ_PAYMENT_CONTRACT_VERSION, STORAGE_MASS_PARAMETER},
    network::{NetworkId, NetworkType},
};
use kaspa_addresses::{PaymentSuite, Prefix};
use kaspa_math::Uint256;
use serde::{Deserialize, Serialize};
use std::{
    cmp::min,
    ops::{Deref, DerefMut},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForkActivation(u64);

impl ForkActivation {
    const NEVER: u64 = u64::MAX;
    const ALWAYS: u64 = 0;

    pub const fn new(daa_score: u64) -> Self {
        Self(daa_score)
    }

    pub const fn never() -> Self {
        Self(Self::NEVER)
    }

    pub const fn always() -> Self {
        Self(Self::ALWAYS)
    }

    /// Returns the actual DAA score triggering the activation. Should be used only
    /// for cases where the explicit value is required for computations (e.g., coinbase subsidy).
    /// Otherwise, **activation checks should always go through `self.is_active(..)`**
    pub fn daa_score(self) -> u64 {
        self.0
    }

    pub fn is_active(self, current_daa_score: u64) -> bool {
        current_daa_score >= self.0
    }

    /// Checks if the fork was "recently" activated, i.e., in the time frame of the provided range.
    /// This function returns false for forks that were always active, since they were never activated.
    pub fn is_within_range_from_activation(self, current_daa_score: u64, range: u64) -> bool {
        self != Self::always() && self.is_active(current_daa_score) && current_daa_score < self.0 + range
    }

    /// Checks if the fork is expected to be activated "soon", i.e., in the time frame of the provided range.
    /// Returns the distance from activation if so, or `None` otherwise.  
    pub fn is_within_range_before_activation(self, current_daa_score: u64, range: u64) -> Option<u64> {
        if !self.is_active(current_daa_score) && current_daa_score + range > self.0 { Some(self.0 - current_daa_score) } else { None }
    }
}

/// A consensus parameter which depends on forking activation
#[derive(Clone, Copy, Debug)]
pub struct ForkedParam<T: Copy> {
    pre: T,
    post: T,
    activation: ForkActivation,
}

impl<T: Copy> ForkedParam<T> {
    const fn new(pre: T, post: T, activation: ForkActivation) -> Self {
        Self { pre, post, activation }
    }

    pub const fn new_const(val: T) -> Self {
        Self { pre: val, post: val, activation: ForkActivation::never() }
    }

    pub fn activation(&self) -> ForkActivation {
        self.activation
    }

    pub fn get(&self, daa_score: u64) -> T {
        if self.activation.is_active(daa_score) { self.post } else { self.pre }
    }

    /// Returns the value before activation (=pre unless activation = always)
    pub fn before(&self) -> T {
        match self.activation.0 {
            ForkActivation::ALWAYS => self.post,
            _ => self.pre,
        }
    }

    /// Returns the permanent long-term value after activation (=post unless the activation is never scheduled)
    pub fn after(&self) -> T {
        match self.activation.0 {
            ForkActivation::NEVER => self.pre,
            _ => self.post,
        }
    }

    /// Maps the ForkedParam<T> to a new ForkedParam<U> by applying a map function on both pre and post
    pub fn map<U: Copy, F: Fn(T) -> U>(&self, f: F) -> ForkedParam<U> {
        ForkedParam::new(f(self.pre), f(self.post), self.activation)
    }
}

impl<T: Copy + Ord> ForkedParam<T> {
    /// Returns the min of `pre` and `post` values. Useful for non-consensus initializations
    /// which require knowledge of the value bounds.
    ///
    /// Note that if activation is not scheduled (set to never) then pre is always returned,
    /// and if activation is set to always (since inception), post will be returned.
    pub fn lower_bound(&self) -> T {
        match self.activation.0 {
            ForkActivation::NEVER => self.pre,
            ForkActivation::ALWAYS => self.post,
            _ => self.pre.min(self.post),
        }
    }

    /// Returns the max of `pre` and `post` values. Useful for non-consensus initializations
    /// which require knowledge of the value bounds.
    ///
    /// Note that if activation is not scheduled (set to never) then pre is always returned,
    /// and if activation is set to always (since inception), post will be returned.
    pub fn upper_bound(&self) -> T {
        match self.activation.0 {
            ForkActivation::NEVER => self.pre,
            ForkActivation::ALWAYS => self.post,
            _ => self.pre.max(self.post),
        }
    }
}

/// The rule that prices a block from its DAA score.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubsidySchedule {
    /// The inherited pre-deflationary base subsidy and monthly table.
    Inherited,
    /// D07: at most 69 billion coins, 23-month periods, six-month slow start. No network selects it yet.
    /// It needs a fresh genesis at DAA score 0 and one block rate from genesis.
    Capped69B,
}

impl SubsidySchedule {
    /// The maximum supply in atomic units. The per-transaction bound stays [`MAX_SOMPI`](crate::constants::MAX_SOMPI).
    pub const fn max_supply(self) -> u64 {
        match self {
            Self::Inherited => crate::constants::MAX_SOMPI,
            Self::Capped69B => 69_000_000_000 * crate::constants::SOMPI_PER_KASPA,
        }
    }
}

/// Blockrate-related consensus params.
/// Grouped together under a single struct because they are logically related and
/// in order to easily support **future BPS acceleration hardforks** (by simply adding
/// a forked instance of blockrate params to the main [`Params`]).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlockrateParams {
    pub target_time_per_block: u64, // (milliseconds)
    pub ghostdag_k: KType,
    pub past_median_time_sample_rate: u64,
    pub difficulty_sample_rate: u64,
    pub max_block_parents: u8,
    pub mergeset_size_limit: u64,
    pub merge_depth: u64,
    pub finality_depth: u64,
    pub pruning_depth: u64,
    pub coinbase_maturity: u64,
}

impl BlockrateParams {
    pub const fn new<const BPS: u64>() -> Self {
        Self {
            target_time_per_block: Bps::<BPS>::target_time_per_block(),
            ghostdag_k: Bps::<BPS>::ghostdag_k(),
            past_median_time_sample_rate: Bps::<BPS>::past_median_time_sample_rate(),
            difficulty_sample_rate: Bps::<BPS>::difficulty_adjustment_sample_rate(),
            max_block_parents: Bps::<BPS>::max_block_parents(),
            mergeset_size_limit: Bps::<BPS>::mergeset_size_limit(),
            merge_depth: Bps::<BPS>::merge_depth_bound(),
            finality_depth: Bps::<BPS>::finality_depth(),
            pruning_depth: Bps::<BPS>::pruning_depth(),
            coinbase_maturity: Bps::<BPS>::coinbase_maturity(),
        }
    }

    pub const fn increase_max_block_parents(mut self, max_block_parents: u8) -> Self {
        if self.max_block_parents < max_block_parents {
            self.max_block_parents = max_block_parents;
        }
        self
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OverrideParams {
    /// Timestamp deviation tolerance (in seconds)
    pub timestamp_deviation_tolerance: Option<u64>,

    /// Size of the sampled block window that is used to calculate the past median time of each block
    pub past_median_time_window_size: Option<usize>,

    /// Size of the sampled block window that is used to calculate the required difficulty of each block
    pub difficulty_window_size: Option<usize>,

    /// The minimum size a difficulty window (full or sampled) must have to trigger a DAA calculation
    pub min_difficulty_window_size: Option<usize>,

    pub coinbase_payload_script_public_key_max_len: Option<u8>,
    pub max_coinbase_payload_len: Option<usize>,

    pub max_tx_inputs: Option<usize>,
    pub max_tx_outputs: Option<usize>,
    pub max_signature_script_len: Option<usize>,
    pub max_script_public_key_len: Option<usize>,
    pub mass_per_tx_byte: Option<u64>,
    pub mass_per_script_pub_key_byte: Option<u64>,
    pub mass_per_sig_op: Option<u64>,
    pub max_block_mass: Option<u64>,

    /// The parameter for scaling inverse KAS value to mass units (KIP-0009)
    pub storage_mass_parameter: Option<u64>,

    /// DAA score after which the pre-deflationary period switches to the deflationary period
    pub deflationary_phase_daa_score: Option<u64>,

    pub pre_deflationary_phase_base_subsidy: Option<u64>,
    pub skip_proof_of_work: Option<bool>,
    pub max_block_level: Option<BlockLevel>,
    pub pruning_proof_m: Option<u64>,

    /// Blockrate-related params
    pub blockrate: Option<BlockrateParams>,

    /// Target time per block prior to the crescendo hardfork (in milliseconds)
    pub pre_crescendo_target_time_per_block: Option<u64>,

    /// Crescendo activation DAA score
    pub crescendo_activation: Option<ForkActivation>,
    pub mldsa_master_activation: Option<ForkActivation>,
}

impl From<Params> for OverrideParams {
    fn from(p: Params) -> Self {
        Self {
            timestamp_deviation_tolerance: Some(p.timestamp_deviation_tolerance),
            pre_crescendo_target_time_per_block: Some(p.pre_crescendo_target_time_per_block),
            difficulty_window_size: Some(p.difficulty_window_size),
            past_median_time_window_size: Some(p.past_median_time_window_size),
            min_difficulty_window_size: Some(p.min_difficulty_window_size),
            coinbase_payload_script_public_key_max_len: Some(p.coinbase_payload_script_public_key_max_len),
            max_coinbase_payload_len: Some(p.max_coinbase_payload_len),
            max_tx_inputs: Some(p.max_tx_inputs),
            max_tx_outputs: Some(p.max_tx_outputs),
            max_signature_script_len: Some(p.max_signature_script_len),
            max_script_public_key_len: Some(p.max_script_public_key_len),
            mass_per_tx_byte: Some(p.mass_per_tx_byte),
            mass_per_script_pub_key_byte: Some(p.mass_per_script_pub_key_byte),
            mass_per_sig_op: Some(p.mass_per_sig_op),
            max_block_mass: Some(p.max_block_mass),
            storage_mass_parameter: Some(p.storage_mass_parameter),
            deflationary_phase_daa_score: Some(p.deflationary_phase_daa_score),
            pre_deflationary_phase_base_subsidy: Some(p.pre_deflationary_phase_base_subsidy),
            skip_proof_of_work: Some(p.skip_proof_of_work),
            max_block_level: Some(p.max_block_level),
            pruning_proof_m: Some(p.pruning_proof_m),
            blockrate: Some(p.blockrate),
            crescendo_activation: Some(p.crescendo_activation),
            mldsa_master_activation: Some(p.mldsa_master_activation),
        }
    }
}

/// Consensus parameters. Contains settings and configurations which are consensus-sensitive.
/// Changing one of these on a network node would exclude and prevent it from reaching consensus
/// with the other unmodified nodes.
#[derive(Clone, Debug)]
pub struct Params {
    pub dns_seeders: &'static [&'static str],
    pub net: NetworkId,
    pub genesis: GenesisBlock,
    /// Explicit compact-payment replay domain; None retains inherited profiles.
    pub pq_chain_id: Option<[u8; 32]>,

    /// Timestamp deviation tolerance (in seconds)
    pub timestamp_deviation_tolerance: u64,

    /// Defines the highest allowed proof of work difficulty value for a block as a [`Uint256`]
    pub max_difficulty_target: Uint256,

    /// Highest allowed proof of work difficulty as a floating number
    pub max_difficulty_target_f64: f64,

    /// Size of the sampled block window that is used to calculate the past median time of each block
    pub past_median_time_window_size: usize,

    /// Size of the sampled block window that is used to calculate the required difficulty of each block
    pub difficulty_window_size: usize,

    /// The minimum size a difficulty window must have to trigger a DAA calculation
    pub min_difficulty_window_size: usize,

    pub coinbase_payload_script_public_key_max_len: u8,
    pub max_coinbase_payload_len: usize,

    pub max_tx_inputs: usize,
    pub max_tx_outputs: usize,
    pub max_signature_script_len: usize,
    pub max_script_public_key_len: usize,

    pub mass_per_tx_byte: u64,
    pub mass_per_script_pub_key_byte: u64,
    pub mass_per_sig_op: u64,
    pub max_block_mass: u64,

    /// The parameter for scaling inverse KAS value to mass units (KIP-0009)
    pub storage_mass_parameter: u64,

    /// DAA score after which the pre-deflationary period switches to the deflationary period
    pub deflationary_phase_daa_score: u64,

    pub pre_deflationary_phase_base_subsidy: u64,
    /// Fixed by the network definition. Deliberately absent from [`OverrideParams`].
    pub subsidy_schedule: SubsidySchedule,
    pub skip_proof_of_work: bool,
    pub max_block_level: BlockLevel,
    pub pruning_proof_m: u64,

    /// Blockrate-related params
    pub blockrate: BlockrateParams,

    /// Target time per block prior to the crescendo hardfork (in milliseconds).
    /// Required permanently in order to calculate the subsidy month from the current DAA score
    pub pre_crescendo_target_time_per_block: u64,

    /// Crescendo activation DAA score
    pub crescendo_activation: ForkActivation,
    pub mldsa_master_activation: ForkActivation,
}

impl Params {
    /// Returns the past median time sample rate
    #[inline]
    #[must_use]
    pub fn past_median_time_sample_rate(&self) -> u64 {
        self.blockrate.past_median_time_sample_rate
    }

    /// Returns the difficulty sample rate
    #[inline]
    #[must_use]
    pub fn difficulty_sample_rate(&self) -> u64 {
        self.blockrate.difficulty_sample_rate
    }

    /// Returns the target time per block
    #[inline]
    #[must_use]
    pub fn target_time_per_block(&self) -> u64 {
        self.blockrate.target_time_per_block
    }

    /// Returns the expected number of blocks per second
    #[inline]
    #[must_use]
    pub fn bps(&self) -> u64 {
        1000 / self.blockrate.target_time_per_block
    }

    /// Returns the expected number of blocks per second throughout history (currently represented as [`ForkedParam`]).
    /// Required permanently in order to calculate the subsidy month from the current DAA score.
    #[inline]
    #[must_use]
    pub fn bps_history(&self) -> ForkedParam<u64> {
        ForkedParam::new(
            1000 / self.pre_crescendo_target_time_per_block,
            1000 / self.blockrate.target_time_per_block,
            self.crescendo_activation,
        )
    }

    pub fn ghostdag_k(&self) -> KType {
        self.blockrate.ghostdag_k
    }

    pub fn max_block_parents(&self) -> u8 {
        self.blockrate.max_block_parents
    }

    pub fn mergeset_size_limit(&self) -> u64 {
        self.blockrate.mergeset_size_limit
    }

    pub fn merge_depth(&self) -> u64 {
        self.blockrate.merge_depth
    }

    pub fn finality_depth(&self) -> u64 {
        self.blockrate.finality_depth
    }

    pub fn pruning_depth(&self) -> u64 {
        self.blockrate.pruning_depth
    }

    pub fn coinbase_maturity(&self) -> u64 {
        self.blockrate.coinbase_maturity
    }

    pub fn finality_duration_in_milliseconds(&self) -> u64 {
        self.blockrate.target_time_per_block * self.blockrate.finality_depth
    }

    pub fn difficulty_window_duration_in_block_units(&self) -> u64 {
        self.blockrate.difficulty_sample_rate * self.difficulty_window_size as u64
    }

    pub fn expected_difficulty_window_duration_in_milliseconds(&self) -> u64 {
        self.blockrate.target_time_per_block * self.blockrate.difficulty_sample_rate * self.difficulty_window_size as u64
    }

    /// Returns the depth at which the anticone of a chain block is final (i.e., is a permanently closed set).
    /// Based on the analysis at <https://github.com/kaspanet/docs/blob/main/Reference/prunality/Prunality.pdf>
    /// and on the decomposition of merge depth (rule R-I therein) from finality depth (φ)
    pub fn anticone_finalization_depth(&self) -> u64 {
        let anticone_finalization_depth = self.blockrate.finality_depth
            + self.blockrate.merge_depth
            + 4 * self.blockrate.mergeset_size_limit * self.blockrate.ghostdag_k as u64
            + 2 * self.blockrate.ghostdag_k as u64
            + 2;

        // In mainnet it's guaranteed that `self.pruning_depth` is greater
        // than `anticone_finalization_depth`, but for some tests we use
        // a smaller (unsafe) pruning depth, so we return the minimum of
        // the two to avoid a situation where a block can be pruned and
        // not finalized.
        min(self.blockrate.pruning_depth, anticone_finalization_depth)
    }

    #[inline]
    pub fn mldsa_master_enabled(&self, daa_score: u64) -> bool {
        match self.mldsa_master_activation {
            activation if activation == ForkActivation::never() => false,
            activation if activation == ForkActivation::always() => true,
            activation => activation.is_active(daa_score),
        }
    }

    /// Resolve the immutable tuple before opening storage, validating transactions or mining.
    /// Devnet without a Chain ID is also a supported legacy network.
    pub fn validate_pq_profile(&self) -> Result<Option<PqProfile>, &'static str> {
        let Some(chain) = self.pq_chain_id else {
            if self.net == PqProfile::Testnet2.network_id()
                || self.net == PqProfile::Testnet3.network_id()
                || PqProfile::ALL.iter().any(|profile| self.genesis.coinbase_payload.ends_with(&profile.chain_id()))
            {
                return Err("missing PQ Chain ID");
            }
            return Ok(None);
        };
        let profile = PqProfile::compiled_from_chain_id(&chain).ok_or("unknown PQ Chain ID")?;
        if self.net != profile.network_id() || self.genesis != profile.params().genesis {
            return Err("PQ Chain ID, network and genesis must match one compiled profile");
        }
        Ok(Some(profile))
    }

    pub fn pq_payment_context(&self) -> Result<Option<crate::pq_payment::PqPaymentContext>, &'static str> {
        self.validate_pq_profile().map(|profile| profile.map(crate::pq_payment::PqPaymentContext::from_profile))
    }

    /// Keep the payment qualification profile out of the legacy state backend.
    /// The node has no QuHash store or virtual-state implementation yet.
    pub fn validate_muhash_profile(&self) -> Result<(), &'static str> {
        if self.validate_pq_profile()?.is_some_and(PqProfile::uses_quhash) {
            return Err("private Testnet3 requires QuHash state support");
        }
        Ok(())
    }

    /// Fast state dispatch after tuple validation. Block data cannot select the rule.
    pub fn uses_quhash(&self) -> bool {
        self.pq_chain_id.is_some_and(|chain| PqProfile::compiled_from_chain_id(&chain).expect("unvalidated PQ chain").uses_quhash())
    }

    #[cfg(feature = "quhash-test-fixture")]
    pub fn is_short_quhash_fixture(&self) -> bool {
        self.uses_quhash() && self.pruning_depth() == SHORT_QUHASH_PRUNING_DEPTH
    }

    pub fn network_name(&self) -> String {
        match self.pq_chain_id {
            Some(id) => {
                let Some(profile) = PqProfile::compiled_from_chain_id(&id) else {
                    return format!("unsupported-pq-{}-{}", kaspa_hashes::Hash::from_bytes(id), self.genesis.hash);
                };
                let name =
                    format!("qaspa-pq-v{}-{}-{}", profile.admission_version(), kaspa_hashes::Hash::from_bytes(id), self.genesis.hash);
                #[cfg(feature = "quhash-test-fixture")]
                if self.is_short_quhash_fixture() {
                    return format!("{name}-short-depth");
                }
                name
            }
            None => self.net.to_prefixed(),
        }
    }

    pub fn prefix(&self) -> Prefix {
        match self.pq_chain_id {
            Some(chain) => {
                PqProfile::compiled_from_chain_id(&chain).expect("unknown PQ profile has no supported address prefix").prefix()
            }
            None => self.net.into(),
        }
    }

    pub fn default_p2p_port(&self) -> u16 {
        self.net.default_p2p_port()
    }

    pub fn default_rpc_port(&self) -> u16 {
        self.net.default_rpc_port()
    }

    pub fn override_params(self, overrides: OverrideParams) -> Self {
        Self {
            dns_seeders: self.dns_seeders,
            net: self.net,
            genesis: self.genesis.clone(),
            pq_chain_id: self.pq_chain_id,

            timestamp_deviation_tolerance: overrides.timestamp_deviation_tolerance.unwrap_or(self.timestamp_deviation_tolerance),

            max_difficulty_target: self.max_difficulty_target,
            max_difficulty_target_f64: self.max_difficulty_target_f64,

            difficulty_window_size: overrides.difficulty_window_size.unwrap_or(self.difficulty_window_size),
            past_median_time_window_size: overrides.past_median_time_window_size.unwrap_or(self.past_median_time_window_size),
            min_difficulty_window_size: overrides.min_difficulty_window_size.unwrap_or(self.min_difficulty_window_size),

            coinbase_payload_script_public_key_max_len: overrides
                .coinbase_payload_script_public_key_max_len
                .unwrap_or(self.coinbase_payload_script_public_key_max_len),

            max_coinbase_payload_len: overrides.max_coinbase_payload_len.unwrap_or(self.max_coinbase_payload_len),

            max_tx_inputs: overrides.max_tx_inputs.unwrap_or(self.max_tx_inputs),
            max_tx_outputs: overrides.max_tx_outputs.unwrap_or(self.max_tx_outputs),
            max_signature_script_len: overrides.max_signature_script_len.unwrap_or(self.max_signature_script_len),
            max_script_public_key_len: overrides.max_script_public_key_len.unwrap_or(self.max_script_public_key_len),
            mass_per_tx_byte: overrides.mass_per_tx_byte.unwrap_or(self.mass_per_tx_byte),
            mass_per_script_pub_key_byte: overrides.mass_per_script_pub_key_byte.unwrap_or(self.mass_per_script_pub_key_byte),
            mass_per_sig_op: overrides.mass_per_sig_op.unwrap_or(self.mass_per_sig_op),
            max_block_mass: overrides.max_block_mass.unwrap_or(self.max_block_mass),

            storage_mass_parameter: overrides.storage_mass_parameter.unwrap_or(self.storage_mass_parameter),

            deflationary_phase_daa_score: overrides.deflationary_phase_daa_score.unwrap_or(self.deflationary_phase_daa_score),

            pre_deflationary_phase_base_subsidy: overrides
                .pre_deflationary_phase_base_subsidy
                .unwrap_or(self.pre_deflationary_phase_base_subsidy),
            subsidy_schedule: self.subsidy_schedule,

            skip_proof_of_work: overrides.skip_proof_of_work.unwrap_or(self.skip_proof_of_work),

            max_block_level: overrides.max_block_level.unwrap_or(self.max_block_level),

            pruning_proof_m: overrides.pruning_proof_m.unwrap_or(self.pruning_proof_m),

            blockrate: overrides.blockrate.clone().unwrap_or(self.blockrate.clone()),

            pre_crescendo_target_time_per_block: overrides
                .pre_crescendo_target_time_per_block
                .unwrap_or(self.pre_crescendo_target_time_per_block),

            crescendo_activation: overrides.crescendo_activation.unwrap_or(self.crescendo_activation),
            mldsa_master_activation: overrides.mldsa_master_activation.unwrap_or(self.mldsa_master_activation),
        }
    }
}

impl Deref for Params {
    type Target = BlockrateParams;

    fn deref(&self) -> &Self::Target {
        &self.blockrate
    }
}

impl DerefMut for Params {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.blockrate
    }
}

impl From<NetworkType> for Params {
    fn from(value: NetworkType) -> Self {
        match value {
            NetworkType::Mainnet => MAINNET_PARAMS,
            NetworkType::Testnet => TESTNET_PARAMS,
            NetworkType::Devnet => DEVNET_PARAMS,
            NetworkType::Simnet => SIMNET_PARAMS,
        }
    }
}

impl From<NetworkId> for Params {
    fn from(value: NetworkId) -> Self {
        match value.network_type {
            NetworkType::Mainnet => MAINNET_PARAMS,
            NetworkType::Testnet => match value.suffix {
                Some(2) => pq_testnet_params(),
                Some(3) => pq_testnet3_params(),
                Some(10) => TESTNET_PARAMS,
                // Legacy fallback remains testnet-10; known PQ mappings are exact.
                Some(_) | None => TESTNET_PARAMS,
            },
            NetworkType::Devnet => DEVNET_PARAMS,
            NetworkType::Simnet => SIMNET_PARAMS,
        }
    }
}

pub const MAINNET_PARAMS: Params = Params {
    dns_seeders: &[
        // This DNS seeder is run by Denis Mashkevich
        "mainnet-dnsseed-1.kaspanet.org",
        // This DNS seeder is run by Denis Mashkevich
        "mainnet-dnsseed-2.kaspanet.org",
        // This DNS seeder is run by Georges Künzli
        "seeder1.kaspad.net",
        // This DNS seeder is run by Georges Künzli
        "seeder2.kaspad.net",
        // This DNS seeder is run by Georges Künzli
        "seeder3.kaspad.net",
        // This DNS seeder is run by Georges Künzli
        "seeder4.kaspad.net",
        // This DNS seeder is run by Tim
        "kaspadns.kaspacalc.net",
        // This DNS seeder is run by supertypo
        "n-mainnet.kaspa.ws",
        // This DNS seeder is run by -gerri-
        "dnsseeder-kaspa-mainnet.x-con.at",
    ],
    net: NetworkId::new(NetworkType::Mainnet),
    genesis: GENESIS,
    pq_chain_id: None,
    timestamp_deviation_tolerance: TIMESTAMP_DEVIATION_TOLERANCE,
    max_difficulty_target: MAX_DIFFICULTY_TARGET,
    max_difficulty_target_f64: MAX_DIFFICULTY_TARGET_AS_F64,
    past_median_time_window_size: MEDIAN_TIME_SAMPLED_WINDOW_SIZE as usize,
    difficulty_window_size: DIFFICULTY_SAMPLED_WINDOW_SIZE as usize,
    min_difficulty_window_size: MIN_DIFFICULTY_WINDOW_SIZE,
    coinbase_payload_script_public_key_max_len: 150,
    max_coinbase_payload_len: 204,

    // Limit the cost of calculating compute/transient/storage masses
    max_tx_inputs: 1000,
    max_tx_outputs: 1000,
    // Transient mass enforces a limit of 125Kb, however script engine max scripts size is 10Kb so there's no point in surpassing that.
    max_signature_script_len: 10_000,
    // Compute mass enforces a limit of ~45.5Kb, however script engine max scripts size is 10Kb so there's no point in surpassing that.
    // Note that storage mass will kick in and gradually penalize also for lower lengths (generalized KIP-0009, plurality will be high).
    max_script_public_key_len: 10_000,

    // Mass parameters optimized for ML-DSA post-quantum signatures
    // mass_per_script_pub_key_byte reduced from 10->2 to accommodate large ML-DSA pubkeys (1312 bytes)
    // mass_per_sig_op reduced from 1000->800 to balance signature verification cost
    // max_block_mass increased from 500_000->2_000_000 to maintain throughput with larger transactions
    mass_per_tx_byte: 1,
    mass_per_script_pub_key_byte: 2,
    mass_per_sig_op: 800,
    max_block_mass: 2_000_000,

    storage_mass_parameter: STORAGE_MASS_PARAMETER,

    // deflationary_phase_daa_score is the DAA score after which the pre-deflationary period
    // switches to the deflationary period. This number is calculated as follows:
    // We define a year as 365.25 days
    // Half a year in seconds = 365.25 / 2 * 24 * 60 * 60 = 15778800
    // The network was down for three days shortly after launch
    // Three days in seconds = 3 * 24 * 60 * 60 = 259200
    deflationary_phase_daa_score: 15778800 - 259200,
    pre_deflationary_phase_base_subsidy: 50000000000,
    subsidy_schedule: SubsidySchedule::Inherited,
    skip_proof_of_work: false,
    max_block_level: 225,
    pruning_proof_m: 1000,

    blockrate: BlockrateParams::new::<10>(),

    pre_crescendo_target_time_per_block: 1000,

    // Roughly 2025-05-05 1500 UTC
    crescendo_activation: ForkActivation::new(110_165_000),
    // Mainnet: MLDSA master is enabled by default
    mldsa_master_activation: ForkActivation::always(),
};

pub const TESTNET_PARAMS: Params = Params {
    dns_seeders: &[
        // This DNS seeder is run by Tiram
        "seeder1-testnet.kaspad.net",
        // This DNS seeder is run by -gerri-
        "dnsseeder-kaspa-testnet.x-con.at",
        // This DNS seeder is run by supertypo
        "n-testnet-10.kaspa.ws",
    ],
    net: NetworkId::with_suffix(NetworkType::Testnet, 10),
    genesis: TESTNET_GENESIS,
    pq_chain_id: None,
    timestamp_deviation_tolerance: TIMESTAMP_DEVIATION_TOLERANCE,
    max_difficulty_target: MAX_DIFFICULTY_TARGET,
    max_difficulty_target_f64: MAX_DIFFICULTY_TARGET_AS_F64,
    past_median_time_window_size: MEDIAN_TIME_SAMPLED_WINDOW_SIZE as usize,
    difficulty_window_size: DIFFICULTY_SAMPLED_WINDOW_SIZE as usize,
    min_difficulty_window_size: MIN_DIFFICULTY_WINDOW_SIZE,
    coinbase_payload_script_public_key_max_len: 150,
    max_coinbase_payload_len: 204,

    // Limit the cost of calculating compute/transient/storage masses
    max_tx_inputs: 1000,
    max_tx_outputs: 1000,
    // Transient mass enforces a limit of 125Kb, however script engine max scripts size is 10Kb so there's no point in surpassing that.
    max_signature_script_len: 10_000,
    // Compute mass enforces a limit of ~45.5Kb, however script engine max scripts size is 10Kb so there's no point in surpassing that.
    // Note that storage mass will kick in and gradually penalize also for lower lengths (generalized KIP-0009, plurality will be high).
    max_script_public_key_len: 10_000,

    // Mass parameters optimized for ML-DSA post-quantum signatures
    // mass_per_script_pub_key_byte reduced from 10->2 to accommodate large ML-DSA pubkeys (1312 bytes)
    // mass_per_sig_op reduced from 1000->800 to balance signature verification cost
    // max_block_mass increased from 500_000->2_000_000 to maintain throughput with larger transactions
    mass_per_tx_byte: 1,
    mass_per_script_pub_key_byte: 2,
    mass_per_sig_op: 800,
    max_block_mass: 2_000_000,

    storage_mass_parameter: STORAGE_MASS_PARAMETER,
    // deflationary_phase_daa_score is the DAA score after which the pre-deflationary period
    // switches to the deflationary period. This number is calculated as follows:
    // We define a year as 365.25 days
    // Half a year in seconds = 365.25 / 2 * 24 * 60 * 60 = 15778800
    // The network was down for three days shortly after launch
    // Three days in seconds = 3 * 24 * 60 * 60 = 259200
    deflationary_phase_daa_score: 15778800 - 259200,
    pre_deflationary_phase_base_subsidy: 50000000000,
    subsidy_schedule: SubsidySchedule::Inherited,
    skip_proof_of_work: false,
    max_block_level: 250,
    pruning_proof_m: 1000,

    blockrate: BlockrateParams::new::<10>(),

    pre_crescendo_target_time_per_block: 1000,

    // 18:30 UTC, March 6, 2025
    crescendo_activation: ForkActivation::new(88_657_000),
    // Testnet: MLDSA master is enabled by default
    mldsa_master_activation: ForkActivation::always(),
};

pub const SIMNET_PARAMS: Params = Params {
    dns_seeders: &[],
    net: NetworkId::new(NetworkType::Simnet),
    genesis: SIMNET_GENESIS,
    pq_chain_id: None,
    timestamp_deviation_tolerance: TIMESTAMP_DEVIATION_TOLERANCE,
    max_difficulty_target: MAX_DIFFICULTY_TARGET,
    max_difficulty_target_f64: MAX_DIFFICULTY_TARGET_AS_F64,
    past_median_time_window_size: MEDIAN_TIME_SAMPLED_WINDOW_SIZE as usize,
    difficulty_window_size: DIFFICULTY_SAMPLED_WINDOW_SIZE as usize,
    min_difficulty_window_size: MIN_DIFFICULTY_WINDOW_SIZE,

    deflationary_phase_daa_score: TenBps::deflationary_phase_daa_score(),
    pre_deflationary_phase_base_subsidy: TenBps::pre_deflationary_phase_base_subsidy(),
    subsidy_schedule: SubsidySchedule::Inherited,
    coinbase_payload_script_public_key_max_len: 150,
    max_coinbase_payload_len: 204,

    max_tx_inputs: 1000,
    max_tx_outputs: 1000,
    max_signature_script_len: 10_000,
    max_script_public_key_len: 10_000,

    // Mass parameters optimized for ML-DSA post-quantum signatures
    // mass_per_script_pub_key_byte reduced from 10->2 to accommodate large ML-DSA pubkeys (1312 bytes)
    // mass_per_sig_op reduced from 1000->800 to balance signature verification cost
    // max_block_mass increased from 500_000->2_000_000 to maintain throughput with larger transactions
    mass_per_tx_byte: 1,
    mass_per_script_pub_key_byte: 2,
    mass_per_sig_op: 800,
    max_block_mass: 2_000_000,

    storage_mass_parameter: STORAGE_MASS_PARAMETER,

    skip_proof_of_work: true, // For simnet only, PoW can be simulated by default
    max_block_level: 250,
    pruning_proof_m: PRUNING_PROOF_M,

    // For simnet, we deviate from default 10BPS configuration and allow at least 64 parents in order to support mempool benchmarks out of the box
    blockrate: BlockrateParams::new::<10>().increase_max_block_parents(64),

    pre_crescendo_target_time_per_block: TenBps::target_time_per_block(),

    crescendo_activation: ForkActivation::always(),
    mldsa_master_activation: ForkActivation::always(),
};

pub const DEVNET_PARAMS: Params = Params {
    dns_seeders: &[],
    net: NetworkId::new(NetworkType::Devnet),
    genesis: DEVNET_GENESIS,
    pq_chain_id: None,
    timestamp_deviation_tolerance: TIMESTAMP_DEVIATION_TOLERANCE,
    max_difficulty_target: MAX_DIFFICULTY_TARGET,
    max_difficulty_target_f64: MAX_DIFFICULTY_TARGET_AS_F64,
    past_median_time_window_size: MEDIAN_TIME_SAMPLED_WINDOW_SIZE as usize,
    difficulty_window_size: DIFFICULTY_SAMPLED_WINDOW_SIZE as usize,
    min_difficulty_window_size: MIN_DIFFICULTY_WINDOW_SIZE,
    coinbase_payload_script_public_key_max_len: 150,
    max_coinbase_payload_len: 204,
    max_tx_inputs: 1000,
    max_tx_outputs: 1000,
    max_signature_script_len: 10_000,
    max_script_public_key_len: 10_000,

    // Mass parameters optimized for ML-DSA post-quantum signatures
    // mass_per_script_pub_key_byte reduced from 10->2 to accommodate large ML-DSA pubkeys (1312 bytes)
    // mass_per_sig_op reduced from 1000->800 to balance signature verification cost
    // max_block_mass increased from 500_000->2_000_000 to maintain throughput with larger transactions
    mass_per_tx_byte: 1,
    mass_per_script_pub_key_byte: 2,
    mass_per_sig_op: 800,
    max_block_mass: 2_000_000,

    storage_mass_parameter: STORAGE_MASS_PARAMETER,

    deflationary_phase_daa_score: 0,
    pre_deflationary_phase_base_subsidy: 50000000000,
    subsidy_schedule: SubsidySchedule::Inherited,
    skip_proof_of_work: false,
    max_block_level: 250,
    pruning_proof_m: 1000,

    blockrate: BlockrateParams::new::<10>(),

    pre_crescendo_target_time_per_block: 1000,

    crescendo_activation: ForkActivation::always(),
    mldsa_master_activation: ForkActivation::always(),
};

/// Local controlled qualification only. Production parameters are not selected.
pub fn pq_devnet_params() -> Params {
    let mut params = DEVNET_PARAMS;
    params.genesis = super::genesis::pq_devnet_genesis();
    params.pq_chain_id = Some(super::genesis::PQ_DEVNET_CHAIN_ID);
    params.skip_proof_of_work = false;
    params.blockrate.coinbase_maturity = 10;
    params.mldsa_master_activation = ForkActivation::never();
    params
}

/// Fixed PQ identities. Public Testnet selection is separate from the local pilot.
/// This is not a runtime-configurable network registry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PqProfile {
    Devnet1,
    Testnet2,
    /// Private qualification instance only. Never reused for public activation.
    Testnet3,
}

impl PqProfile {
    /// Includes offline qualification profiles. Runtime selection must use the guarded lookups.
    pub const ALL: [Self; 3] = [Self::Devnet1, Self::Testnet2, Self::Testnet3];

    pub const fn chain_id(self) -> [u8; 32] {
        match self {
            Self::Devnet1 => super::genesis::PQ_DEVNET_CHAIN_ID,
            Self::Testnet2 => super::genesis::PQ_TESTNET_CHAIN_ID,
            Self::Testnet3 => super::genesis::PQ_TESTNET3_CHAIN_ID,
        }
    }

    pub const fn payment_suite(self) -> PaymentSuite {
        match self {
            Self::Devnet1 | Self::Testnet2 => PaymentSuite::Mldsa44,
            Self::Testnet3 => PaymentSuite::Mldsa87,
        }
    }

    pub const fn admission_version(self) -> u16 {
        match self {
            Self::Devnet1 | Self::Testnet2 => PQ_PAYMENT_CONTRACT_VERSION,
            Self::Testnet3 => 3,
        }
    }

    pub const fn uses_quhash(self) -> bool {
        match self {
            Self::Devnet1 | Self::Testnet2 => false,
            Self::Testnet3 => true,
        }
    }

    /// Distinguishes a public software candidate from disposable local qualification instances.
    /// It is not evidence that a deployment or release has been qualified.
    pub const fn is_public(self) -> bool {
        matches!(self, Self::Testnet2)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Devnet1 => "pq-devnet-1",
            Self::Testnet2 => "pq-testnet-2",
            Self::Testnet3 => "pq-testnet-3",
        }
    }

    pub const fn prefix(self) -> Prefix {
        match self {
            Self::Devnet1 => Prefix::PqDevnet,
            Self::Testnet2 => Prefix::PqTestnet,
            Self::Testnet3 => Prefix::PqTestnet3,
        }
    }

    /// Runtime lookups stay limited to the two active ML-DSA-44 profiles.
    pub const fn from_prefix(prefix: Prefix) -> Option<Self> {
        match prefix {
            Prefix::PqDevnet => Some(Self::Devnet1),
            Prefix::PqTestnet => Some(Self::Testnet2),
            _ => None,
        }
    }

    pub const fn network_id(self) -> NetworkId {
        match self {
            Self::Devnet1 => NetworkId::new(NetworkType::Devnet),
            Self::Testnet2 => NetworkId::with_suffix(NetworkType::Testnet, 2),
            Self::Testnet3 => NetworkId::with_suffix(NetworkType::Testnet, 3),
        }
    }

    /// Resolve an exact identifier inside a PQ workflow; no legacy-category fallback.
    pub const fn from_network_id(network: NetworkId) -> Option<Self> {
        match network {
            NetworkId { network_type: NetworkType::Devnet, suffix: None } => Some(Self::Devnet1),
            NetworkId { network_type: NetworkType::Testnet, suffix: Some(2) } => Some(Self::Testnet2),
            _ => None,
        }
    }

    /// Unknown domains cannot be adopted as a known signing/storage profile.
    pub fn from_chain_id(chain: &[u8; 32]) -> Option<Self> {
        Self::compiled_from_chain_id(chain).filter(|profile| !profile.uses_quhash())
    }

    fn compiled_from_chain_id(chain: &[u8; 32]) -> Option<Self> {
        Self::ALL.into_iter().find(|profile| &profile.chain_id() == chain)
    }

    pub fn params(self) -> Params {
        match self {
            Self::Devnet1 => pq_devnet_params(),
            Self::Testnet2 => pq_testnet_params(),
            Self::Testnet3 => pq_testnet3_params(),
        }
    }
}

/// Owner-selected Testnet rules: 10 BPS from genesis, ordinary 1000-DAA maturity,
/// the existing test emission, MuHash state and no inherited DNS seeds or premine.
pub fn pq_testnet_params() -> Params {
    pq_testnet_rules(PqProfile::Testnet2, super::genesis::pq_testnet_genesis())
}

/// Private QuHash instance. Shares only the reviewed timing, subsidy and mass rules.
pub fn pq_testnet3_params() -> Params {
    pq_testnet_rules(PqProfile::Testnet3, super::genesis::pq_testnet3_genesis())
}

#[cfg(feature = "quhash-test-fixture")]
const SHORT_QUHASH_PRUNING_DEPTH: u64 = 200;

/// Private, abbreviated proof/catch-up harness only. Ordinary node startup cannot select it.
#[cfg(feature = "quhash-test-fixture")]
pub fn pq_short_quhash_fixture_params() -> Params {
    let mut params = pq_testnet3_params();
    params.timestamp_deviation_tolerance = 16;
    params.difficulty_window_size = 32;
    params.min_difficulty_window_size = 16;
    params.pruning_proof_m = 16;
    params.blockrate = BlockrateParams {
        target_time_per_block: 100,
        ghostdag_k: 10,
        past_median_time_sample_rate: 1,
        difficulty_sample_rate: 1,
        max_block_parents: 10,
        mergeset_size_limit: 32,
        merge_depth: 64,
        finality_depth: 100,
        pruning_depth: SHORT_QUHASH_PRUNING_DEPTH,
        coinbase_maturity: 10,
    };
    params
}

fn pq_testnet_rules(profile: PqProfile, genesis: GenesisBlock) -> Params {
    let mut params = DEVNET_PARAMS;
    params.net = profile.network_id();
    params.genesis = genesis;
    params.pq_chain_id = Some(profile.chain_id());
    params.blockrate = BlockrateParams::new::<10>();
    params.pre_crescendo_target_time_per_block = TenBps::target_time_per_block();
    params.crescendo_activation = ForkActivation::always();
    params.mldsa_master_activation = ForkActivation::never();
    params.skip_proof_of_work = false;
    params.dns_seeders = &[];
    params
}

#[cfg(test)]
mod tests {

    #[test]
    fn no_network_selects_the_capped_schedule_yet() {
        for params in [
            MAINNET_PARAMS,
            TESTNET_PARAMS,
            DEVNET_PARAMS,
            SIMNET_PARAMS,
            pq_devnet_params(),
            pq_testnet_params(),
            pq_testnet3_params(),
        ] {
            assert_eq!(params.subsidy_schedule, SubsidySchedule::Inherited);
            assert_eq!(params.subsidy_schedule.max_supply(), crate::constants::MAX_SOMPI);
        }
        assert_eq!(SubsidySchedule::Capped69B.max_supply(), 6_900_000_000_000_000_000);
    }
    /// Override files reject unknown keys so a misspelled or obsolete field fails startup instead
    /// of being silently ignored (upstream 439bbf54, WP-05.BASELINE).
    #[test]
    fn override_params_reject_unknown_fields() {
        let valid = serde_json::to_string(&OverrideParams::from(DEVNET_PARAMS)).unwrap();
        serde_json::from_str::<OverrideParams>(&valid).expect("a full override file parses");
        serde_json::from_str::<OverrideParams>(r#"{"max_block_mass": 1000}"#).expect("a partial override file parses");

        let err = serde_json::from_str::<OverrideParams>(r#"{"max_blok_mass": 1000}"#).unwrap_err();
        assert!(err.to_string().contains("unknown field `max_blok_mass`"), "{err}");

        let mut blockrate = serde_json::to_value(OverrideParams::from(DEVNET_PARAMS)).unwrap();
        blockrate["blockrate"]["ghostdag_kk"] = serde_json::json!(18);
        let err = serde_json::from_value::<OverrideParams>(blockrate).unwrap_err();
        assert!(err.to_string().contains("unknown field `ghostdag_kk`"), "{err}");
    }

    use super::*;

    #[test]
    fn known_pq_profiles_resolve_exactly_without_legacy_category_fallback() {
        for profile in [PqProfile::Devnet1, PqProfile::Testnet2] {
            let params = profile.params();
            params.validate_muhash_profile().unwrap();
            assert_eq!(PqProfile::from_chain_id(&params.pq_chain_id.unwrap()), Some(profile));
            assert_eq!(PqProfile::from_network_id(params.net), Some(profile));
            assert_eq!(PqProfile::from_prefix(params.prefix()), Some(profile));
            assert_eq!(params.net, profile.network_id());
            assert_eq!(params.prefix(), profile.prefix());
            assert_eq!(params.target_time_per_block(), 100);
            assert_eq!(params.coinbase_maturity(), if profile == PqProfile::Devnet1 { 10 } else { 1000 });
            assert!(!params.skip_proof_of_work && params.dns_seeders.is_empty());
            assert!(!params.mldsa_master_enabled(u64::MAX));
        }
        assert_eq!(Params::from(NetworkType::Devnet).pq_chain_id, None);
        assert_eq!(PqProfile::from_chain_id(&[0x42; 32]), None);
        for retired in [
            "22a8d0aeffa5030e8120b13e0acfd9eeed8b9496c91d6451eedf4085e66c5b21",
            "72be3bf4d64e0f902b93f8d5e42dbf2583147b0e2e2a82fa0a1a02d5d2b99166",
        ] {
            let chain = retired.parse::<kaspa_hashes::Hash>().unwrap().as_bytes();
            assert_eq!(PqProfile::from_chain_id(&chain), None);
        }
        assert_eq!(PqProfile::from_network_id(NetworkId::with_suffix(NetworkType::Devnet, 32)), None);
        assert_eq!(Params::from(NetworkId::with_suffix(NetworkType::Testnet, 1)).pq_chain_id, None);
        assert_eq!(Params::from(NetworkId::with_suffix(NetworkType::Devnet, 32)).pq_chain_id, None);
        assert_eq!(PqProfile::from_network_id(NetworkId::with_suffix(NetworkType::Devnet, 33)), None);
        assert_eq!(PqProfile::from_network_id(NetworkId::with_suffix(NetworkType::Testnet, 1)), None);
        assert_eq!(PqProfile::from_prefix(Prefix::Testnet), None);
        let public = pq_testnet_params();
        assert!(!PqProfile::Devnet1.is_public());
        assert!(PqProfile::Testnet2.is_public());
        assert_eq!(Params::from(public.net).genesis.hash, public.genesis.hash);
        assert_eq!(Prefix::from(public.net), Prefix::PqTestnet);
        assert_eq!(public.deflationary_phase_daa_score, DEVNET_PARAMS.deflationary_phase_daa_score);
        assert_eq!(public.pre_deflationary_phase_base_subsidy, DEVNET_PARAMS.pre_deflationary_phase_base_subsidy);
        assert_eq!(Params::from(NetworkType::Testnet).pq_chain_id, None);
        assert_eq!(serde_json::from_str::<NetworkId>("\"testnet-2\"").unwrap(), public.net);
    }

    #[test]
    fn pq_profiles_reject_crossed_or_missing_identity_before_selection() {
        assert_eq!(DEVNET_PARAMS.pq_payment_context().unwrap(), None);
        for selected in PqProfile::ALL {
            let params = selected.params();
            let context = params.pq_payment_context().unwrap().unwrap();
            assert_eq!(context.chain_id(), selected.chain_id());
            assert_eq!(context.suite(), selected.payment_suite());
            for invalid in [None, Some([0; 32]), Some([0xa5; 32])] {
                assert!(Params { pq_chain_id: invalid, ..params.clone() }.pq_payment_context().is_err());
            }
            let mut changed = params.clone();
            changed.genesis.bits ^= 1;
            assert!(changed.pq_payment_context().is_err());
            for other in PqProfile::ALL.into_iter().filter(|other| *other != selected) {
                assert_ne!(selected.name(), other.name());
                assert_ne!(selected.prefix(), other.prefix());
                assert_ne!(selected.network_id(), other.network_id());
                assert_ne!(params.genesis.hash, other.params().genesis.hash);
                assert!(Params { net: other.network_id(), ..params.clone() }.pq_payment_context().is_err());
                assert!(Params { genesis: other.params().genesis, ..params.clone() }.pq_payment_context().is_err());
            }
        }
        let params = pq_testnet3_params();
        assert_eq!(params.pq_payment_context().unwrap().unwrap().suite(), PaymentSuite::Mldsa87);
        assert!(params.uses_quhash());
        assert_eq!(Params::from(params.net).genesis, params.genesis);
        assert_eq!(Prefix::from(params.net), Prefix::PqTestnet3);
        assert_eq!(params.net.to_string(), "testnet-3");
        assert!(params.validate_muhash_profile().is_err());
        assert!(PqProfile::from_prefix(params.prefix()).is_none());
        assert!(PqProfile::from_network_id(params.net).is_none());
        assert!(PqProfile::from_chain_id(&params.pq_chain_id.unwrap()).is_none());
        for alias in ["testnet-3", "testnet-03", "testnet-+3", "Testnet-3", "testnet-3-extra"] {
            assert!(alias.parse::<NetworkId>().is_err());
        }
        assert!(PqProfile::from_network_id(NetworkId::with_suffix(NetworkType::Testnet, 4)).is_none());
        assert_eq!((params.default_p2p_port(), params.default_rpc_port()), (26413, 26213));
        assert_eq!((params.net.default_borsh_rpc_port(), params.net.default_json_rpc_port()), (27213, 28213));
    }

    #[test]
    fn pq_network_name_binds_chain_id_and_genesis() {
        let params = pq_devnet_params();
        let expected = format!(
            "qaspa-pq-v2-{}-{}",
            kaspa_hashes::Hash::from_bytes(super::super::genesis::PQ_DEVNET_CHAIN_ID),
            params.genesis.hash
        );

        assert_eq!(params.network_name(), expected);
        assert_ne!(params.network_name(), expected.replacen("qaspa-pq-v2-", "qaspa-pq-v1-", 1));
        assert_eq!(params.prefix(), Prefix::PqDevnet);
        assert_ne!(params.network_name(), DEVNET_PARAMS.network_name());

        let mut other_chain = params.clone();
        let mut chain_id = super::super::genesis::PQ_DEVNET_CHAIN_ID;
        chain_id[0] ^= 1;
        other_chain.pq_chain_id = Some(chain_id);
        assert_ne!(params.network_name(), other_chain.network_name());

        let mut other_genesis = params.clone();
        other_genesis.genesis.hash = kaspa_hashes::Hash::from_bytes([0xA5; 32]);
        assert_ne!(params.network_name(), other_genesis.network_name());
    }

    #[test]
    fn mldsa_master_activation_evaluation() {
        let mut params = MAINNET_PARAMS;
        params.mldsa_master_activation = ForkActivation::new(100);

        assert!(!params.mldsa_master_enabled(0));
        assert!(!params.mldsa_master_enabled(99));
        assert!(params.mldsa_master_enabled(100));
        assert!(params.mldsa_master_enabled(150));

        params.mldsa_master_activation = ForkActivation::always();
        assert!(params.mldsa_master_enabled(0));

        params.mldsa_master_activation = ForkActivation::never();
        assert!(!params.mldsa_master_enabled(u64::MAX));
    }

    #[test]
    fn override_params_respects_mldsa_activation() {
        let params = MAINNET_PARAMS;
        let overrides =
            OverrideParams { mldsa_master_activation: Some(ForkActivation::new(500)), ..OverrideParams::from(params.clone()) };
        let overridden = params.override_params(overrides);

        assert!(!overridden.mldsa_master_enabled(0));
        assert!(!overridden.mldsa_master_enabled(499));
        assert!(overridden.mldsa_master_enabled(500));
    }
}
