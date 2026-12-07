use std::sync::Arc;

use kaspa_core::signals::Shutdown;
use kaspa_utils::fd_budget;
use kaspad_lib::{args as kaspad_args, daemon as kaspad_daemon};

pub(crate) struct InProcessNode {
    core: Arc<kaspa_core::core::Core>,
    workers: Vec<std::thread::JoinHandle<()>>,
}

impl InProcessNode {
    pub(crate) fn start_from_args(args: kaspad_args::Args) -> Result<Self, anyhow::Error> {
        let _ = fd_budget::try_set_fd_limit(kaspad_daemon::DESIRED_DAEMON_SOFT_FD_LIMIT);

        let runtime = kaspad_daemon::Runtime::from_args(&args);
        let fd_total_budget = calculate_fd_total_budget(
            fd_budget::limit(),
            args.rpc_max_clients,
            args.inbound_limit,
            args.outbound_target,
        )?;
        let (core, _) = kaspad_daemon::create_core_with_runtime(&runtime, &args, fd_total_budget);
        let workers = core.start();
        Ok(Self { core, workers })
    }

    fn shutdown(self) {
        self.core.shutdown();
        self.core.join(self.workers);
    }
}

pub(crate) async fn shutdown_inprocess(node: InProcessNode) {
    let _ = tokio::task::spawn_blocking(move || node.shutdown()).await;
}
fn calculate_fd_total_budget(
    fd_limit: i32,
    rpc_max_clients: usize,
    inbound_limit: usize,
    outbound_target: usize,
) -> Result<i32, anyhow::Error> {
    let rpc_max_clients = i32::try_from(rpc_max_clients)
        .map_err(|_| anyhow::anyhow!("rpc_max_clients exceeds the supported file-descriptor budget range"))?;
    let inbound_limit = i32::try_from(inbound_limit)
        .map_err(|_| anyhow::anyhow!("inbound_limit exceeds the supported file-descriptor budget range"))?;
    let outbound_target = i32::try_from(outbound_target)
        .map_err(|_| anyhow::anyhow!("outbound_target exceeds the supported file-descriptor budget range"))?;

    let budget = fd_limit
        .checked_sub(rpc_max_clients)
        .and_then(|remaining| remaining.checked_sub(inbound_limit))
        .and_then(|remaining| remaining.checked_sub(outbound_target))
        .ok_or_else(|| anyhow::anyhow!("file-descriptor reservations overflow the available limit"))?;
    if budget <= 0 {
        return Err(anyhow::anyhow!(
            "file-descriptor reservations leave no budget for the in-process node (limit={fd_limit}, rpc={rpc_max_clients}, inbound={inbound_limit}, outbound={outbound_target})"
        ));
    }
    Ok(budget)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fd_budget_checks_conversions_and_reservations_before_node_start() {
        assert_eq!(calculate_fd_total_budget(1024, 128, 128, 8).unwrap(), 760);
        assert!(calculate_fd_total_budget(100, 50, 50, 1).is_err());
        assert!(calculate_fd_total_budget(100, 50, 50, 0).is_err());
        assert!(calculate_fd_total_budget(100, usize::MAX, 0, 0).is_err());
    }
}
