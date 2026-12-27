use crate::ibd::IBD_BATCH_SIZE;
use kaspa_hashes::Hash;
use kaspa_p2p_lib::{common::ProtocolError, pb};
use std::collections::HashSet;

pub(crate) fn parse_block_request(hashes: Vec<pb::Hash>) -> Result<Vec<Hash>, ProtocolError> {
    // IBD clients request at most this many hashes, and relay clients request one.
    if hashes.len() > IBD_BATCH_SIZE {
        return Err(ProtocolError::Other("too many hashes in block request"));
    }

    let mut seen = HashSet::with_capacity(hashes.len());
    hashes
        .into_iter()
        .map(|hash| {
            let hash = Hash::try_from(hash)?;
            if !seen.insert(hash) {
                return Err(ProtocolError::Other("duplicate hash in block request"));
            }
            Ok(hash)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_full_ibd_batch_in_request_order() {
        let hashes: Vec<_> = (0..IBD_BATCH_SIZE).rev().map(|n| Hash::from_bytes([n as u8; 32])).collect();
        assert_eq!(parse_block_request(hashes.iter().map(Into::into).collect()).unwrap(), hashes);
    }

    #[test]
    fn rejects_oversized_and_duplicate_requests() {
        let oversized = (0..=IBD_BATCH_SIZE).map(|n| Hash::from_bytes([n as u8; 32]).into()).collect();
        assert!(matches!(parse_block_request(oversized), Err(ProtocolError::Other("too many hashes in block request"))));
        let hash = Hash::from_bytes([1; 32]);
        assert!(matches!(
            parse_block_request(vec![hash.into(), hash.into()]),
            Err(ProtocolError::Other("duplicate hash in block request"))
        ));
    }
}
