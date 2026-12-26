use kaspa_consensus_core::network::NetworkId;
use kaspa_core::{core::Core, signals::Shutdown, task::runtime::AsyncRuntime};
use kaspa_database::utils::get_kaspa_tempdir;
use kaspa_grpc_client::GrpcClient;
use kaspa_grpc_server::service::GrpcService;
use kaspa_notify::subscription::context::SubscriptionContext;
use kaspa_rpc_core::notify::mode::NotificationMode;
use kaspa_rpc_service::service::RpcCoreService;
use kaspa_utils::triggers::Listener;
use kaspa_wrpc_server::address::WrpcNetAddress;
use kaspad_lib::{args::Args, daemon::create_core_with_runtime};
use parking_lot::{Mutex, RwLock};
use std::{
    collections::HashSet,
    net::TcpListener,
    ops::Deref,
    sync::{Arc, LazyLock},
    time::Duration,
};
use tempfile::TempDir;

use kaspa_grpc_client::ClientPool;

// Daemons may allocate their listeners before any of them starts. Keep automatic
// allocations unique for the lifetime of this test process, including reopens.
static DAEMON_TEST_PORTS: LazyLock<Mutex<HashSet<u16>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

// Own the directory before core construction too: an initialization panic must
// not delete the persisted database that the test was trying to reopen.
struct DaemonDirectory(Option<TempDir>);

impl Drop for DaemonDirectory {
    fn drop(&mut self) {
        if std::thread::panicking()
            && let Some(directory) = self.0.take()
        {
            eprintln!("preserved failed daemon test data at {}", directory.keep().display());
        }
    }
}

pub struct ClientManager {
    pub args: RwLock<Args>,

    /// Type and suffix of the daemon network
    pub network: NetworkId,

    /// Clients subscription context
    pub context: SubscriptionContext,

    // Daemon ports
    pub rpc_port: u16,
    pub p2p_port: u16,
}

impl ClientManager {
    pub fn new(args: Args) -> Self {
        let network = args.network();
        let context = SubscriptionContext::with_options(None);
        let rpc_port = args.rpclisten.unwrap().normalize(0).port;
        let p2p_port = args.listen.unwrap().normalize(0).port;
        let args = RwLock::new(args);
        Self { args, network, context, rpc_port, p2p_port }
    }

    pub async fn new_client(&self) -> GrpcClient {
        self.try_new_client().await.unwrap()
    }

    async fn try_new_client(&self) -> kaspa_grpc_client::error::Result<GrpcClient> {
        GrpcClient::connect_with_args(
            NotificationMode::Direct,
            format!("grpc://127.0.0.1:{}", self.rpc_port),
            Some(self.context.clone()),
            false,
            None,
            false,
            Some(500_000),
            Default::default(),
        )
        .await
    }

    pub async fn new_clients(&self, count: usize) -> Vec<GrpcClient> {
        let mut clients = Vec::with_capacity(count);
        for _ in 0..count {
            clients.push(self.new_client().await);
        }
        clients
    }

    pub async fn new_multi_listener_client(&self) -> GrpcClient {
        let url = format!("grpc://127.0.0.1:{}", self.rpc_port);
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);

        loop {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() {
                panic!("Timed out connecting to gRPC server at {url} within 10 seconds");
            }
            let attempt_timeout = remaining.min(Duration::from_secs(1));
            let last_error = match tokio::time::timeout(
                attempt_timeout,
                GrpcClient::connect_with_args(
                    NotificationMode::MultiListeners,
                    url.clone(),
                    Some(self.context.clone()),
                    true,
                    None,
                    false,
                    Some(500_000),
                    Default::default(),
                ),
            )
            .await
            {
                Ok(Ok(client)) => return client,
                Ok(Err(error)) => error.to_string(),
                Err(_) => "connection attempt timed out".to_string(),
            };

            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() {
                panic!("Failed to connect to gRPC server at {url} within 10 seconds: {last_error}");
            }
            tokio::time::sleep(Duration::from_millis(25).min(remaining)).await;
        }
    }

    pub async fn new_client_pool<T: Send + 'static>(&self, pool_size: usize, distribution_channel_capacity: usize) -> ClientPool<T> {
        let mut clients = Vec::with_capacity(pool_size);
        for _ in 0..pool_size {
            clients.push(Arc::new(self.new_client().await));
        }
        ClientPool::new(clients, distribution_channel_capacity)
    }
}

pub struct Daemon {
    client_manager: Arc<ClientManager>,

