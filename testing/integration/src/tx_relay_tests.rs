//! Transaction relay against peers which speak the wire protocol directly.

use crate::common::{
    daemon::Daemon,
    utils::{fetch_spendable_utxos, generate_tx, required_fee},
};
use kaspa_addresses::{Address, Version as AddressVersion};
use kaspa_consensus::params::SIMNET_PARAMS;
use kaspa_consensus_core::tx::{Transaction, TransactionId};
use kaspa_p2p_lib::{
    convert::model::version::Version,
    make_message,
    pb::{
        InvTransactionsMessage, KaspadMessage, ReadyMessage, TransactionNotFoundMessage, VerackMessage, kaspad_message::Payload,
        p2p_client::P2pClient,
    },
};
use kaspa_rpc_core::api::rpc::RpcApi;
use kaspa_utils::networking::PeerId;
use kaspad_lib::args::Args;
use rand::thread_rng;
use std::time::Duration;
use tokio::sync::mpsc::Sender;
use tokio_stream::wrappers::ReceiverStream;
use tonic::Streaming;

/// The most transactions a node requests at once
const REQUEST_CHUNK_SIZE: usize = 250;

struct WirePeer {
    outgoing: Sender<KaspadMessage>,
    incoming: Streaming<KaspadMessage>,
}

impl WirePeer {
    /// Completes the handshake under a node ID derived from the one of the node
    async fn connect(node: &Daemon, id_mask: u8) -> Self {
        let mut client = P2pClient::connect(format!("http://127.0.0.1:{}", node.p2p_port)).await.unwrap();
        let (outgoing, receiver) = tokio::sync::mpsc::channel(1024);
        let incoming = client.message_stream(ReceiverStream::new(receiver)).await.unwrap().into_inner();
        let mut peer = Self { outgoing, incoming };
        let version = peer.wait_for(|payload| if let Payload::Version(version) = payload { Some(version) } else { None }).await;
        let mut id = version.id;
        id[15] ^= id_mask;
        let own = Version::new(None, PeerId::from_slice(&id).unwrap(), version.network, None, version.protocol_version);
        peer.send(make_message!(Payload::Version, own.into())).await;
        peer.send(make_message!(Payload::Verack, VerackMessage {})).await;
        peer.send(make_message!(Payload::Ready, ReadyMessage {})).await;
        peer.wait_for(|payload| matches!(payload, Payload::Ready(_)).then_some(())).await;
        peer
    }

    async fn send(&self, message: KaspadMessage) {
        self.outgoing.send(message).await.unwrap();
    }

    /// Skips messages until `select` returns a value
    async fn wait_for<T>(&mut self, select: impl Fn(Payload) -> Option<T>) -> T {
        tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                let message = self.incoming.message().await.unwrap().expect("the node closed the connection");
                if let Some(selected) = message.payload.and_then(&select) {
                    return selected;
                }
            }
        })
        .await
        .expect("the expected message did not arrive")
    }

    async fn requested_ids(&mut self) -> Vec<TransactionId> {
        self.wait_for(|payload| if let Payload::RequestTransactions(request) = payload { Some(request.ids) } else { None })
            .await
            .into_iter()
            .map(|id| id.try_into().unwrap())
            .collect()
    }
}

async fn funded_transaction(node: &Daemon, client: &kaspa_grpc_client::GrpcClient) -> Transaction {
    let (secret, public) = secp256k1::generate_keypair(&mut thread_rng());
    let address = Address::new(node.network.into(), AddressVersion::PubKey, &public.x_only_public_key().0.serialize());
    let maturity = SIMNET_PARAMS.coinbase_maturity();
    for _ in 0..maturity + 10 {
        let template = client.get_block_template(address.clone(), vec![]).await.unwrap();
        client.submit_block(template.block, false).await.unwrap();
    }
    let utxos = fetch_spendable_utxos(client, address.clone(), maturity, None).await;
    let amount = utxos[0].1.amount - required_fee(1, 1);
    generate_tx(secp256k1::Keypair::from_secret_key(secp256k1::SECP256K1, &secret), &utxos[..1], amount, 1, &address)
}

/// A peer which leaves while the node waits for its second chunk must not suppress the announcement of the first
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn accepted_transaction_is_announced_when_the_next_chunk_fails() {
    kaspa_core::log::try_init_logger("warn");
    let args = Args {
        simnet: true,
        unsafe_rpc: true,
        enable_unsynced_mining: true,
        disable_upnp: true,
        disable_dns_seeding: true,
        disable_stealth_policy_for_tests: true,
        outbound_target: 0,
        utxoindex: true,
        block_template_cache_lifetime: Some(0),
        ..Default::default()
    };
    let mut node = Daemon::new_random_with_args(args, 10);
    let client = node.start().await;
    let transaction = funded_transaction(&node, &client).await;

    let mut observer = WirePeer::connect(&node, 1).await;
    let mut relayer = WirePeer::connect(&node, 2).await;
    // Let the broadcast interval pass, so that queued IDs are sent at once
    tokio::time::sleep(Duration::from_secs(1)).await;

    let missing = (0..REQUEST_CHUNK_SIZE as u64).map(TransactionId::from_u64_word);
    let ids: Vec<_> = std::iter::once(transaction.id()).chain(missing).collect();
    let inv = InvTransactionsMessage { ids: ids.iter().map(Into::into).collect() };
    relayer.send(make_message!(Payload::InvTransactions, inv)).await;

    let first = relayer.requested_ids().await;
    assert_eq!(first, ids[..REQUEST_CHUNK_SIZE]);
    for id in first {
        relayer
            .send(if id == transaction.id() {
                make_message!(Payload::Transaction, (&transaction).into())
            } else {
                make_message!(Payload::TransactionNotFound, TransactionNotFoundMessage { id: Some(id.into()) })
            })
            .await;
    }
    assert_eq!(relayer.requested_ids().await, ids[REQUEST_CHUNK_SIZE..]);
    drop(relayer);

    let id = transaction.id();
    observer
        .wait_for(|payload| match payload {
            Payload::InvTransactions(inv) => inv.ids.into_iter().any(|x| TransactionId::try_from(x).unwrap() == id).then_some(()),
            _ => None,
        })
        .await;

    client.disconnect().await.unwrap();
    drop(client);
    node.shutdown();
}
