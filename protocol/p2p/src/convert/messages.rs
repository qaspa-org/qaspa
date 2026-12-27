use super::{
    error::ConversionError,
    header::Versioned,
    model::{
        trusted::{TrustedDataEntry, TrustedDataPackage},
        version::{Version, validate_user_agent},
    },
    option::TryIntoOptionEx,
};
use crate::pb as protowire;
use kaspa_consensus_core::{
    block::Block,
    header::Header,
    pruning::{PruningPointProof, PruningPointsList},
    tx::{TransactionId, TransactionOutpoint, UtxoEntry},
};
use kaspa_hashes::Hash;
use kaspa_utils::networking::{IpAddress, PeerId};

use std::{collections::HashMap, sync::Arc};

// ----------------------------------------------------------------------------
// consensus_core to protowire
// ----------------------------------------------------------------------------

impl From<Version> for protowire::VersionMessage {
    fn from(item: Version) -> Self {
        Self {
            protocol_version: item.protocol_version,
            services: item.services,
            timestamp: item.timestamp as i64,
            address: item.address.map(|x| x.into()),
            id: item.id.as_bytes().to_vec(),
            user_agent: item.user_agent,
            disable_relay_tx: item.disable_relay_tx,
            subnetwork_id: item.subnetwork_id.map(|x| x.into()),
            network: item.network.clone(),
        }
    }
}

// ----------------------------------------------------------------------------
// protowire to consensus_core
// ----------------------------------------------------------------------------

impl TryFrom<protowire::VersionMessage> for Version {
    type Error = ConversionError;
    fn try_from(msg: protowire::VersionMessage) -> Result<Self, Self::Error> {
        validate_user_agent(&msg.user_agent)?;
        Ok(Self {
            protocol_version: msg.protocol_version,
            services: msg.services,
            timestamp: msg.timestamp as u64,
            address: msg.address.map(TryInto::try_into).transpose()?,
            id: PeerId::from_slice(&msg.id)?,
            user_agent: msg.user_agent,
            disable_relay_tx: msg.disable_relay_tx,
            subnetwork_id: msg.subnetwork_id.map(TryInto::try_into).transpose()?,
            network: msg.network,
        })
    }
}

impl TryFrom<protowire::RequestHeadersMessage> for (Hash, Hash) {
    type Error = ConversionError;
    fn try_from(msg: protowire::RequestHeadersMessage) -> Result<Self, Self::Error> {
        Ok((msg.high_hash.try_into_ex()?, msg.low_hash.try_into_ex()?))
    }
}

impl TryFrom<protowire::RequestIbdChainBlockLocatorMessage> for (Option<Hash>, Option<Hash>) {
    type Error = ConversionError;
    fn try_from(msg: protowire::RequestIbdChainBlockLocatorMessage) -> Result<Self, Self::Error> {
        let low = match msg.low_hash {
            Some(low) => Some(low.try_into()?),
            None => None,
        };

        let high = match msg.high_hash {
            Some(high) => Some(high.try_into()?),
            None => None,
        };

        Ok((low, high))
    }
}

impl TryFrom<Versioned<protowire::PruningPointProofMessage>> for PruningPointProof {
    type Error = ConversionError;
    fn try_from(value: Versioned<protowire::PruningPointProofMessage>) -> Result<Self, Self::Error> {
        let Versioned(header_format, msg) = value;
        // The pruning proof can contain many duplicate headers (across levels), so we use a local cache in order
        // to make sure we hold a single Arc per header
        let mut cache: HashMap<Hash, Arc<Header>> = HashMap::with_capacity(4000);
        msg.headers
            .into_iter()
            .map(|level| {
                level
                    .headers
                    .into_iter()
                    .map(|x| {
                        let header: Header = Versioned(header_format, x).try_into()?;
                        // Clone the existing Arc if found
                        Ok(cache.entry(header.hash).or_insert_with(|| Arc::new(header)).clone())
                    })
                    .collect()
            })
            .collect()
    }
}