    pub core: Arc<Core>,
    grpc_server_started: Listener,
    shutdown_requested: Listener,
    rpc_core_service: Arc<RpcCoreService>,
    workers: Option<Vec<std::thread::JoinHandle<()>>>,

    appdir_tempdir: Option<DaemonDirectory>,
}

impl Daemon {
    /// Allocate a unique local port for test daemons, avoiding collisions when
    /// several nodes start in parallel during integration runs.
    fn next_port() -> u16 {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("unable to allocate an ephemeral local port for daemon tests");
        listener.local_addr().expect("unable to resolve ephemeral local port").port()
    }

    pub fn fill_args_with_random_ports(args: &mut Args) {
        let explicit_port = |address: &Option<WrpcNetAddress>| match address.as_ref() {
            Some(WrpcNetAddress::Custom(addr)) if !addr.port_not_specified() => Some(addr.normalize(0).port),
            _ => None,
        };
        let rpc_json_port = explicit_port(&args.rpclisten_json);
        let rpc_borsh_port = explicit_port(&args.rpclisten_borsh);
        let mut ports = DAEMON_TEST_PORTS.lock();
        // Preserve caller-selected WRPC ports and exclude them from automatic allocation.
        ports.extend([rpc_json_port, rpc_borsh_port].into_iter().flatten());
        let mut next_unique = || loop {
            let p = Daemon::next_port();
            if ports.insert(p) {
                break p;
            }
        };

        // Always allocate fresh ports for integration tests. `Args::default()` comes with
        // fixed listen ports which collide when multiple daemons are started in parallel.
        let rpc_port = next_unique();
        let p2p_port = next_unique();
        let rpc_json_port = rpc_json_port.unwrap_or_else(&mut next_unique);
        let rpc_borsh_port = rpc_borsh_port.unwrap_or_else(&mut next_unique);

        args.rpclisten = Some(format!("127.0.0.1:{rpc_port}").try_into().unwrap());
        args.listen = Some(format!("127.0.0.1:{p2p_port}").try_into().unwrap());
        args.rpclisten_json = Some(format!("127.0.0.1:{rpc_json_port}").parse().unwrap());
        args.rpclisten_borsh = Some(format!("127.0.0.1:{rpc_borsh_port}").parse().unwrap());
    }

    pub fn new_random(fd_total_budget: i32) -> Daemon {
        // UPnP registration might take some time and is not needed for usual daemon tests
        let args = Args { devnet: true, disable_upnp: true, ..Default::default() };
        Self::new_random_with_args(args, fd_total_budget)
    }

    pub fn new_random_with_args(args: Args, fd_total_budget: i32) -> Daemon {
        Self::new_random_with_prepared_directory(args, fd_total_budget, |_| {})
    }

    /// Prepare a fresh owned test directory before opening any database handles.
    /// The existing panic guard preserves a failed restore for diagnosis.
    pub fn new_random_with_prepared_directory(mut args: Args, fd_total_budget: i32, prepare: impl FnOnce(&std::path::Path)) -> Daemon {
        Self::fill_args_with_random_ports(&mut args);
        let client_manager = Arc::new(ClientManager::new(args));
        let directory = DaemonDirectory(Some(get_kaspa_tempdir().expect("failed to create test directory")));
        prepare(directory.0.as_ref().unwrap().path());
        Self::with_directory(client_manager, directory, fd_total_budget)
    }

    pub fn with_manager(client_manager: Arc<ClientManager>, fd_total_budget: i32) -> Daemon {
        Self::with_directory(
            client_manager,
            DaemonDirectory(Some(get_kaspa_tempdir().expect("failed to create test directory"))),
            fd_total_budget,
        )
    }

    fn with_directory(client_manager: Arc<ClientManager>, appdir_tempdir: DaemonDirectory, fd_total_budget: i32) -> Daemon {
        client_manager.args.write().appdir = Some(appdir_tempdir.0.as_ref().unwrap().path().to_str().unwrap().to_owned());
        let (core, _) = create_core_with_runtime(&Default::default(), &client_manager.args.read(), fd_total_budget);
        let async_service = &Arc::downcast::<AsyncRuntime>(core.find(AsyncRuntime::IDENT).unwrap().into_any_arc()).unwrap();
        let rpc_core_service =
            &Arc::downcast::<RpcCoreService>(async_service.find(RpcCoreService::IDENT).unwrap().into_any_arc()).unwrap();
        let shutdown_requested = rpc_core_service.core_shutdown_request_listener();
        let grpc_server = &Arc::downcast::<GrpcService>(async_service.find(GrpcService::IDENT).unwrap().into_any_arc()).unwrap();
        let grpc_server_started = grpc_server.started();
        Daemon {
            client_manager,
            core,
            grpc_server_started,
            shutdown_requested,
            rpc_core_service: rpc_core_service.clone(),
            workers: None,
            appdir_tempdir: Some(appdir_tempdir),
        }
    }

