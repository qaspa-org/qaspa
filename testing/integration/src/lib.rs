#[cfg(feature = "heap")]
#[global_allocator]
#[cfg(not(feature = "heap"))]
static ALLOC: dhat::Alloc = dhat::Alloc;

pub mod common;
pub mod tasks;

#[cfg(test)]
pub mod consensus_integration_tests;

#[cfg(test)]
pub mod consensus_pipeline_tests;

#[cfg(test)]
pub mod daemon_integration_tests;

#[cfg(test)]
#[cfg(feature = "devnet-prealloc")]
pub mod mempool_benchmarks;

#[cfg(test)]
#[cfg(feature = "devnet-prealloc")]
pub mod subscribe_benchmarks;

#[cfg(test)]
#[cfg(feature = "devnet-prealloc")]
pub mod rpc_perf_benchmarks;

#[cfg(test)]
pub mod rpc_tests;

#[cfg(test)]
pub mod tx_relay_tests;

#[cfg(test)]
pub mod stealth_flow;

#[cfg(test)]
pub mod mldsa_master;

#[cfg(test)]
pub mod airgap_mldsa;

#[cfg(test)]
pub mod mldsa_transactions_e2e;

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
#[path = "../../fixtures/pq_profile.rs"]
mod profile_evidence;

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
mod pq_payment_tests;

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
mod pq_identity_tests;

#[cfg(all(test, target_os = "linux", target_arch = "x86_64"))]
mod pq_recovery_tests;
