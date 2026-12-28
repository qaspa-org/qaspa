//! Loopback qualification of the controlled PQ profile's P2P identity boundary.
//! Network names from inherited profiles are handshake inputs only; this test
//! never starts those networks or contacts their seeders or public peers.

use crate::common::{daemon::Daemon, utils::wait_for};
use kaspa_consensus_core::config::params::{DEVNET_PARAMS, MAINNET_PARAMS, PqProfile, TESTNET_PARAMS};
use kaspa_grpc_client::GrpcClient;
use kaspa_hashes::Hash;
use kaspa_p2p_lib::{
    convert::model::version::Version,
    make_message,
    pb::{KaspadMessage, VerackMessage, kaspad_message::Payload, p2p_client::P2pClient},
};
use kaspa_rpc_core::api::rpc::RpcApi;
use kaspa_utils::networking::PeerId;
use kaspad_lib::args::Args;
use std::time::Duration;
use tokio_stream::wrappers::ReceiverStream;

async fn connect_valid_peer(node: &Daemon, client: &GrpcClient, peer_client: &GrpcClient, protocol: u32) {
    let node_id = client.get_info().await.unwrap().p2p_id;
    let peer_id = peer_client.get_info().await.unwrap().p2p_id;
    assert_ne!(node_id, peer_id);
    peer_client.add_peer(format!("127.0.0.1:{}", node.p2p_port).try_into().unwrap(), false).await.unwrap();
    wait_for(
        20,
        500,
        || async {
            let node_peers = client.get_connected_peer_info().await.unwrap().peer_info;
            let peer_peers = peer_client.get_connected_peer_info().await.unwrap().peer_info;
            node_peers.len() == 1
                && peer_peers.len() == 1
                && node_peers[0].advertised_protocol_version == protocol
                && peer_peers[0].advertised_protocol_version == protocol
                && !node_peers[0].is_outbound
                && peer_peers[0].is_outbound
                && node_peers[0].id.to_string() == peer_id
                && peer_peers[0].id.to_string() == node_id
        },
        "same-identity PQ peers did not complete their normal handshake",
    )
    .await;
}