impl TryFrom<Versioned<protowire::PruningPointsMessage>> for PruningPointsList {
    type Error = ConversionError;
    fn try_from(value: Versioned<protowire::PruningPointsMessage>) -> Result<Self, Self::Error> {
        let Versioned(header_format, msg) = value;
        msg.headers.into_iter().map(|x| Versioned(header_format, x).try_into().map(Arc::new)).collect()
    }
}

impl TryFrom<Versioned<protowire::TrustedDataMessage>> for TrustedDataPackage {
    type Error = ConversionError;
    fn try_from(value: Versioned<protowire::TrustedDataMessage>) -> Result<Self, Self::Error> {
        let Versioned(header_format, msg) = value;
        Ok(TrustedDataPackage::new(
            msg.daa_window.into_iter().map(|x| Versioned(header_format, x).try_into()).collect::<Result<Vec<_>, ConversionError>>()?,
            msg.ghostdag_data.into_iter().map(|x| x.try_into()).collect::<Result<Vec<_>, ConversionError>>()?,
        ))
    }
}

impl TryFrom<Versioned<protowire::BlockWithTrustedDataV4Message>> for TrustedDataEntry {
    type Error = ConversionError;
    fn try_from(value: Versioned<protowire::BlockWithTrustedDataV4Message>) -> Result<Self, Self::Error> {
        let Versioned(header_format, msg) = value;
        let block: Block = Versioned(header_format, msg.block.ok_or(ConversionError::NoneValue)?).try_into()?;
        Ok(TrustedDataEntry::new(block, msg.daa_window_indices, msg.ghostdag_data_indices))
    }
}

impl TryFrom<protowire::IbdChainBlockLocatorMessage> for Vec<Hash> {
    type Error = ConversionError;
    fn try_from(msg: protowire::IbdChainBlockLocatorMessage) -> Result<Self, Self::Error> {
        msg.block_locator_hashes.into_iter().map(|v| v.try_into()).collect()
    }
}

impl TryFrom<Versioned<protowire::BlockHeadersMessage>> for Vec<Arc<Header>> {
    type Error = ConversionError;
    fn try_from(value: Versioned<protowire::BlockHeadersMessage>) -> Result<Self, Self::Error> {
        let Versioned(header_format, msg) = value;
        msg.block_headers.into_iter().map(|v| Versioned(header_format, v).try_into().map(Arc::new)).collect()
    }
}

impl TryFrom<protowire::PruningPointUtxoSetChunkMessage> for Vec<(TransactionOutpoint, UtxoEntry)> {
    type Error = ConversionError;

    fn try_from(msg: protowire::PruningPointUtxoSetChunkMessage) -> Result<Self, Self::Error> {
        msg.outpoint_and_utxo_entry_pairs.into_iter().map(|p| p.try_into()).collect()
    }
}

impl TryFrom<protowire::RequestPruningPointUtxoSetMessage> for Hash {
    type Error = ConversionError;

    fn try_from(msg: protowire::RequestPruningPointUtxoSetMessage) -> Result<Self, Self::Error> {
        msg.pruning_point_hash.try_into_ex()
    }
}

impl TryFrom<protowire::QuHashRange> for (Hash, u64, u64) {
    type Error = ConversionError;

    fn try_from(msg: protowire::QuHashRange) -> Result<Self, Self::Error> {
        if msg.end_frame != 0 && msg.end_frame <= msg.start_frame {
            return Err(ConversionError::InvalidPruningRange);
        }
        Ok((msg.pruning_point_hash.try_into_ex()?, msg.start_frame, msg.end_frame))
    }
}

impl TryFrom<protowire::RequestPruningPointUtxoRangeMessage> for (Hash, Hash, Option<Hash>) {
    type Error = ConversionError;

    fn try_from(msg: protowire::RequestPruningPointUtxoRangeMessage) -> Result<Self, Self::Error> {
        let start: Hash = msg.start_outpoint_prefix.try_into_ex()?;
        let end: Option<Hash> = msg.end_outpoint_prefix.map(TryInto::try_into).transpose()?;
        if end.is_some_and(|end| start.as_bytes() >= end.as_bytes()) {
            return Err(ConversionError::InvalidPruningRange);
        }
        Ok((msg.pruning_point_hash.try_into_ex()?, start, end))
    }
}

impl TryFrom<protowire::InvRelayBlockMessage> for Hash {
    type Error = ConversionError;

