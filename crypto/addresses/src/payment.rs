//! Bounded standard Bech32m codec for the fixed independent PQ profiles.
//! The data bytes are address version 3 followed by the 32-byte commitment.

use ::bech32::{Bech32m, Hrp, primitives::decode::CheckedHrpstring};
use alloc::{
    string::{String, ToString},
    vec::Vec,
};

use crate::{Address, AddressError, Prefix, Version};

const ENCODED_LENGTH: usize = 70;
const EXTENDED_ENCODED_LENGTH: usize = 71;

pub(crate) fn encode(address: &Address) -> String {
    let bytes = [[address.version as u8].as_slice(), address.payload.as_slice()].concat();
    ::bech32::encode::<Bech32m>(Hrp::parse(address.prefix.as_str()).expect("fixed valid HRP"), &bytes)
        .expect("fixed bounded PQ address")
}

pub(crate) fn decode(text: &str) -> Result<Address, AddressError> {
    // Bound before decoding/allocation. Bech32m has a 90-character ceiling;
    // the supported profiles have exactly 70 or 71 characters.
    if !matches!(text.len(), ENCODED_LENGTH | EXTENDED_ENCODED_LENGTH) || !text.is_ascii() {
        return Err(AddressError::BadPayload);
    }
    let checked = CheckedHrpstring::new::<Bech32m>(text).map_err(|_| AddressError::BadChecksum)?;
    let hrp = checked.hrp().to_string().to_ascii_lowercase();
    let prefix = Prefix::try_from(hrp.as_str())?;
    if !prefix.is_compact_pq() {
        return Err(AddressError::InvalidPrefix(hrp));
    }
    if text.len() != prefix.as_str().len() + 60 {
        return Err(AddressError::BadPayload);
    }
    let bytes: Vec<u8> = checked.byte_iter().collect();
    let (&version, payload) = bytes.split_first().ok_or(AddressError::BadPayload)?;
    if version != Version::PubKeyMLDSAHash as u8 {
        return Err(AddressError::InvalidVersion(version));
    }
    let address = Address::try_new(prefix, Version::PubKeyMLDSAHash, payload)?;
    // Reject nonzero padding and additional base32 symbols. Uniform uppercase
    // is accepted and normalized; mixed case is rejected by the checksum parser.
    if encode(&address) != text.to_ascii_lowercase() {
        return Err(AddressError::BadPayload);
    }
    Ok(address)
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;

    #[test]
    fn compact_address_roundtrip_is_standard_bech32m() {
        let address = Address::try_new(Prefix::PqDevnet, Version::PubKeyMLDSAHash, &[7; 32]).unwrap();
        let text = address.to_string();
        assert_eq!(text.len(), ENCODED_LENGTH);
        assert!(text.starts_with("qaspa-dev11"));
        assert_eq!(Address::try_from(text.as_str()).unwrap(), address);
        assert_eq!(Address::try_from(text.to_ascii_uppercase().as_str()).unwrap(), address);
        assert!(CheckedHrpstring::new::<::bech32::Bech32>(&text).is_err());
        assert_eq!(address.to_string_qaspa(), text);
        assert!(address.short(4).starts_with("qaspa-dev11"));
        assert_eq!(Address::decode_payload(Prefix::PqDevnet, &address.encode_payload()).unwrap(), address);
    }

    #[test]
    fn t32_address_is_distinct_and_preserves_the_compact_monetary_class() {
        let address = Address::try_new(Prefix::PqT32Devnet, Version::PubKeyMLDSAHash, &[7; 32]).unwrap();
        let text = address.to_string();
        assert_eq!(text, "qaspa-t32d11qvrswpc8qurswpc8qurswpc8qurswpc8qurswpc8qurswpc8qurswqj94hq");
        assert_eq!(text.len(), EXTENDED_ENCODED_LENGTH);
        assert_eq!(Address::try_from(text.as_str()).unwrap(), address);
        assert_eq!(Address::decode_payload(Prefix::PqT32Devnet, &address.encode_payload()).unwrap(), address);
        assert_eq!(address.to_string_qaspa(), text);
        assert!(address.short_qaspa(4).starts_with("qaspa-t32d11"));
        assert!(Address::try_new(Prefix::PqT32Devnet, Version::PubKey, &[7; 32]).is_err());
        assert!(Address::decode_payload(Prefix::PqDevnet, &address.encode_payload()).is_err());
    }

    #[test]
    fn public_testnet_address_keeps_its_distinct_standard_encoding() {
        let address = Address::try_new(Prefix::PqTestnet, Version::PubKeyMLDSAHash, &[7; 32]).unwrap();
        let text = address.to_string();
        assert_eq!(text, "qaspa-test11qvrswpc8qurswpc8qurswpc8qurswpc8qurswpc8qurswpc8qurswx7nkne");
        assert_eq!(text.len(), EXTENDED_ENCODED_LENGTH);
        assert_eq!(Address::try_from(text.as_str()).unwrap(), address);
        assert_eq!(Address::try_from(text.to_ascii_uppercase().as_str()).unwrap(), address);
        assert_eq!(Address::decode_payload(Prefix::PqTestnet, &address.encode_payload()).unwrap(), address);
        assert_eq!(address.to_string_qaspa(), text);
        assert!(address.short_qaspa(4).starts_with("qaspa-test11"));
        assert!(Address::try_new(Prefix::PqTestnet, Version::PubKey, &[7; 32]).is_err());
        for other in [Prefix::PqDevnet, Prefix::PqT32Devnet] {
            assert!(Address::decode_payload(other, &address.encode_payload()).is_err());
        }
    }

    #[test]
    fn compact_constructor_rejects_malformed_combinations_in_release_too() {
        for length in [0, 31, 33, 64, 1312] {
            assert!(Address::try_new(Prefix::PqDevnet, Version::PubKeyMLDSAHash, &alloc::vec![0; length]).is_err());
        }
        assert!(Address::try_new(Prefix::Mainnet, Version::PubKeyMLDSAHash, &[0; 32]).is_err());
        assert!(Address::try_new(Prefix::PqDevnet, Version::PubKey, &[0; 32]).is_err());
        assert!(std::panic::catch_unwind(|| Address::new(Prefix::PqDevnet, Version::PubKeyMLDSAHash, &[0; 31])).is_err());
    }

    #[test]
    fn compact_parser_rejects_wrong_network_version_checksum_case_and_length() {
        let bytes = [[3u8].as_slice(), &[7u8; 32]].concat();
        let wrong_network = ::bech32::encode::<Bech32m>(Hrp::parse("qaspa-dev2").unwrap(), &bytes).unwrap();
        assert!(Address::try_from(wrong_network.as_str()).is_err());
        let old_checksum = ::bech32::encode::<::bech32::Bech32>(Hrp::parse("qaspa-dev1").unwrap(), &bytes).unwrap();
        assert!(Address::try_from(old_checksum.as_str()).is_err());
        for version in [0, 2, 4, 255] {
            let bytes = [[version].as_slice(), &[7u8; 32]].concat();
            let unsupported = ::bech32::encode::<Bech32m>(Hrp::parse("qaspa-dev1").unwrap(), &bytes).unwrap();
            assert!(Address::try_from(unsupported.as_str()).is_err());
        }
        let good = encode(&Address::new(Prefix::PqDevnet, Version::PubKeyMLDSAHash, &[7; 32]));
        let mixed = format!("Q{}", &good[1..]);
        assert!(Address::try_from(mixed.as_str()).is_err());
        assert!(Address::try_from(format!("{}q", good).as_str()).is_err());
        assert!(Address::try_from(format!("qaspa-dev1:{}", &good[11..]).as_str()).is_err());
    }

    #[test]
    fn serialized_discriminants_preserve_existing_values() {
        for (version, byte) in [
            (Version::PubKey, 0),
            (Version::PubKeyECDSA, 1),
            (Version::PubKeyMLDSA, 2),
            (Version::PubKeyMLDSAHash, 3),
            (Version::ScriptHash, 8),
            (Version::Stealth, 16),
        ] {
            assert_eq!(borsh::to_vec(&version).unwrap(), [byte]);
        }
        for (prefix, byte) in [
            (Prefix::Mainnet, 0),
            (Prefix::Testnet, 1),
            (Prefix::Simnet, 2),
            (Prefix::Devnet, 3),
            (Prefix::StealthMainnet, 4),
            (Prefix::StealthTestnet, 5),
            (Prefix::PqDevnet, 6),
            (Prefix::PqT32Devnet, 7),
            (Prefix::PqTestnet, 8),
        ] {
            assert_eq!(borsh::to_vec(&prefix).unwrap(), [byte]);
        }
        let original = Address::new(Prefix::PqDevnet, Version::PubKeyMLDSAHash, &[7; 32]);
        let encoded = borsh::to_vec(&original).unwrap();
        assert_eq!(borsh::from_slice::<Address>(&encoded).unwrap(), original);
        let mut invalid = encoded;
        invalid[0] = 0;
        assert!(borsh::from_slice::<Address>(&invalid).is_err());
    }

    #[test]
    fn compact_parser_rejects_nonzero_padding_even_with_valid_checksum() {
        use ::bech32::{ByteIterExt, Fe32, Fe32IterExt};
        let bytes = [[3u8].as_slice(), &[7u8; 32]].concat();
        let mut symbols: Vec<_> = bytes.iter().copied().bytes_to_fes().collect();
        let last = symbols.last_mut().unwrap();
        *last = Fe32::try_from(last.to_u8() | 1).unwrap();
        let hrp = Hrp::parse("qaspa-dev1").unwrap();
        let text: String = symbols.into_iter().with_checksum::<Bech32m>(&hrp).chars().collect();
        assert!(CheckedHrpstring::new::<Bech32m>(&text).is_ok());
        assert_eq!(Address::try_from(text.as_str()), Err(AddressError::BadPayload));
    }
}