async fn reject_network_before_ready(node: &Daemon, expected_network: &str, advertised_network: &str, wrong_version: Option<u32>) {
    assert_eq!(advertised_network == expected_network, wrong_version.is_some());
    tokio::time::timeout(Duration::from_secs(10), async {
        // Read the actual wire Reject: Router consumes it internally, so merely
        // observing a KaspadHandshake ConnectionClosed would lose the reason.
        let mut client = P2pClient::connect(format!("http://127.0.0.1:{}", node.p2p_port)).await.unwrap();
        let (outgoing, receiver) = tokio::sync::mpsc::channel::<KaspadMessage>(4);
        let mut incoming = client.message_stream(ReceiverStream::new(receiver)).await.unwrap().into_inner();
        let initial = incoming.message().await.unwrap().expect("node closed before sending its Version");
        let Some(Payload::Version(version)) = initial.payload else {
            panic!("node did not open its handshake with Version");
        };
        assert_eq!(version.network, expected_network);
        assert_eq!(version.id.len(), 16);

        // Vary one field, keeping the peer ID valid and distinct.
        let expected_reason = if let Some(remote) = wrong_version {
            assert_eq!(version.protocol_version, 10);
            format!("P2P protocol version mismatch - local: 10, remote: {remote}")
        } else {
            format!("Network mismatch - local: {expected_network}, remote: {advertised_network}")
        };
        let mut peer_id = version.id;
        peer_id[15] ^= 1;
        let advertised = Version::new(
            None,
            PeerId::from_slice(&peer_id).unwrap(),
            advertised_network.to_owned(),
            None,
            wrong_version.unwrap_or(version.protocol_version),
        );
        outgoing.send(make_message!(Payload::Version, advertised.into())).await.unwrap();
        outgoing.send(make_message!(Payload::Verack, VerackMessage {})).await.unwrap();

        let mut received_verack = false;
        loop {
            let message = incoming.message().await.unwrap().expect("node closed without an explicit identity rejection");
            match message.payload {
                Some(Payload::Verack(_)) => {
                    assert!(!received_verack, "node sent a duplicate Verack");
                    received_verack = true;
                }
                Some(Payload::Reject(reject)) => {
                    assert!(received_verack, "node rejected before completing the Version exchange");
                    assert_eq!(reject.reason, expected_reason);
                    break;
                }
                other => panic!("identity mismatch reached Ready or a working P2P flow: {other:?}"),
            }
        }

        // Keep our sending half open: the node must terminate this connection
        // itself, without a Ready/address-gossip/IBD message after the Reject.
        match incoming.message().await {
            Ok(None) | Err(_) => {}
            Ok(Some(message)) => panic!("node sent a message after rejecting the identity: {:?}", message.payload),
        }
        drop(outgoing);
    })
    .await
    .unwrap_or_else(|_| panic!("identity rejection timed out for {advertised_network}"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pq_p2p_identity_rejects_mismatches_before_ready_and_reconnects() {
    let mut qualification = Box::pin(run_identity_qualification(PqProfile::Devnet1));
    let completed = tokio::time::timeout(Duration::from_secs(90), qualification.as_mut()).await;
    assert!(completed.is_ok(), "PQ identity qualification timed out");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pq_quhash_requires_exact_sync_before_ready_and_reconnects() {
    tokio::time::timeout(Duration::from_secs(90), Box::pin(run_identity_qualification(PqProfile::Testnet3)))
        .await
        .expect("QuHash handshake timeout");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pq_testnet_rejects_its_retired_chain_before_ready_and_reconnects() {
    tokio::time::timeout(Duration::from_secs(90), Box::pin(run_identity_qualification(PqProfile::Testnet2)))
        .await
        .expect("pq-testnet-2 handshake timeout");
}

async fn run_identity_qualification(profile: PqProfile) {
    kaspa_alloc::init_allocator_with_default_settings();
    kaspa_core::log::try_init_logger("warn");
    let params = profile.params();
    let candidate = profile.uses_quhash();
    let admission = if candidate { 3 } else { 2 };
    let chain = params.pq_chain_id.expect("PQ qualification profile must have a chain ID");
    let expected_network = format!("qaspa-pq-v{admission}-{}-{}", Hash::from_bytes(chain), params.genesis.hash);
    assert_eq!(params.network_name(), expected_network);
    let args = Args {
        pq_devnet: profile == PqProfile::Devnet1,
        pq_testnet: profile == PqProfile::Testnet2,
        pq_testnet_3: profile == PqProfile::Testnet3,
        unsafe_rpc: true,
        disable_dns_seeding: true,
        disable_upnp: true,
        outbound_target: 0,
        ..Default::default()
    };
    // The common harness provides separate owned directories and random
    // loopback listeners. No consensus overrides or alternate genesis nodes.
    let mut node = Daemon::new_random_with_args(args.clone(), 32);
    let mut peer = Daemon::new_random_with_args(args, 32);
    let client = node.start().await;
    let peer_client = peer.start().await;
    for rpc in [&client, &peer_client] {
        rpc.get_server_info().await.unwrap().verify_pq_identity(Hash::from_bytes(chain), params.genesis.hash).unwrap();
    }
    connect_valid_peer(&node, &client, &peer_client, if candidate { 10 } else { 9 }).await;

    // Reopen the same peer directory after the negative probes. A passing
    // no-peers check alone would also pass for a broken listener or handshake.
    peer_client.disconnect().await.unwrap();
    drop(peer_client);
    let peer_directory = peer.args.read().appdir.clone();
    peer = peer.reopen(32);
    assert_eq!(peer.args.read().appdir, peer_directory);
    wait_for(
        20,
        500,
        || async { client.get_connected_peer_info().await.unwrap().peer_info.is_empty() },
        "stopped control peer did not disconnect",
    )
    .await;
    assert!(client.get_peer_addresses().await.unwrap().known_addresses.is_empty());
    let sink = client.get_block_dag_info().await.unwrap().sink;

    // Mutate the final byte independently so truncated Chain-ID/genesis
    // comparisons cannot satisfy the complete identity contract.
    let mut wrong_chain = chain;
    wrong_chain[31] ^= 1;
    let mut wrong_genesis = params.genesis.hash.as_bytes();
    wrong_genesis[31] ^= 1;
    let mut wrong_networks = vec![
        format!("qaspa-pq-v{admission}-{}-{}", Hash::from_bytes(wrong_chain), params.genesis.hash),
        format!("qaspa-pq-v{admission}-{}-{}", Hash::from_bytes(chain), Hash::from_bytes(wrong_genesis)),
        // The same chain/genesis under the old empty-payload contract is incompatible.
        format!("qaspa-pq-v1-{}-{}", Hash::from_bytes(chain), params.genesis.hash),
        DEVNET_PARAMS.network_name(),
        MAINNET_PARAMS.network_name(),
        TESTNET_PARAMS.network_name(),
    ];
    if candidate {
        wrong_networks.extend(PqProfile::ALL.into_iter().filter(|other| *other != profile).map(|other| other.params().network_name()));
        wrong_networks.extend([
            format!("qaspa-pq-v2-{}-{}", Hash::from_bytes(chain), params.genesis.hash),
            // The first pq-testnet-2 chain (ML-DSA-44, MuHash, release 0.1.0), closed on 27 December 2026.
            "qaspa-pq-v2-d6c302407cab7919b99e4607e5c624d80362815ae7debfadb2a5cd41126923d7-b6ef956032fadb5190a0a02d2f22efaf5e6310f9743313656a1b940d409b4db4".to_owned(),
        ]);
    }
    let versions: &[u32] = if candidate { &[0, 7, 8, 9, 11, 12, u32::MAX] } else { &[] };
    for (network, version) in
        wrong_networks.iter().map(|network| (network, None)).chain(versions.iter().map(|v| (&expected_network, Some(*v))))
    {
        reject_network_before_ready(&node, &expected_network, network, version).await;
        // These are residue checks in addition to the positive wire evidence.
        assert!(client.get_connected_peer_info().await.unwrap().peer_info.is_empty());
        assert!(client.get_peer_addresses().await.unwrap().known_addresses.is_empty());
        assert_eq!(client.get_block_dag_info().await.unwrap().sink, sink);
    }

    let peer_client = peer.start().await;
    peer_client.get_server_info().await.unwrap().verify_pq_identity(Hash::from_bytes(chain), params.genesis.hash).unwrap();
    connect_valid_peer(&node, &client, &peer_client, if candidate { 10 } else { 9 }).await;
    assert_eq!(peer_client.get_block_dag_info().await.unwrap().sink, sink);
    peer_client.disconnect().await.unwrap();
    client.disconnect().await.unwrap();
    drop(peer_client);
    drop(client);
    peer.shutdown();
    node.shutdown();
    if candidate {
        eprintln!("QUHASH_IDENTITY PASS v10 exact version before Ready and valid reconnect");
    }
    eprintln!(
        "PQ_P2P_IDENTITY_REJECTION PASS: full Chain-ID, genesis, old admission contract, inherited devnet/mainnet/testnet; valid peer reconnect"
    );
}
