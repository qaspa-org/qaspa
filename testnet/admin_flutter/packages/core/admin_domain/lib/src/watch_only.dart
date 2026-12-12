/// The admin only observes the network by default: no create/start/stop/restart/delete of nodes or miners.
/// A local devnet may opt in with `--dart-define=ADMIN_ALLOW_MUTATIONS=true` (the controller also needs
/// ALLOW_MUTATIONS=true).
const bool kAdminWatchOnly = !bool.fromEnvironment('ADMIN_ALLOW_MUTATIONS');