    fn try_from(msg: protowire::InvRelayBlockMessage) -> Result<Self, Self::Error> {
        msg.hash.try_into_ex()
    }
}

impl TryFrom<protowire::RequestRelayBlocksMessage> for Vec<Hash> {
    type Error = ConversionError;

    fn try_from(msg: protowire::RequestRelayBlocksMessage) -> Result<Self, Self::Error> {
        msg.hashes.into_iter().map(|v| v.try_into()).collect()
    }
}

impl TryFrom<protowire::RequestIbdBlocksMessage> for Vec<Hash> {
    type Error = ConversionError;

    fn try_from(msg: protowire::RequestIbdBlocksMessage) -> Result<Self, Self::Error> {
        msg.hashes.into_iter().map(|v| v.try_into()).collect()
    }
}
impl TryFrom<protowire::RequestBlockBodiesMessage> for Vec<Hash> {
    type Error = ConversionError;

    fn try_from(msg: protowire::RequestBlockBodiesMessage) -> Result<Self, Self::Error> {
        msg.hashes.into_iter().map(|v| v.try_into()).collect()
    }
}

impl TryFrom<protowire::BlockLocatorMessage> for Vec<Hash> {
    type Error = ConversionError;

    fn try_from(msg: protowire::BlockLocatorMessage) -> Result<Self, Self::Error> {
        msg.hashes.into_iter().map(|v| v.try_into()).collect()
    }
}

impl TryFrom<protowire::AddressesMessage> for Vec<(IpAddress, u16)> {
    type Error = ConversionError;

    fn try_from(msg: protowire::AddressesMessage) -> Result<Self, Self::Error> {
        msg.address_list.into_iter().map(|addr| addr.try_into()).collect::<Result<_, _>>()
    }
}

impl TryFrom<protowire::RequestTransactionsMessage> for Vec<TransactionId> {
    type Error = ConversionError;

    fn try_from(msg: protowire::RequestTransactionsMessage) -> Result<Self, Self::Error> {
        msg.ids.into_iter().map(|v| v.try_into()).collect()
    }
}

impl TryFrom<protowire::InvTransactionsMessage> for Vec<TransactionId> {
    type Error = ConversionError;

    fn try_from(msg: protowire::InvTransactionsMessage) -> Result<Self, Self::Error> {
        msg.ids.into_iter().map(|v| v.try_into()).collect()
    }
}

impl TryFrom<protowire::TransactionNotFoundMessage> for TransactionId {
    type Error = ConversionError;

    fn try_from(msg: protowire::TransactionNotFoundMessage) -> Result<Self, Self::Error> {
        msg.id.try_into_ex()
    }
}

impl TryFrom<protowire::RequestBlockLocatorMessage> for (Hash, u32) {
    type Error = ConversionError;
    fn try_from(msg: protowire::RequestBlockLocatorMessage) -> Result<Self, Self::Error> {
        Ok((msg.high_hash.try_into_ex()?, msg.limit))
    }
}

impl TryFrom<protowire::RequestAntipastMessage> for (Hash, Hash) {
    type Error = ConversionError;
    fn try_from(msg: protowire::RequestAntipastMessage) -> Result<Self, Self::Error> {
        Ok((msg.block_hash.try_into_ex()?, msg.context_hash.try_into_ex()?))
    }
}

#[cfg(test)]
mod version_tests {
    use super::*;
    use crate::convert::model::version::MAX_USER_AGENT_LEN;

    #[test]
    fn peer_user_agent_limit_applies_to_utf8_bytes() {
        let within_limit = "é".repeat(MAX_USER_AGENT_LEN / "é".len());
        let version = protowire::VersionMessage { id: vec![0; 16], user_agent: within_limit.clone(), ..Default::default() };
        assert_eq!(Version::try_from(version.clone()).unwrap().user_agent, within_limit);

        let over_limit = protowire::VersionMessage { user_agent: within_limit + "x", ..version };
        assert!(matches!(Version::try_from(over_limit), Err(ConversionError::UserAgentTooLong(MAX_USER_AGENT_LEN))));
    }
}

