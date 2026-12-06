use super::sighash_type::{self, SigHashType};
use wasm_bindgen::prelude::*;

/// Kaspa Sighash types allowed by consensus
/// @category Consensus
#[wasm_bindgen]
pub enum SighashType {
    All,
    None,
    Single,
    AllAnyOneCanPay,
    NoneAnyOneCanPay,
    SingleAnyOneCanPay,
}

impl From<SighashType> for SigHashType {
    fn from(sighash_type: SighashType) -> SigHashType {
        match sighash_type {
            SighashType::All => sighash_type::SIG_HASH_ALL,
            SighashType::None => sighash_type::SIG_HASH_NONE,
            SighashType::Single => sighash_type::SIG_HASH_SINGLE,
            SighashType::AllAnyOneCanPay => sighash_type::SIG_HASH_ALL | sighash_type::SIG_HASH_ANY_ONE_CAN_PAY,
            SighashType::NoneAnyOneCanPay => SigHashType(sighash_type::SIG_HASH_NONE.0 | sighash_type::SIG_HASH_ANY_ONE_CAN_PAY.0),
            SighashType::SingleAnyOneCanPay => SigHashType(sighash_type::SIG_HASH_SINGLE.0 | sighash_type::SIG_HASH_ANY_ONE_CAN_PAY.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hashing::sighash_type::{SIG_HASH_ALL, SIG_HASH_ANY_ONE_CAN_PAY, SIG_HASH_NONE, SIG_HASH_SINGLE};

    #[cfg_attr(target_arch = "wasm32", wasm_bindgen_test::wasm_bindgen_test)]
    #[cfg_attr(not(target_arch = "wasm32"), test)]
    fn wasm_sighash_mapping_preserves_all_six_consensus_values() {
        let cases = [
            (SighashType::All, SIG_HASH_ALL),
            (SighashType::None, SIG_HASH_NONE),
            (SighashType::Single, SIG_HASH_SINGLE),
            (SighashType::AllAnyOneCanPay, SIG_HASH_ALL | SIG_HASH_ANY_ONE_CAN_PAY),
            (SighashType::NoneAnyOneCanPay, SIG_HASH_NONE | SIG_HASH_ANY_ONE_CAN_PAY),
            (SighashType::SingleAnyOneCanPay, SIG_HASH_SINGLE | SIG_HASH_ANY_ONE_CAN_PAY),
        ];

        for (wasm_type, expected) in cases {
            assert_eq!(SigHashType::from(wasm_type).to_u8(), expected.to_u8());
        }
    }
}
