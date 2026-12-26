use super::rpc_core_mock::RpcCoreMock;
use crate::{adaptor::Adaptor, manager::Manager};
use kaspa_consensus_core::config::{Config, params::MAINNET_PARAMS};
use kaspa_core::info;
use kaspa_grpc_client::GrpcClient;
use kaspa_notify::scope::{NewBlockTemplateScope, Scope, StealthUtxosChangedScope, UtxosChangedScope};
use kaspa_rpc_core::{RpcError, api::rpc::RpcApi};
use kaspa_utils::networking::{ContextualNetAddress, NetAddress};
use std::sync::Arc;

#[tokio::test]
async fn test_client_server_sanity_check() {
    kaspa_core::log::try_init_logger("info, kaspa_grpc_core=trace, kaspa_grpc_server=trace, kaspa_grpc_client=trace");

    // Create and start a fake core service
    let rpc_core_service = Arc::new(RpcCoreMock::new());
    rpc_core_service.start();

    // Create and start the server
    let server = create_server(rpc_core_service.clone());
    assert!(!server.has_connections(), "server should have no client when just started");

    let url = format!("grpc://localhost:{}", server.serve_address().port);
    let client = GrpcClient::connect_with_response_limit(url.clone(), 1024 * 1024).await.unwrap();
    assert_eq!(server.active_connections().len(), 1, "the client failed to connect to the server");
    assert!(client.handle_message_id() && client.handle_stop_notify(), "the client failed to collect server features");

    // The mock sends a normal GetInfo response. A tiny budget must reject it during connect.
    let rejected = GrpcClient::connect_with_response_limit(url, 1).await;
    assert!(matches!(
        rejected,
        Err(kaspa_grpc_client::error::Error::TonicStatus(status)) if status.code() == tonic::Code::OutOfRange
    ));

    // Stop the fake service
    rpc_core_service.join().await;

    // Stop the server
    assert!(server.stop().await.is_ok(), "error stopping the server");

    assert!(client.disconnect().await.is_ok(), "client failed to disconnect");
    drop(client);

    drop(server);
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
}

#[tokio::test]
async fn test_client_server_connections() {
    enum ClosingEnd {
        Client,
        Server,
    }

    struct Test {
        name: &'static str,
        ends: Vec<ClosingEnd>,
        terminate_clients: bool,
    }

    impl Test {
        async fn execute(&self) {
            info!("=================================================================================");
            info!("{}", self.name);

            // Create and start a fake core service
            let rpc_core_service = Arc::new(RpcCoreMock::new());
            rpc_core_service.start();

            // Create and start the server
            let server = create_server(rpc_core_service.clone());
            assert!(!server.has_connections(), "server should have no client when just started");

            // Create clients
            let mut clients = Vec::with_capacity(self.ends.len());
            for _ in 0..self.ends.len() {
                clients.push(create_client(server.serve_address()).await);
            }
            assert_eq!(server.active_connections().len(), self.ends.len(), "one or more clients failed to connect to the server");

            // Disconnect clients
            let mut clients_left: usize = self.ends.len();
            for (i, closing) in self.ends.iter().enumerate() {
                match *closing {
                    ClosingEnd::Client => {
                        assert!(clients[i].disconnect().await.is_ok(), "client {} failed to disconnect", i);
                        clients_left -= 1;
                    }
                    ClosingEnd::Server => {}
                }
            }
            if clients_left < self.ends.len() {
                tokio::time::sleep(std::time::Duration::from_millis(25)).await;
                assert_eq!(
                    server.active_connections().len(),
                    clients_left,
                    "server should have {} client(s) left connected",
                    clients_left
                );
            }

            // Terminate connections server-side
            if self.terminate_clients {
                server.terminate_all_connections().await;
                tokio::time::sleep(std::time::Duration::from_millis(25)).await;
                for (i, client) in clients.iter().enumerate() {
                    assert!(!client.is_connected(), "server failed to disconnect client {}", i);
                }
                assert!(!server.has_connections(), "server should have no more clients");
            }

            // Stop the fake service
            rpc_core_service.join().await;

            // Stop the server
            assert!(server.stop().await.is_ok(), "error stopping the server");

            // Check final state
            if !self.terminate_clients {
                tokio::time::sleep(std::time::Duration::from_millis(25)).await;
                for (i, client) in clients.iter().enumerate() {
                    assert!(!client.is_connected(), "server failed to disconnect client {}", i);
                }
                assert!(!server.has_connections(), "server should have no more clients");
            }

            // Terminate the server
            drop(server);
            tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        }
    }

    let tests = vec![
        Test {
            name: "3 clients connecting and disconnecting themselves",
            ends: vec![ClosingEnd::Client, ClosingEnd::Client, ClosingEnd::Client],
            terminate_clients: false,
        },
        Test {
            name: "3 clients connecting and server disconnecting them",
            ends: vec![ClosingEnd::Server, ClosingEnd::Server, ClosingEnd::Server],
            terminate_clients: true,
        },
        Test {
            name: "3 clients connecting, 1 disconnecting itself, server shutting down",
            ends: vec![ClosingEnd::Client, ClosingEnd::Server, ClosingEnd::Client],
            terminate_clients: false,
        },
    ];

    kaspa_core::log::try_init_logger("info, kaspa_grpc_core=trace, kaspa_grpc_server=trace, kaspa_grpc_client=trace");
    for test in tests {
        test.execute().await;
    }

    // Wait for server termination (just for logging properly)
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
}