    pub fn client_manager(&self) -> Arc<ClientManager> {
        self.client_manager.clone()
    }

    pub fn grpc_server_started(&self) -> Listener {
        self.grpc_server_started.clone()
    }

    pub fn shutdown_requested(&self) -> Listener {
        self.shutdown_requested.clone()
    }

    pub fn rpc_core_service(&self) -> Arc<RpcCoreService> {
        self.rpc_core_service.clone()
    }

    pub fn run(&mut self) {
        self.workers = Some(self.core.start());
    }

    pub fn join(&mut self) {
        if let Some(workers) = self.workers.take() {
            self.core.join(workers);
        }
    }

    pub async fn start(&mut self) -> GrpcClient {
        self.run();
        let mut last_error = None;
        tokio::time::timeout(Duration::from_secs(10), async {
            self.grpc_server_started.clone().await;
            // The service signal precedes the spawned listener's socket bind. A
            // successful RPC handshake, rather than elapsed time, establishes readiness.
            loop {
                match self.try_new_client().await {
                    Ok(client) => break client,
                    Err(error) => last_error = Some(error),
                }
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("daemon {} RPC startup timed out on port {}: {last_error:?}", self.network, self.rpc_port))
    }

    /// Stop and release the old core before reopening its existing data directory.
    /// Disconnect clients first; call `start` on the returned daemon to resume it.
    pub fn reopen(mut self, fd_total_budget: i32) -> Daemon {
        self.shutdown();
        let client_manager = self.client_manager.clone();
        let appdir_tempdir = self.appdir_tempdir.take().unwrap();
        drop(self);
        Self::with_directory(client_manager, appdir_tempdir, fd_total_budget)
    }

    /// Release the daemon and its DB handles before inspecting the retained
    /// directory. Keep the existing failure-preservation and TempDir ownership.
    pub fn with_stopped_directory<R>(mut self, inspect: impl FnOnce(&std::path::Path) -> R) -> R {
        self.shutdown();
        let directory = self.appdir_tempdir.take().unwrap();
        drop(self);
        inspect(directory.0.as_ref().unwrap().path())
    }

    pub fn shutdown(&mut self) {
        self.core.shutdown();
        self.join();
    }
}

impl Deref for Daemon {
    type Target = ClientManager;

    fn deref(&self) -> &Self::Target {
        &self.client_manager
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        self.shutdown()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_ports_are_distinct_across_unstarted_daemons() {
        let mut seen = HashSet::new();
        for _ in 0..128 {
            let mut args = Args { rpclisten_json: None, rpclisten_borsh: None, ..Default::default() };
            Daemon::fill_args_with_random_ports(&mut args);
            let wrpc_ports = [&args.rpclisten_json, &args.rpclisten_borsh].map(|address| match address.as_ref().unwrap() {
                WrpcNetAddress::Custom(addr) => addr.normalize(0).port,
                _ => panic!("expected an explicit WRPC listener"),
            });
            let rpc = args.rpclisten.unwrap().normalize(0).port;
            let p2p = args.listen.unwrap().normalize(0).port;
            for port in [rpc, p2p, wrpc_ports[0], wrpc_ports[1]] {
                assert!(seen.insert(port), "duplicate port {port} before daemon startup");
                assert!(DAEMON_TEST_PORTS.lock().contains(&port));
            }
        }
    }

    #[test]
    fn directory_cleanup_preserves_failure() {
        let parent = tempfile::tempdir().unwrap();
        let directory = tempfile::tempdir_in(parent.path()).unwrap();
        let path = directory.path().to_owned();
        std::fs::write(path.join("existing-data"), b"persisted checkpoint").unwrap();
        let failed = std::panic::catch_unwind(|| {
            let _directory = DaemonDirectory(Some(directory));
            panic!("injected core initialization failure");
        });
        assert!(failed.is_err());
        assert_eq!(std::fs::read(path.join("existing-data")).unwrap(), b"persisted checkpoint");

        let directory = tempfile::tempdir_in(parent.path()).unwrap();
        let path = directory.path().to_owned();
        drop(DaemonDirectory(Some(directory)));
        assert!(!path.exists(), "successful cleanup must still remove disposable data");
    }
}