#[cfg(test)]
mod quhash_tests {
    use super::*;
    use crate::{
        KaspadMessagePayloadType as Route,
        pb::{KaspadMessage, kaspad_message::Payload},
    };
    use prost::Message;

    // Independently framed protobuf corpus. The two-byte keys encode (oneof tag << 3) | 2.
    #[test]
    fn combined_wire_vectors_and_routes() {
        let point = Some(Hash::from_bytes([0xaa; 32]).into());
        let cases = [
            (
                Payload::RequestPruningPointQuHash(protowire::QuHashRange {
                    pruning_point_hash: point.clone(),
                    start_frame: 128,
                    end_frame: 129,
                }),
                Route::RequestPruningPointQuHash,
                format!("a2042a0a220a20{}108001188101", "aa".repeat(32)),
            ),
            (
                Payload::QuHashMetadata(protowire::QuHashMetadataMessage { data: vec![0; 120] }),
                Route::QuHashMetadata,
                format!("ba047a0a78{}", "00".repeat(120)),
            ),
            (
                Payload::QuHashChunk(protowire::QuHashChunkMessage { data: vec![1, 2, 3] }),
                Route::QuHashChunk,
                "c204050a03010203".into(),
            ),
            (
                Payload::RequestNextPruningPointQuHashChunk(Default::default()),
                Route::RequestNextPruningPointQuHashChunk,
                "ca0400".into(),
            ),
            (
                Payload::RequestPruningPointUtxoRange(protowire::RequestPruningPointUtxoRangeMessage {
                    pruning_point_hash: point,
                    start_outpoint_prefix: Some(Hash::default().into()),
                    end_outpoint_prefix: Some(Hash::from_bytes([0xff; 32]).into()),
                }),
                Route::RequestPruningPointUtxoRange,
                format!("d2046c0a220a20{}12220a20{}1a220a20{}", "aa".repeat(32), "00".repeat(32), "ff".repeat(32)),
            ),
        ];
        for (payload, route, hex) in cases {
            let expected = hex::decode(hex).unwrap();
            let msg = KaspadMessage { payload: Some(payload), ..Default::default() };
            assert_eq!(msg.encode_to_vec(), expected);
            let decoded = KaspadMessage::decode(expected.as_slice()).unwrap();
            assert_eq!(msg, decoded);
            assert_eq!(Route::from(decoded.payload.as_ref().unwrap()), route);
        }
        let large = crate::make_message!(Payload::QuHashChunk, protowire::QuHashChunkMessage { data: vec![0; 1 << 20] });
        assert_eq!(large.encoded_len(), 1_048_585);
    }

    #[test]
    fn ranges_require_exact_hashes_and_increasing_bounds() {
        let point = Hash::from_bytes([1; 32]);
        let start = Hash::from_bytes([2; 32]);
        let mut msg = protowire::RequestPruningPointUtxoRangeMessage { pruning_point_hash: Some(point.into()), ..Default::default() };
        let decode = <(Hash, Hash, Option<Hash>)>::try_from;
        assert!(decode(msg.clone()).is_err());
        msg.start_outpoint_prefix = Some(start.into());
        assert_eq!(decode(msg.clone()).unwrap(), (point, start, None));
        for end in [start, point] {
            msg.end_outpoint_prefix = Some(end.into());
            assert!(matches!(decode(msg.clone()), Err(ConversionError::InvalidPruningRange)));
        }
        for len in [31, 33] {
            msg.end_outpoint_prefix = Some(protowire::Hash { bytes: vec![0xff; len] });
            assert!(decode(msg.clone()).is_err());
        }
        msg.end_outpoint_prefix = Some(Hash::from_bytes([3; 32]).into());
        assert!(decode(msg.clone()).is_ok());
        msg.pruning_point_hash = None;
        assert!(decode(msg).is_err());
        let queue = <(Hash, u64, u64)>::try_from;
        assert!(queue(protowire::QuHashRange::default()).is_err());
        for end_frame in [0, 1, 2, 3] {
            let range = protowire::QuHashRange { pruning_point_hash: Some(point.into()), start_frame: 2, end_frame };
            assert_eq!(queue(range).is_ok(), matches!(end_frame, 0 | 3));
        }
    }
}
