// Loopback-only transport fixture. The checked-in private key is deliberately
// public test material; never use these certificates outside this test.
use futures::{Stream, StreamExt};
use kaspa_grpc_core::protowire::{
    KaspadRequest, KaspadResponse,
    rpc_client::RpcClient,
    rpc_server::{Rpc, RpcServer},
};
use std::{net::Ipv4Addr, pin::Pin, time::Duration};
use tokio::{net::TcpListener, sync::oneshot};
use tonic::{
    Request, Response, Status, Streaming,
    transport::{Certificate, ClientTlsConfig, Endpoint, Identity, Server, ServerTlsConfig},
};

const CA: &str = include_str!("fixtures/tls-ca.pem");
const CERT: &str = include_str!("fixtures/tls-server.pem");
const KEY: &str = include_str!("fixtures/tls-test-only-key.pem");

struct Echo;

#[tonic::async_trait]
impl Rpc for Echo {
    type MessageStreamStream = Pin<Box<dyn Stream<Item = Result<KaspadResponse, Status>> + Send + 'static>>;

    async fn message_stream(
        &self,
        request: Request<Streaming<KaspadRequest>>,
    ) -> Result<Response<Self::MessageStreamStream>, Status> {
        let stream = request.into_inner().map(|result| result.map(|request| KaspadResponse { id: request.id, payload: None }));
        Ok(Response::new(Box::pin(stream)))
    }
}

#[tokio::test]
async fn standalone_grpc_core_tls_roundtrip() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
    let address = listener.local_addr().unwrap();
    let incoming = async_stream::stream! {
        loop {
            yield listener.accept().await.map(|(socket, _)| socket);
        }
    };
    let (stop, stopped) = oneshot::channel::<()>();
    let server = tokio::spawn(async move {
        Server::builder()
            .tls_config(ServerTlsConfig::new().identity(Identity::from_pem(CERT, KEY)))
            .unwrap()
            .add_service(RpcServer::new(Echo))
            .serve_with_incoming_shutdown(incoming, async {
                let _ = stopped.await;
            })
            .await
            .unwrap();
    });

    let endpoint = Endpoint::from_shared(format!("https://{address}"))
        .unwrap()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(5));
    let tls = |domain: &'static str| ClientTlsConfig::new().ca_certificate(Certificate::from_pem(CA)).domain_name(domain);
    let rejected = endpoint.clone().tls_config(tls("wrong.invalid")).unwrap().connect().await;
    assert!(rejected.is_err(), "hostname mismatch must be rejected");

    // The public roots must not trust this private, loopback-only test CA.
    let rejected = endpoint
        .clone()
        .tls_config(ClientTlsConfig::new().with_webpki_roots().domain_name("localhost"))
        .unwrap()
        .connect()
        .await;
    assert!(rejected.is_err(), "a private CA must not be implicitly trusted");

    let malformed = Certificate::from_pem("-----BEGIN CERTIFICATE-----\nAA==\n-----END CERTIFICATE-----");
    let invalid_config = ClientTlsConfig::new().ca_certificate(malformed).domain_name("localhost");
    if let Ok(invalid_endpoint) = endpoint.clone().tls_config(invalid_config) {
        assert!(invalid_endpoint.connect().await.is_err(), "a malformed CA must not establish a connection");
    }

    // Independently reconnect after dropping the first stream and client.
    for id in [42, 43] {
        let channel = endpoint.clone().tls_config(tls("localhost")).unwrap().connect().await.unwrap();
        let mut client = RpcClient::new(channel);
        let request = KaspadRequest { id, payload: None };
        let mut response = client.message_stream(tokio_stream::iter([request])).await.unwrap().into_inner();
        assert_eq!(response.message().await.unwrap().unwrap().id, id);
        assert!(response.message().await.unwrap().is_none());
        drop(response);
        drop(client);
    }
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(5), server).await.unwrap().unwrap();
}
