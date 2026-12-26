//!
//! # Standardized JSON serialization and deserialization of Kaspa transactions.
//!
//! This module provides standardized JSON serialization and deserialization of
//! Kaspa transactions. There are two sub-modules: `numeric` and `string`.
//!
//! The `numeric` module provides serialization and deserialization of transactions
//! with all large integer values as `bigint` types in WASM or numerical values that
//! exceed the largest integer that can be represented by the JavaScript `number` type.
//!
//! The `string` module provides serialization and deserialization of transactions
//! with all large integer values as `string` types. This allows deserialization
//! via JSON in JavaScript environments and later conversion to `bigint` types.
//!
//! These data structures can be used for manual transport of transactions using JSON.
//! For more advanced use cases, please refer to `PSKT` in the [`kaspa_wallet_pskt`](https://docs.rs/kaspa_wallet_pskt)
//! crate.
//!

#![allow(non_snake_case)]

pub mod numeric;
pub mod string;

use wasm_bindgen::prelude::*;
#[wasm_bindgen(typescript_custom_section)]
const TS_TYPES: &'static str = r#"

/**
 * Interface defines the structure of a serializable UTXO entry.
 * 
 * @see {@link ISerializableTransactionInput}, {@link ISerializableTransaction}
 * @category Wallet SDK
 */
export interface ISerializableUtxoEntry {
    address?: string | { prefix: string; payload: string; version?: string };
    amount: bigint;
    scriptPublicKey: HexString | IScriptPublicKey;
    blockDaaScore: bigint;
    isCoinbase: boolean;
}

/**
 * Interface defines the structure of a serializable transaction input.
 * 
 * @see {@link ISerializableTransaction}
 * @category Wallet SDK
 */
export interface ISerializableTransactionInput {
    transactionId : HexString;
    index: number;
    sequence: bigint;
    sigOpCount: number;
    signatureScript?: HexString;
    utxo: ISerializableUtxoEntry;
}

/**
 * Interface defines the structure of a serializable transaction output.
 * 
 * @see {@link ISerializableTransaction}
 * @category Wallet SDK
 */
export interface ISerializableTransactionOutput {
    value: bigint;
    scriptPublicKey: HexString | IScriptPublicKey;
}

/**
 * Interface defines the structure of a serializable transaction.
 * 
 * Serializable transactions can be produced using 
 * {@link Transaction.serializeToJSON},
 * {@link Transaction.serializeToSafeJSON} and 
 * {@link Transaction.serializeToObject} 
 * functions for processing (signing) in external systems.
 * 
 * Once the transaction is signed, it can be deserialized
 * into {@link Transaction} using {@link Transaction.deserializeFromJSON}
 * and {@link Transaction.deserializeFromSafeJSON} functions. 
 * 
 * @see {@link Transaction},
 * {@link ISerializableTransactionInput},
 * {@link ISerializableTransactionOutput},
 * {@link ISerializableUtxoEntry}
 * 
 * @category Wallet SDK
 */
export interface ISerializableTransaction {
    id? : HexString;
    version: number;
    inputs: ISerializableTransactionInput[];
    outputs: ISerializableTransactionOutput[];
    lockTime: bigint;
    subnetworkId: HexString;
    gas: bigint;
    payload: HexString;
}

"#;

#[wasm_bindgen]
extern "C" {
    /// WASM (TypeScript) representation of the `ISerializableTransaction` interface.
    #[wasm_bindgen(extends = js_sys::Array, typescript_type = "ISerializableTransaction")]
    pub type SerializableTransactionT;
}

#[cfg(test)]
mod legacy_json_tests {
    use super::{numeric, string};

