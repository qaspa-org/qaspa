//! Local legacy-signature E2E fixture; not a production node executable.
use kaspa_alloc::init_allocator_with_default_settings;
use kaspa_core::signals::Signals;
use kaspa_utils::fd_budget;
use kaspad_lib::{
    args::parse_args,
    daemon::{DESIRED_DAEMON_SOFT_FD_LIMIT, create_core},
};
use std::sync::Arc;

fn main() {
    init_allocator_with_default_settings();
    let mut args = parse_args();

    // This fixture is deliberately limited to disposable, loopback-only simnet.
    assert!(args.simnet && !args.pq_devnet && !args.devnet && !args.testnet);
    assert!(args.appdir.is_some() && args.override_params_file.is_none());
    assert!(args.disable_dns_seeding && args.disable_upnp);
    assert!(args.listen.as_ref().is_some_and(|address| address.normalize(0).ip.is_loopback()));
    assert!(args.rpclisten.as_ref().is_some_and(|address| address.normalize(0).ip.is_loopback()));
    assert!(args.connect_peers.iter().chain(&args.add_peers).all(|address| address.normalize(0).ip.is_loopback()));
    assert!(args.externalip.is_none() && args.rpclisten_borsh.is_none() && args.rpclisten_json.is_none());

    // Explicitly configure only this child process; the normal kaspad binary
    // does not expose this setting through its CLI, config or environment.
    args.disable_stealth_policy_for_tests = true;
    let _ = fd_budget::try_set_fd_limit(DESIRED_DAEMON_SOFT_FD_LIMIT);
    let fd_total_budget = fd_budget::limit() - args.rpc_max_clients as i32 - args.inbound_limit as i32 - args.outbound_target as i32;
    let (core, _) = create_core(args, fd_total_budget);
    Arc::new(Signals::new(&core)).init();
    core.run();
}