#[tokio::test]
async fn test_client_server_notifications() {
    kaspa_core::log::try_init_logger("info, kaspa_grpc_core=trace, kaspa_grpc_server=trace, kaspa_grpc_client=trace");

    // Create and start a fake core service
    let rpc_core_service = Arc::new(RpcCoreMock::new());
    rpc_core_service.start();

    // Create and start the server
    let server = create_server(rpc_core_service.clone());

    // Connect 2 clients
    let client1 = create_client(server.serve_address()).await;
    let client2 = create_client(server.serve_address()).await;

    // Subscribe both clients to NewBlockTemplate notifications
    assert!(client1.start_notify(0, Scope::NewBlockTemplate(NewBlockTemplateScope::default())).await.is_ok());
    assert!(client2.start_notify(0, Scope::NewBlockTemplate(NewBlockTemplateScope::default())).await.is_ok());

    // Let core send a notification
    assert!(rpc_core_service.notify_new_block_template().is_ok());
    rpc_core_service.notify_complete().await;

    // Make sure each client receives the notification
    assert!(client1.notification_channel_receiver().recv().await.is_ok());
    assert!(client2.notification_channel_receiver().recv().await.is_ok());

    // Disconnect the first client but keep the other
    assert!(client1.disconnect().await.is_ok(), "client failed to disconnect");
    drop(client1);

    // Stop the fake service
    rpc_core_service.join().await;

    // Stop the server
    assert!(server.stop().await.is_ok(), "error stopping the server");
    drop(server);
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
}

#[tokio::test]
async fn test_utxo_subscription_policy() {
    for unsafe_rpc in [false, true] {
        let core_service = Arc::new(RpcCoreMock::new());
        core_service.start();
        let config = Config { unsafe_rpc, ..Config::new(MAINNET_PARAMS) };
        let server = create_server_with_config(core_service.clone(), &config);
        let client = create_client(server.serve_address()).await;
        let all = Scope::from(UtxosChangedScope::default());

        // An ordinary address remains subscribable in either mode.
        let address = "kaspa:qp0l70zd5x85ttwd6jv7g3s3a8llzj96d8dncn4zmhv4tlzx5k2jyqh70xmfj".try_into().unwrap();
        client.start_notify(0, UtxosChangedScope::new(vec![address]).into()).await.unwrap();

        // The gRPC client's stealth fallback (also used by the wRPC proxy) is subject to the same policy.
        let stealth_fallback = StealthUtxosChangedScope::new(vec![16]).into();
        for scope in [all.clone(), stealth_fallback] {
            let result = client.start_notify(0, scope).await;
            if unsafe_rpc {
                result.unwrap();
            } else {
                assert_eq!(result.unwrap_err().to_string(), RpcError::UnavailableInSafeMode.to_string());
            }
        }
        // An empty address list is also the existing way to clear a targeted subscription.
        client.stop_notify(0, all).await.unwrap();

        core_service.join().await;
        server.stop().await.unwrap();
        client.disconnect().await.unwrap();
    }
}

fn create_server(core_service: Arc<RpcCoreMock>) -> Arc<Adaptor> {
    create_server_with_config(core_service, &Config::new(MAINNET_PARAMS))
}

fn create_server_with_config(core_service: Arc<RpcCoreMock>, config: &Config) -> Arc<Adaptor> {
    let manager = Manager::new(128);
    Adaptor::server(
        get_free_net_address(),
        config,
        manager,
        core_service.clone(),
        core_service.core_notifier(),
        core_service.subscription_context(),
        3,
        Default::default(),
    )
}

async fn create_client(server_address: NetAddress) -> GrpcClient {
    let server_url = format!("grpc://localhost:{}", server_address.port);
    GrpcClient::connect(server_url).await.unwrap()
}

fn get_free_net_address() -> NetAddress {
    let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = socket.local_addr().unwrap().port();
    drop(socket);
    ContextualNetAddress::unspecified().normalize(port)
}