    const INPUT_NUMERIC: &str = r#"{"transactionId":"0101010101010101010101010101010101010101010101010101010101010101","index":0,"sequence":0,"sigOpCount":1,"signatureScript":"01","utxo":{"amount":1,"scriptPublicKey":"000001","blockDaaScore":0,"isCoinbase":false}}"#;
    const INPUT_STRING: &str = r#"{"transactionId":"0101010101010101010101010101010101010101010101010101010101010101","index":0,"sequence":"0","sigOpCount":1,"signatureScript":"01","utxo":{"amount":"1","scriptPublicKey":"000001","blockDaaScore":"0","isCoinbase":false}}"#;
    // Upstream tx-v1 style input carrying `computeBudget`; Qaspa has no compute budget and ignores it.
    const INPUT_NUMERIC_UPSTREAM: &str = r#"{"transactionId":"0101010101010101010101010101010101010101010101010101010101010101","index":0,"sequence":0,"sigOpCount":1,"computeBudget":0,"signatureScript":"01","utxo":{"amount":1,"scriptPublicKey":"000001","blockDaaScore":0,"isCoinbase":false}}"#;

    fn numeric_tx(input: &str, mass_field: &str) -> String {
        format!(
            r#"{{"id":"0000000000000000000000000000000000000000000000000000000000000000","version":0,"inputs":[{input}],"outputs":[],"subnetworkId":"0000000000000000000000000000000000000000","lockTime":0,"gas":0{mass_field},"payload":""}}"#
        )
    }

    fn string_tx(mass_field: &str) -> String {
        format!(
            r#"{{"id":"0000000000000000000000000000000000000000000000000000000000000000","version":0,"inputs":[{INPUT_STRING}],"outputs":[],"subnetworkId":"0000000000000000000000000000000000000000","lockTime":"0","gas":"0"{mass_field},"payload":""}}"#
        )
    }

    #[test]
    fn numeric_json_accepts_canonical_mass_upstream_alias_and_missing_field() {
        let canonical = numeric::SerializableTransaction::deserialize_from_json(&numeric_tx(INPUT_NUMERIC, r#","mass":7"#)).unwrap();
        assert_eq!(canonical.mass, 7);

        let upstream =
            numeric::SerializableTransaction::deserialize_from_json(&numeric_tx(INPUT_NUMERIC_UPSTREAM, r#","storageMass":7"#))
                .unwrap();
        assert_eq!(upstream.mass, 7);

        let missing = numeric::SerializableTransaction::deserialize_from_json(&numeric_tx(INPUT_NUMERIC, "")).unwrap();
        assert_eq!(missing.mass, 0);

        // Both names at once is ambiguous and rejected rather than silently choosing one.
        assert!(
            numeric::SerializableTransaction::deserialize_from_json(&numeric_tx(INPUT_NUMERIC, r#","mass":7,"storageMass":8"#))
                .is_err()
        );
    }

    #[test]
    fn string_json_accepts_canonical_mass_upstream_alias_and_missing_field() {
        assert_eq!(string::SerializableTransaction::deserialize_from_json(&string_tx(r#","mass":"7""#)).unwrap().mass, "7");
        assert_eq!(string::SerializableTransaction::deserialize_from_json(&string_tx(r#","storageMass":"7""#)).unwrap().mass, "7");
        assert_eq!(string::SerializableTransaction::deserialize_from_json(&string_tx("")).unwrap().mass, "");
    }

    #[test]
    fn canonical_output_keeps_qaspa_mass_field_and_round_trips() {
        let parsed =
            numeric::SerializableTransaction::deserialize_from_json(&numeric_tx(INPUT_NUMERIC_UPSTREAM, r#","storageMass":7"#))
                .unwrap();
        let json = parsed.serialize_to_json().unwrap();
        assert!(json.contains(r#""mass":7"#), "{json}");
        assert!(!json.contains("storageMass") && !json.contains("computeBudget"), "{json}");
        let reparsed = numeric::SerializableTransaction::deserialize_from_json(&json).unwrap();
        assert_eq!(reparsed.mass, 7);
        assert_eq!(reparsed.id, parsed.id);

        let parsed = string::SerializableTransaction::deserialize_from_json(&string_tx(r#","storageMass":"7""#)).unwrap();
        let json = parsed.serialize_to_json().unwrap();
        assert!(json.contains(r#""mass":"7""#), "{json}");
        assert!(!json.contains("storageMass"), "{json}");
    }
}
