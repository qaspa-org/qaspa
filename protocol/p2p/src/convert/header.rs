use crate::pb as protowire;
use kaspa_consensus_core::{BlueWorkType, header::Header};
use kaspa_hashes::Hash;
use kaspa_math::Uint256;

use super::error::ConversionError;
use super::option::TryIntoOptionEx;

#[derive(Copy, Clone)]
pub enum HeaderFormat {
    Legacy,
    Compressed,
}

/// Determines the header format based on the protocol version.
impl From<u32> for HeaderFormat {
    fn from(version: u32) -> Self {
        if version >= 9 { Self::Compressed } else { Self::Legacy }
    }
}

// ----------------------------------------------------------------------------
// consensus_core to protowire
// ----------------------------------------------------------------------------

impl From<(HeaderFormat, &Header)> for protowire::BlockHeader {
    fn from(value: (HeaderFormat, &Header)) -> Self {
        let (header_type, item) = value;

        Self {
            version: item.version.into(),
            parents: match header_type {
                HeaderFormat::Legacy => item.parents_by_level.expanded_iter().map(protowire::BlockLevelParents::from).collect(),
                HeaderFormat::Compressed => item
                    .parents_by_level
                    .raw()
                    .iter()
                    .map(|(cum, hashes)| protowire::BlockLevelParents {
                        cumulative_level: (*cum).into(),
                        parent_hashes: hashes.iter().map(|h| h.into()).collect(),
                    })
                    .collect(),
            },
            hash_merkle_root: Some(item.hash_merkle_root.into()),
            accepted_id_merkle_root: Some(item.accepted_id_merkle_root.into()),
            utxo_commitment: Some(item.utxo_commitment.into()),
            timestamp: item.timestamp.try_into().expect("timestamp is always convertible to i64"),
            bits: item.bits,
            nonce: item.nonce,
            daa_score: item.daa_score,
            // We follow the golang specification of variable big-endian here
            blue_work: item.blue_work.to_be_bytes_var(),
            blue_score: item.blue_score,
            pruning_point: Some(item.pruning_point.into()),
        }
    }
}

impl From<&[Hash]> for protowire::BlockLevelParents {
    fn from(item: &[Hash]) -> Self {
        // When converting to legacy p2p header, cumulative_level is set to 0
        Self { parent_hashes: item.iter().map(|h| h.into()).collect(), cumulative_level: 0 }
    }
}

// ----------------------------------------------------------------------------
// protowire to consensus_core
// ----------------------------------------------------------------------------

/// A wrapper for P2P header messages indicating the expected header format during conversion.
pub struct Versioned<T>(pub HeaderFormat, pub T);

impl TryFrom<Versioned<protowire::BlockHeader>> for Header {
    type Error = ConversionError;
    fn try_from(value: Versioned<protowire::BlockHeader>) -> Result<Self, Self::Error> {
        let Versioned(header_format, item) = value;
        // Pruning sync can use headers before they reach isolated consensus validation.
        Uint256::checked_from_compact_target_bits(item.bits).ok_or(ConversionError::InvalidCompactTarget(item.bits))?;

        let parents_by_level = match header_format {
            HeaderFormat::Compressed => item
                .parents
                .into_iter()
                .map(|p| {
                    let cum = u8::try_from(p.cumulative_level)?;
                    let parents = p.parent_hashes.into_iter().map(Hash::try_from).collect::<Result<_, _>>()?;
                    Ok((cum, parents))
                })
                .collect::<Result<Vec<(u8, Vec<Hash>)>, ConversionError>>()?
                .try_into()?,
            HeaderFormat::Legacy => item
                .parents
                .into_iter()
                .map(|p| p.parent_hashes.into_iter().map(Hash::try_from).collect::<Result<Vec<Hash>, ConversionError>>())
                .collect::<Result<Vec<Vec<Hash>>, ConversionError>>()?
                .try_into()?,
        };

        Ok(Header::new_finalized(
            item.version.try_into()?,
            parents_by_level,
            item.hash_merkle_root.try_into_ex()?,
            item.accepted_id_merkle_root.try_into_ex()?,
            item.utxo_commitment.try_into_ex()?,
            item.timestamp.try_into()?,
            item.bits,
            item.nonce,
            item.daa_score,
            // We follow the golang specification of variable big-endian here
            BlueWorkType::from_be_bytes_var(&item.blue_work)?,
            item.blue_score,
            item.pruning_point.try_into_ex()?,
        ))
    }
}

impl TryFrom<protowire::BlockLevelParents> for Vec<Hash> {
    type Error = ConversionError;
    fn try_from(item: protowire::BlockLevelParents) -> Result<Self, Self::Error> {
        item.parent_hashes.into_iter().map(|x| x.try_into()).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negotiated_header_formats_enforce_compact_target_bounds() {
        let mut header = Header::from_precomputed_hash(Hash::default(), vec![Hash::from_bytes([1; 32])]);
        header.bits = 0x2100ffff;
        header.finalize();

        for format in [HeaderFormat::Legacy, HeaderFormat::Compressed] {
            let mut wire = protowire::BlockHeader::from((format, &header));
            let decoded = Header::try_from(Versioned(format, wire.clone())).unwrap();
            assert_eq!(decoded.bits, header.bits);
            assert_eq!(decoded.hash, header.hash);

            wire.bits = 0x21010000; // The first mantissa that does not fit for this exponent.
            assert!(matches!(Header::try_from(Versioned(format, wire)), Err(ConversionError::InvalidCompactTarget(_))));
        }
    }

    #[test]
    fn negotiated_header_formats_preserve_parents_and_hash() {
        let a = Hash::from_bytes([1; 32]);
        let b = Hash::from_bytes([2; 32]);
        let c = Hash::from_bytes([3; 32]);
        let parents = vec![vec![a, b], vec![a, b], vec![c], vec![c]];
        let mut header = Header::from_precomputed_hash(Hash::default(), vec![a, b]);
        header.parents_by_level = parents.clone().try_into().unwrap();
        header.finalize();

        for version in [7, 8, 9] {
            let format = HeaderFormat::from(version);
            let wire = protowire::BlockHeader::from((format, &header));
            if version < 9 {
                assert_eq!(wire.parents.len(), 4);
                assert!(wire.parents.iter().all(|run| run.cumulative_level == 0));
            } else {
                assert_eq!(wire.parents.iter().map(|run| run.cumulative_level).collect::<Vec<_>>(), vec![2, 4]);
            }
            let decoded = Header::try_from(Versioned(format, wire)).unwrap();
            assert_eq!(decoded.hash, header.hash);
            assert_eq!(Vec::<Vec<Hash>>::from(&decoded.parents_by_level), parents);
            assert_eq!(decoded.direct_parents(), header.direct_parents());

            // Re-encode the same header for every supported receiving format.
            for peer_version in [7, 8, 9] {
                let peer_format = HeaderFormat::from(peer_version);
                let wire = protowire::BlockHeader::from((peer_format, &decoded));
                let relayed = Header::try_from(Versioned(peer_format, wire)).unwrap();
                assert_eq!(relayed.hash, header.hash);
                assert_eq!(relayed.parents_by_level, header.parents_by_level);
            }
        }
    }
}
