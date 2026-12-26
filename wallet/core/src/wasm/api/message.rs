#![allow(non_snake_case)]

use super::extensions::*;
use crate::account::descriptor::IAccountDescriptor;
use crate::api::message::*;
use crate::api::message::{
    MasterDelegationApplyRequest, MasterDelegationApplyResponse, MasterDelegationBuildRequest, MasterDelegationBuildResponse,
    MasterDelegationSignRequest, MasterDelegationSignResponse, MasterDelegationTarget,
};
use crate::imports::*;
use crate::message::{
    DELEGATION_AUTHORIZED_RESPONSE_VERSION, DelegationRecordHeaderV1, MasterDelegationRequestBodyV1, MasterDelegationResponseBodyV1,
    serde_base64_bytes,
};
use crate::tx::{Fees, PaymentDestination, PaymentOutputs, RandomFeeSettings};
use crate::wasm::api::keydata::PrvKeyDataVariantKind;
use crate::wasm::tx::GeneratorSummary;
use crate::wasm::tx::fees::IFees;
use faster_hex::{hex_decode, hex_string};
use js_sys::Array;
use kaspa_mldsa::MlDsaLevel;
use kaspa_utils::hex::ToHex;
use kaspa_wallet_core::deterministic::AccountId;
use kaspa_wallet_macros::declare_typescript_wasm_interface as declare;
use serde_wasm_bindgen::from_value;
use workflow_wasm::serde::to_value;

macro_rules! try_from {
    ($name:ident : $from_type:ty, $to_type:ty, $body:block) => {
        impl TryFrom<$from_type> for $to_type {
            type Error = Error;
            fn try_from($name: $from_type) -> Result<Self> {
                $body
            }
        }
    };
}

#[wasm_bindgen(typescript_custom_section)]
const TS_CATEGORY_WALLET: &'static str = r#"
/**
 * @categoryDescription Wallet API
 * Wallet API for interfacing with Rusty Kaspa Wallet implementation.
 */
"#;

// ---

const JS_MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0; // 2^53 - 1

fn f64_to_u64_safe_integer(num: f64, field: &str) -> Result<u64> {
    if !num.is_finite() {
        return Err(Error::InvalidArgument(format!("{field} must be a finite number")));
    }
    if num < 0.0 {
        return Err(Error::InvalidArgument(format!("{field} must be non-negative")));
    }
    if num.fract() != 0.0 {
        return Err(Error::InvalidArgument(format!("{field} must be an integer")));
    }
    if num > JS_MAX_SAFE_INTEGER {
        return Err(Error::InvalidArgument(format!("{field} exceeds JS MAX_SAFE_INTEGER")));
    }

    Ok(num as u64)
}

fn js_value_to_optional_u64(value: JsValue, field: &str) -> Result<Option<u64>> {
    if value.is_undefined() || value.is_null() {
        return Ok(None);
    }

    if value.is_bigint() {
        let big_int: js_sys::BigInt = value.unchecked_into();
        let v: u64 =
            big_int.try_into().map_err(|v| Error::InvalidArgument(format!("{field}: unable to convert BigInt value {v:?}")))?;
        return Ok(Some(v));
    }

    if let Some(num) = value.as_f64() {
        return Ok(Some(f64_to_u64_safe_integer(num, field)?));
    }

    Err(Error::InvalidArgument(format!("{field} must be a number or bigint")))
}

fn u64_to_u8_checked(value: u64, field: &str) -> Result<u8> {
    u8::try_from(value).map_err(|_| Error::InvalidArgument(format!("{field} must be <= {}", u8::MAX)))
}

fn js_value_to_optional_u8(value: JsValue, field: &str) -> Result<Option<u8>> {
    match js_value_to_optional_u64(value, field)? {
        None => Ok(None),
        Some(v) => Ok(Some(u64_to_u8_checked(v, field)?)),
    }
}

#[cfg(test)]
mod js_number_parsing_tests {
    use super::{f64_to_u64_safe_integer, u64_to_u8_checked};

    #[test]
    fn f64_to_u64_safe_integer_accepts_valid_integers() {
        assert_eq!(f64_to_u64_safe_integer(0.0, "x").unwrap(), 0);
        assert_eq!(f64_to_u64_safe_integer(42.0, "x").unwrap(), 42);
        assert_eq!(f64_to_u64_safe_integer(9_007_199_254_740_991.0, "x").unwrap(), 9_007_199_254_740_991);
    }

    #[test]
    fn f64_to_u64_safe_integer_rejects_fractional() {
        assert!(f64_to_u64_safe_integer(1.5, "x").is_err());
    }

    #[test]
    fn f64_to_u64_safe_integer_rejects_negative() {
        assert!(f64_to_u64_safe_integer(-1.0, "x").is_err());
    }

    #[test]
    fn f64_to_u64_safe_integer_rejects_above_max_safe_integer() {
        assert!(f64_to_u64_safe_integer(9_007_199_254_740_992.0, "x").is_err());
    }

    #[test]
    fn u64_to_u8_checked_rejects_out_of_range() {
        assert!(u64_to_u8_checked(256, "x").is_err());
        assert_eq!(u64_to_u8_checked(255, "x").unwrap(), 255);
    }
}

fn build_fee_randomization_from_js(min: Option<u64>, max: Option<u64>) -> Result<Option<RandomFeeSettings>> {
    match (min, max) {
        (None, None) => Ok(None),
        (Some(min), Some(max)) => {
            let settings = RandomFeeSettings { enabled: true, min_sompi: min, max_sompi: max };
            settings.validate()?;
            Ok(Some(settings))
        }
        _ => Err(Error::InvalidArgument("feeRandomizationMinSompi and feeRandomizationMaxSompi must both be provided".to_string())),
    }
}

// declare! {
//     IPingRequest,
//     r#"
//     /**
//      *
//      */
//     export interface IPingRequest {
//         message?: string;
//     }
//     "#,
// }

// try_from! ( args: IPingRequest, PingRequest, {
//     let message = args.try_get_string("message")?;
//     Ok(PingRequest { message })
// });

// declare! {
//     IPingResponse,
//     r#"
//     /**
//      *
//      */
//     export interface IPingResponse {
//         message?: string;
//     }
//     "#,
// }

// try_from! ( args: PingResponse, IPingResponse, {
//     let response = IPingResponse::default();
//     if let Some(message) = args.message {
//         response.set("message", &JsValue::from_str(&message))?;
//     }
//     Ok(response)
// });

// ---

declare! {
    IBatchRequest,
    r#"
    /**
     * Suspend storage operations until invocation of flush().
     * 
     * @category Wallet API
     */
    export interface IBatchRequest { }
    "#,
}

try_from! ( _args: IBatchRequest, BatchRequest, {
    Ok(BatchRequest { })
});

declare! {
    IBatchResponse,
    r#"
    /**
     * 
     * 
     * @category Wallet API
     */
    export interface IBatchResponse { }
    "#,
}

try_from! ( _args: BatchResponse, IBatchResponse, {
    Ok(IBatchResponse::default())
});

// ---

declare! {
    IFlushRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IFlushRequest {
        walletSecret : string;
    }
    "#,
}

try_from! ( args: IFlushRequest, FlushRequest, {
    let wallet_secret = args.get_secret("walletSecret")?;
    Ok(FlushRequest { wallet_secret })
});

declare! {
    IFlushResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IFlushResponse { }
    "#,
}

try_from! ( _args: FlushResponse, IFlushResponse, {
    Ok(IFlushResponse::default())
});

// ---

declare! {
    IConnectRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IConnectRequest {
        // destination wRPC node URL (if omitted, the resolver is used)
        url? : string;
        // network identifier
        networkId : NetworkId | string;
        // retry on error
        retryOnError? : boolean;
        // block async connect (method will not return until the connection is established)
        block? : boolean;
        // require node to be synced (fail otherwise)
        requireSync? : boolean;
    }
    "#,
}

try_from! ( args: IConnectRequest, ConnectRequest, {
    let url = args.try_get_string("url")?;
    let network_id = args.get_network_id("networkId")?;
    let retry_on_error = args.try_get_bool("retryOnError")?.unwrap_or(true);
    let block_async_connect = args.try_get_bool("block")?.unwrap_or(false);
    let require_sync = args.try_get_bool("requireSync")?.unwrap_or(true);
    Ok(ConnectRequest { url, network_id, retry_on_error, block_async_connect, require_sync })
});

declare! {
    IConnectResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IConnectResponse { }
    "#,
}

try_from! ( _args: ConnectResponse, IConnectResponse, {
    Ok(IConnectResponse::default())
});

// ---

declare! {
    IDisconnectRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IDisconnectRequest { }
    "#,
}

try_from! ( _args: IDisconnectRequest, DisconnectRequest, {
    Ok(DisconnectRequest { })
});

declare! {
    IDisconnectResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IDisconnectResponse { }
    "#,
}

try_from! ( _args: DisconnectResponse, IDisconnectResponse, {
    Ok(IDisconnectResponse::default())
});

// ---

declare! {
    IGetStatusRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IGetStatusRequest {
        /**
         * Optional context creation name.
         * @see {@link IRetainContextRequest}
         */
        name? : string;
    }
    "#,
}

try_from! ( args: IGetStatusRequest, GetStatusRequest, {
    let name = args.try_get_string("name")?;
    Ok(GetStatusRequest { name })
});

declare! {
    IGetStatusResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IGetStatusResponse {
        isConnected : boolean;
        isSynced : boolean;
        isOpen : boolean;
        url? : string;
        networkId? : NetworkId;
        context? : HexString;
    }
    "#,
}

try_from! ( args: GetStatusResponse, IGetStatusResponse, {
    let GetStatusResponse { is_connected, is_synced, is_open, url, network_id, .. } = args;
    let response = IGetStatusResponse::default();
    response.set("isConnected", &is_connected.into())?;
    response.set("isSynced", &is_synced.into())?;
    response.set("isOpen", &is_open.into())?;
    if let Some(url) = url {
        response.set("url", &url.into())?;
    }
    if let Some(network_id) = network_id {
        response.set("networkId", &network_id.into())?;
    }
    Ok(response)
});

// ---

declare! {
    IRetainContextRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IRetainContextRequest {
        /**
         * Optional context creation name.
         */
        name : string;
        /**
         * Optional context data to retain.
         */
        data? : string;
    }
    "#,
}

try_from! ( args: IRetainContextRequest, RetainContextRequest, {
    let name = args.get_string("name")?;
    let data = args.try_get_string("data")?;
    // Prevent OOM/DoS from untrusted JS input (hex-decoding allocates Vec of size ~len/2).
    const MAX_RETAINED_CONTEXT_BYTES: usize = 1024 * 1024; // 1 MiB
    let data = data
        .map(|data| {
            if data.len() > MAX_RETAINED_CONTEXT_BYTES.saturating_mul(2) {
                return Err(Error::custom(format!("data is too large ({} chars)", data.len())));
            }
            Vec::<u8>::from_hex(data.as_str()).map_err(|e| Error::custom(format!("data: {e}")))
        })
        .transpose()?;
    Ok(RetainContextRequest { name, data })
});

declare! {
    IRetainContextResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IRetainContextResponse {
    }
    "#,
}

try_from! ( _args: RetainContextResponse, IRetainContextResponse, {
    Ok(IRetainContextResponse::default())
});

// ---

declare! {
    IWalletEnumerateRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IWalletEnumerateRequest { }
    "#,
}

try_from! ( _args: IWalletEnumerateRequest, WalletEnumerateRequest, {
    Ok(WalletEnumerateRequest { })
});

declare! {
    IWalletEnumerateResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IWalletEnumerateResponse {
        walletDescriptors: WalletDescriptor[];
    }
    "#,
}

try_from! ( args: WalletEnumerateResponse, IWalletEnumerateResponse, {
    let response = IWalletEnumerateResponse::default();
    let wallet_descriptors = Array::from_iter(args.wallet_descriptors.into_iter().map(JsValue::from));
    response.set("walletDescriptors", &JsValue::from(&wallet_descriptors))?;
    Ok(response)
});

// ---

declare! {
    IWalletCreateRequest,
    r#"
    /**
     * 
     * If filename is not supplied, the filename will be derived from the wallet title.
     * If both wallet title and filename are not supplied, the wallet will be create
     * with the default filename `kaspa`.
     * 
     * @category Wallet API
     */
    export interface IWalletCreateRequest {
        /** Wallet encryption secret */
        walletSecret: string;
        /** Optional wallet title */
        title?: string;
        /** Optional wallet filename */
        filename?: string;
        /** Optional user hint */
        userHint?: string;
        /** 
         * Overwrite wallet data if the wallet with the same filename already exists.
         * (Use with caution!)
         */
        overwriteWalletStorage?: boolean;
    }
    "#,
}

// TODO
try_from! ( args: IWalletCreateRequest, WalletCreateRequest, {

    let wallet_secret = args.get_secret("walletSecret")?;
    let title = args.try_get_string("title")?;
    let filename = args.try_get_string("filename")?;
    let user_hint = args.try_get_string("userHint")?.map(Hint::from);
    let encryption_kind = EncryptionKind::default();
    let overwrite_wallet_storage = args.try_get_bool("overwriteWalletStorage")?.unwrap_or(false);

    let wallet_args = WalletCreateArgs {
        title,
        filename,
        user_hint,
        encryption_kind,
        overwrite_wallet_storage,
    };

    Ok(WalletCreateRequest { wallet_secret, wallet_args })
});

declare! {
    IWalletCreateResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IWalletCreateResponse {
        walletDescriptor: IWalletDescriptor;
        storageDescriptor: IStorageDescriptor;
    }
    "#,
}

try_from! ( args: WalletCreateResponse, IWalletCreateResponse, {
    Ok(to_value(&args)?.into())
});

// ---

// ---
// NOTE: `legacy_accounts` are disabled in JS API
declare! {
    IWalletOpenRequest,
    r#"
    /**
     * 
     * @category Wallet API
     */
    export interface IWalletOpenRequest {
        walletSecret: string;
        filename?: string;
        accountDescriptors: boolean;
    }
    "#,
}

try_from! ( args: IWalletOpenRequest, WalletOpenRequest, {
    let wallet_secret = args.get_secret("walletSecret")?;
    let filename = args.try_get_string("filename")?;
    let account_descriptors = args.get_value("accountDescriptors")?.as_bool().unwrap_or(false);

    Ok(WalletOpenRequest { wallet_secret, filename, account_descriptors, legacy_accounts: None })
});

declare! {
    IWalletOpenResponse,
    r#"
    /**
     * 
     * 
     * @category Wallet API
     */
    export interface IWalletOpenResponse {
        accountDescriptors: IAccountDescriptor[];
    }
    "#  
}

try_from!(args: WalletOpenResponse, IWalletOpenResponse, {
    let response = IWalletOpenResponse::default();
    if let Some(account_descriptors) = args.account_descriptors {
        let account_descriptors = account_descriptors.into_iter().map(IAccountDescriptor::try_from).collect::<Result<Vec<IAccountDescriptor>>>()?;
        response.set("accountDescriptors", &Array::from_iter(account_descriptors.into_iter()))?;
    }
    Ok(response)
});

// ---

declare! {
    IWalletCloseRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IWalletCloseRequest { }
    "#,
}

try_from! ( _args: IWalletCloseRequest, WalletCloseRequest, {
    Ok(WalletCloseRequest { })
});

declare! {
    IWalletCloseResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IWalletCloseResponse { }
    "#,
}

try_from! ( _args: WalletCloseResponse, IWalletCloseResponse, {
    Ok(IWalletCloseResponse::default())
});

// ---

declare! {
    IWalletReloadRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IWalletReloadRequest {
        /**
         * Reactivate accounts that are active before the reload.
         */
        reactivate: boolean;
    }
    "#,
}

try_from! ( args: IWalletReloadRequest, WalletReloadRequest, {
    let reactivate = args.get_bool("reactivate")?;
    Ok(WalletReloadRequest { reactivate })
});

declare! {
    IWalletReloadResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IWalletReloadResponse { }
    "#,
}

try_from! ( _args: WalletReloadResponse, IWalletReloadResponse, {
    Ok(IWalletReloadResponse::default())
});

// ---

declare! {
    IWalletChangeSecretRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IWalletChangeSecretRequest {
        oldWalletSecret: string;
        newWalletSecret: string;
    }
    "#,
}

try_from! ( args: IWalletChangeSecretRequest, WalletChangeSecretRequest, {
    let old_wallet_secret = args.get_secret("oldWalletSecret")?;
    let new_wallet_secret = args.get_secret("newWalletSecret")?;
    Ok(WalletChangeSecretRequest { old_wallet_secret, new_wallet_secret })
});

declare! {
    IWalletChangeSecretResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IWalletChangeSecretResponse { }
    "#,
}

try_from! ( _args: WalletChangeSecretResponse, IWalletChangeSecretResponse, {
    Ok(IWalletChangeSecretResponse::default())
});

// ---

declare! {
    IWalletExportRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IWalletExportRequest {
        walletSecret: string;
        includeTransactions: boolean;
    }
    "#,
}

try_from! ( args: IWalletExportRequest, WalletExportRequest, {
    let wallet_secret = args.get_secret("walletSecret")?;
    let include_transactions = args.get_bool("includeTransactions")?;
    Ok(WalletExportRequest { wallet_secret, include_transactions })
});

declare! {
    IWalletExportResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IWalletExportResponse {
        walletData: HexString;
    }
    "#,
}

// TODO
try_from! ( args: WalletExportResponse, IWalletExportResponse, {
    let response = IWalletExportResponse::default();
    response.set("walletData", &JsValue::from_str(&args.wallet_data.to_hex()))?;
    Ok(response)
});

// ---

declare! {
    IWalletImportRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IWalletImportRequest {
        walletSecret: string;
        walletData: HexString | Uint8Array;
    }
    "#,
}

try_from! ( args: IWalletImportRequest, WalletImportRequest, {
    let wallet_secret = args.get_secret("walletSecret")?;
    let wallet_data = args.get_vec_u8("walletData").map_err(|err|Error::custom(format!("walletData: {err}")))?;
    Ok(WalletImportRequest { wallet_secret, wallet_data })
});

declare! {
    IWalletImportResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IWalletImportResponse { }
    "#,
}

try_from! ( _args: WalletImportResponse, IWalletImportResponse, {
    Ok(IWalletImportResponse::default())
});

// ---

// Delegations (Iteration 4)
declare! {
    IDelegationCreateRequest,
    r#"
    /**
     * Create delegation linking stealth account to master anchor.
     *
     * @category Wallet API
     */
    export interface IDelegationCreateRequest {
        walletSecret: string;
        masterAnchor: string;
        stealthAccountId: string;
        validForDaa?: number;
    }
    "#,
}

try_from! ( args: IDelegationCreateRequest, DelegationCreateRequest, {
    let wallet_secret = args.get_secret("walletSecret")?;
    let master_anchor = args.get_string("masterAnchor")?;
    let stealth_account_id = AccountId::from_hex(args.get_string("stealthAccountId")?.as_str())?;
    let valid_for_daa = js_value_to_optional_u64(args.try_get_value("validForDaa")?.unwrap_or(JsValue::UNDEFINED), "validForDaa")?;
    Ok(DelegationCreateRequest { wallet_secret, master_anchor, stealth_account_id, valid_for_daa })
});

declare! {
    IDelegationCreateResponse,
    r#"
    /**
     * Delegation id created.
     *
     * @category Wallet API
     */
    export interface IDelegationCreateResponse {
        delegationId: number;
    }
    "#,
}

try_from! ( args: DelegationCreateResponse, IDelegationCreateResponse, {
    let response = IDelegationCreateResponse::default();
    response.set("delegationId", &JsValue::from_f64(args.delegation_id as f64))?;
    Ok(response)
});

declare! {
    IDelegationListRequest,
    r#"
    /**
     * List delegations for master anchor.
     *
     * @category Wallet API
     */
    export interface IDelegationListRequest {
        masterAnchor: string;
    }
    "#,
}

try_from! ( args: IDelegationListRequest, DelegationListRequest, {
    let master_anchor = args.get_string("masterAnchor")?;
    Ok(DelegationListRequest { master_anchor })
});

declare! {
    IDelegationListResponse,
    r#"
    /**
     * Delegations list.
     *
     * @category Wallet API
     */
    export interface IDelegationListResponse {
        delegations: any[];
    }
    "#,
}

try_from! ( args: DelegationListResponse, IDelegationListResponse, {
    let response = IDelegationListResponse::default();
    response.set("delegations", &to_value(&args.delegations)?)?;
    Ok(response)
});

declare! {
    IDelegationRevokeRequest,
    r#"
    /**
     * Revoke delegation by id.
     *
     * @category Wallet API
     */
    export interface IDelegationRevokeRequest {
        walletSecret: string;
        delegationId: number;
    }
    "#,
}

try_from! ( args: IDelegationRevokeRequest, DelegationRevokeRequest, {
    let wallet_secret = args.get_secret("walletSecret")?;
    let delegation_id = js_value_to_optional_u64(args.get_value("delegationId")?, "delegationId")?.ok_or(Error::InvalidArgument("delegationId required".into()))?;
    Ok(DelegationRevokeRequest { wallet_secret, delegation_id })
});

declare! {
    IDelegationRevokeResponse,
    r#"
    /**
     * Delegation revoked.
     *
     * @category Wallet API
     */
    export interface IDelegationRevokeResponse { }
    "#,
}

try_from! ( _args: DelegationRevokeResponse, IDelegationRevokeResponse, {
    Ok(IDelegationRevokeResponse::default())
});

// ---
// Master delegation (Iteration 6)

declare! {
    IMasterDelegationHeader,
    r#"
    /**
     * Signable delegation header (no signature).
     * @category Wallet API
     */
    export interface IMasterDelegationHeader {
        version: number;
        level: number;
        anchor: HexString;
        accountId: string;
        spendPubkey: HexString;
        scanPubkey: HexString;
        validFromDaa: number;
        validUntilDaa?: number;
        nonce: number;
        status: any;
    }
    "#,
}

try_from! ( args: IMasterDelegationHeader, DelegationRecordHeaderV1, {
    let anchor_hex = args.get_string("anchor")?;
    let spend_hex = args.get_string("spendPubkey")?;
    let scan_hex = args.get_string("scanPubkey")?;
    let anchor = {
        let mut out = [0u8; 32];
        hex_decode(anchor_hex.as_bytes(), &mut out).map_err(|e|Error::custom(format!("anchor: {e}")))?;
        out
    };
    let spend_pubkey = {
        let mut out = [0u8; 32];
        hex_decode(spend_hex.as_bytes(), &mut out).map_err(|e|Error::custom(format!("spendPubkey: {e}")))?;
        out
    };
    let scan_pubkey = {
        let mut out = [0u8; 32];
        hex_decode(scan_hex.as_bytes(), &mut out).map_err(|e|Error::custom(format!("scanPubkey: {e}")))?;
        out
    };
    let version = args
        .try_get_value("version")?
        .map(|v| js_value_to_optional_u8(v, "version"))
        .transpose()?
        .flatten()
        .unwrap_or(1);
    let level = args
        .try_get_value("level")?
        .map(|v| js_value_to_optional_u8(v, "level"))
        .transpose()?
        .flatten()
        .unwrap_or(2);

    let valid_from_daa = js_value_to_optional_u64(args.get_value("validFromDaa")?, "validFromDaa")?
        .ok_or_else(|| Error::InvalidArgument("validFromDaa is required".to_string()))?;
    let nonce = js_value_to_optional_u64(args.get_value("nonce")?, "nonce")?
        .ok_or_else(|| Error::InvalidArgument("nonce is required".to_string()))?;
    let valid_until_daa = args
        .try_get_value("validUntilDaa")?
        .map(|v| js_value_to_optional_u64(v, "validUntilDaa"))
        .transpose()?
        .flatten();

    Ok(DelegationRecordHeaderV1 {
        version,
        level,
        anchor,
        account_id: args.get_account_id("accountId")?,
        spend_pubkey,
        scan_pubkey,
        valid_from_daa,
        valid_until_daa,
        nonce,
        status: serde_wasm_bindgen::from_value(args.get_value("status")?).map_err(|e|Error::custom(format!("status: {e}")))?,
    })
});

try_from! ( args: DelegationRecordHeaderV1, IMasterDelegationHeader, {
    let obj = IMasterDelegationHeader::default();
    obj.set("version", &JsValue::from_f64(args.version as f64))?;
    obj.set("level", &JsValue::from_f64(args.level as f64))?;
    obj.set("anchor", &JsValue::from_str(&hex_string(&args.anchor)))?;
    obj.set("accountId", &JsValue::from_str(&args.account_id.to_string()))?;
    obj.set("spendPubkey", &JsValue::from_str(&hex_string(&args.spend_pubkey)))?;
    obj.set("scanPubkey", &JsValue::from_str(&hex_string(&args.scan_pubkey)))?;
    obj.set("validFromDaa", &JsValue::from_f64(args.valid_from_daa as f64))?;
    if let Some(v) = args.valid_until_daa {
        obj.set("validUntilDaa", &JsValue::from_f64(v as f64))?;
    }
    obj.set("nonce", &JsValue::from_f64(args.nonce as f64))?;
    obj.set("status", &serde_wasm_bindgen::to_value(&args.status)?)?;
    Ok(obj)
});

declare! {
    IMasterDelegationTarget,
    r#"
    /**
     * Delegation target descriptor for offline builders.
     * @category Wallet API
     */
    export interface IMasterDelegationTarget {
        accountId: string;
        validFromDaa?: number;
        validUntilDaa?: number;
        nonceHint?: number;
        status?: any;
    }
    "#,
}

try_from! ( args: IMasterDelegationTarget, MasterDelegationTarget, {
    Ok(MasterDelegationTarget {
        account_id: args.get_account_id("accountId")?,
        valid_from_daa: args
            .try_get_value("validFromDaa")?
            .map(|v| js_value_to_optional_u64(v, "validFromDaa"))
            .transpose()?
            .flatten(),
        valid_until_daa: args
            .try_get_value("validUntilDaa")?
            .map(|v| js_value_to_optional_u64(v, "validUntilDaa"))
            .transpose()?
            .flatten(),
        nonce_hint: args
            .try_get_value("nonceHint")?
            .map(|v| js_value_to_optional_u64(v, "nonceHint"))
            .transpose()?
            .flatten(),
        status: args
            .try_get_value("status")?
            .and_then(|v| serde_wasm_bindgen::from_value(v).ok()),
    })
});

try_from! ( args: MasterDelegationTarget, IMasterDelegationTarget, {
    let obj = IMasterDelegationTarget::default();
    obj.set("accountId", &JsValue::from_str(&args.account_id.to_string()))?;
    if let Some(v) = args.valid_from_daa {
        obj.set("validFromDaa", &JsValue::from_f64(v as f64))?;
    }
    if let Some(v) = args.valid_until_daa {
        obj.set("validUntilDaa", &JsValue::from_f64(v as f64))?;
    }
    if let Some(v) = args.nonce_hint {
        obj.set("nonceHint", &JsValue::from_f64(v as f64))?;
    }
    if let Some(status) = args.status.as_ref() {
        obj.set("status", &serde_wasm_bindgen::to_value(status)?)?;
    }
    Ok(obj)
});

declare! {
    IMasterDelegationBuildRequest,
    r#"
    /**
     * Build offline delegation request (signable).
     * @category Wallet API
     */
    export interface IMasterDelegationBuildRequest {
        walletSecret: string;
        masterAnchor?: HexString;
        masterLevel?: number;
        networkId?: NetworkId | string;
        targets: IMasterDelegationTarget[];
        createdAtUnixtime?: number;
    }
    "#,
}

try_from! ( args: IMasterDelegationBuildRequest, MasterDelegationBuildRequest, {
    let wallet_secret = args.get_secret("walletSecret")?;
    let master_anchor = args.try_get_string("masterAnchor")?;
    let master_level = args
        .try_get_value("masterLevel")?
        .map(|v| js_value_to_optional_u8(v, "masterLevel"))
        .transpose()?
        .flatten();
    let network_id = args.try_get::<NetworkId>("networkId")?;
    let targets: Vec<MasterDelegationTarget> =
        serde_wasm_bindgen::from_value(args.get_value("targets")?).map_err(|e|Error::custom(format!("targets: {e}")))?;
    let created_at_unixtime = args
        .try_get_value("createdAtUnixtime")?
        .map(|v| js_value_to_optional_u64(v, "createdAtUnixtime"))
        .transpose()?
        .flatten();
    Ok(MasterDelegationBuildRequest { wallet_secret, master_anchor, master_level, network_id, targets, created_at_unixtime })
});

declare! {
    IMasterDelegationBuildResponse,
    r#"
    /**
     * Built delegation request body plus JSON representation.
     * @category Wallet API
     */
    export interface IMasterDelegationBuildResponse {
        request: IMasterDelegationRequest;
        requestJson: string;
    }
    "#,
}

try_from! ( args: MasterDelegationBuildResponse, IMasterDelegationBuildResponse, {
    let obj = IMasterDelegationBuildResponse::default();
    obj.set("request", &serde_wasm_bindgen::to_value(&args.request)?)?;
    obj.set("requestJson", &JsValue::from_str(&args.request_json))?;
    Ok(obj)
});

declare! {
    IMasterDelegationRequest,
    r#"
    /**
     * Delegation request body (signable).
     * @category Wallet API
     */
    export interface IMasterDelegationRequest {
        version: number;
        masterAnchor: HexString;
        masterLevel: number;
        networkId: NetworkId | string;
        delegations: IMasterDelegationHeader[];
        createdAtUnixtime: number;
        requestId: HexString;
    }
    "#,
}

try_from! ( args: IMasterDelegationRequest, MasterDelegationRequestBodyV1, {
    let anchor_hex = args.get_string("masterAnchor")?;
    let request_id_hex = args.get_string("requestId")?;
    let mut anchor = [0u8; 32];
    hex_decode(anchor_hex.as_bytes(), &mut anchor).map_err(|e|Error::custom(format!("masterAnchor: {e}")))?;
    let mut request_id = [0u8; 32];
    hex_decode(request_id_hex.as_bytes(), &mut request_id).map_err(|e|Error::custom(format!("requestId: {e}")))?;
    let version = js_value_to_optional_u8(args.get_value("version")?, "version")?
        .ok_or_else(|| Error::InvalidArgument("version is required".to_string()))?;
    let master_level = js_value_to_optional_u8(args.get_value("masterLevel")?, "masterLevel")?
        .ok_or_else(|| Error::InvalidArgument("masterLevel is required".to_string()))?;
    let created_at_unixtime = js_value_to_optional_u64(args.get_value("createdAtUnixtime")?, "createdAtUnixtime")?
        .ok_or_else(|| Error::InvalidArgument("createdAtUnixtime is required".to_string()))?;

    Ok(MasterDelegationRequestBodyV1 {
        version,
        master_anchor: anchor,
        master_level,
        network_id: args.get_network_id("networkId")?,
        delegations: serde_wasm_bindgen::from_value(args.get_value("delegations")?)
            .map_err(|e|Error::custom(format!("delegations: {e}")))?,
        created_at_unixtime,
        request_id,
    })
});

try_from! ( args: MasterDelegationRequestBodyV1, IMasterDelegationRequest, {
    let obj = IMasterDelegationRequest::default();
    obj.set("version", &JsValue::from_f64(args.version as f64))?;
    obj.set("masterAnchor", &JsValue::from_str(&hex_string(&args.master_anchor)))?;
    obj.set("masterLevel", &JsValue::from_f64(args.master_level as f64))?;
    obj.set("networkId", &args.network_id.into())?;
    obj.set("delegations", &serde_wasm_bindgen::to_value(&args.delegations)?)?;
    obj.set("createdAtUnixtime", &JsValue::from_f64(args.created_at_unixtime as f64))?;
    obj.set("requestId", &JsValue::from_str(&hex_string(&args.request_id)))?;
    Ok(obj)
});

declare! {
    IMasterDelegationResponse,
    r#"
    /**
     * Signed delegation response body.
     * @category Wallet API
     */
    export interface IMasterDelegationResponse {
        version: number;
        masterAnchor: HexString;
        masterLevel: number;
        requestId: HexString;
        delegations: any[];
        authorizationSignature: string;
    }
    "#,
}

try_from! ( args: IMasterDelegationResponse, MasterDelegationResponseBodyV1, {
    let anchor_hex = args.get_string("masterAnchor")?;
    let request_hex = args.get_string("requestId")?;
    let mut anchor = [0u8; 32];
    hex_decode(anchor_hex.as_bytes(), &mut anchor).map_err(|e|Error::custom(format!("masterAnchor: {e}")))?;
    let mut request_id = [0u8; 32];
    hex_decode(request_hex.as_bytes(), &mut request_id).map_err(|e|Error::custom(format!("requestId: {e}")))?;
    let version = js_value_to_optional_u8(args.get_value("version")?, "version")?
        .ok_or_else(|| Error::InvalidArgument("version is required".to_string()))?;
    let master_level = js_value_to_optional_u8(args.get_value("masterLevel")?, "masterLevel")?
        .ok_or_else(|| Error::InvalidArgument("masterLevel is required".to_string()))?;
    let authorization_signature = if version == DELEGATION_AUTHORIZED_RESPONSE_VERSION {
        serde_base64_bytes::deserialize(serde_wasm_bindgen::Deserializer::from(args.get_value("authorizationSignature")?))
            .map_err(|e| Error::custom(format!("authorizationSignature: {e}")))?
    } else {
        Vec::new()
    };

    Ok(MasterDelegationResponseBodyV1 {
        version,
        master_anchor: anchor,
        master_level,
        request_id,
        delegations: serde_wasm_bindgen::from_value(args.get_value("delegations")?).map_err(|e|Error::custom(format!("delegations: {e}")))?,
        authorization_signature,
    })
});

try_from! ( args: MasterDelegationResponseBodyV1, IMasterDelegationResponse, {
    let obj = IMasterDelegationResponse::default();
    obj.set("version", &JsValue::from_f64(args.version as f64))?;
    obj.set("masterAnchor", &JsValue::from_str(&hex_string(&args.master_anchor)))?;
    obj.set("masterLevel", &JsValue::from_f64(args.master_level as f64))?;
    obj.set("requestId", &JsValue::from_str(&hex_string(&args.request_id)))?;
    obj.set("delegations", &serde_wasm_bindgen::to_value(&args.delegations)?)?;
    obj.set(
        "authorizationSignature",
        &serde_base64_bytes::serialize(&args.authorization_signature, &serde_wasm_bindgen::Serializer::new())?,
    )?;
    Ok(obj)
});

declare! {
    IMasterDelegationApplyRequest,
    r#"
    /**
     * Apply signed delegation response.
     * @category Wallet API
     */
    export interface IMasterDelegationApplyRequest {
        walletSecret: string;
        request: IMasterDelegationRequest;
        response: IMasterDelegationResponse;
        forceNetworkMismatch?: boolean;
    }
    "#,
}

try_from! ( args: IMasterDelegationApplyRequest, MasterDelegationApplyRequest, {
    let wallet_secret = args.get_secret("walletSecret")?;
    let request: MasterDelegationRequestBodyV1 =
        serde_wasm_bindgen::from_value(args.get_value("request")?).map_err(|e|Error::custom(format!("request: {e}")))?;
    let response: MasterDelegationResponseBodyV1 =
        serde_wasm_bindgen::from_value(args.get_value("response")?).map_err(|e|Error::custom(format!("response: {e}")))?;
    let force_network_mismatch = args.try_get_bool("forceNetworkMismatch")?.unwrap_or(false);
    Ok(MasterDelegationApplyRequest { wallet_secret, request, response, force_network_mismatch })
});

declare! {
    IMasterDelegationApplyResponse,
    r#"
    /**
     * Apply result.
     * @category Wallet API
     */
    export interface IMasterDelegationApplyResponse {
        applied: number;
        skipped: number;
        missingAccounts: string[];
    }
    "#,
}

try_from! ( args: MasterDelegationApplyResponse, IMasterDelegationApplyResponse, {
    let obj = IMasterDelegationApplyResponse::default();
    obj.set("applied", &JsValue::from_f64(args.applied as f64))?;
    obj.set("skipped", &JsValue::from_f64(args.skipped as f64))?;
    let accounts: js_sys::Array = args.missing_accounts.iter().map(|id| JsValue::from_str(&id.to_string())).collect();
    obj.set("missingAccounts", &accounts.into())?;
    Ok(obj)
});

declare! {
    IMasterDelegationSignRequest,
    r#"
    /**
     * Sign delegation request offline using master key.
     * @category Wallet API
     */
    export interface IMasterDelegationSignRequest {
        walletSecret: string;
        request: IMasterDelegationRequest;
        forceNetworkMismatch?: boolean;
    }
    "#,
}

try_from! ( args: IMasterDelegationSignRequest, MasterDelegationSignRequest, {
    let wallet_secret = args.get_secret("walletSecret")?;
    let request: MasterDelegationRequestBodyV1 =
        serde_wasm_bindgen::from_value(args.get_value("request")?).map_err(|e|Error::custom(format!("request: {e}")))?;
    let force_network_mismatch = args.try_get_bool("forceNetworkMismatch")?.unwrap_or(false);
    Ok(MasterDelegationSignRequest { wallet_secret, request, force_network_mismatch })
});

declare! {
    IMasterDelegationSignResponse,
    r#"
    /**
     * Signed delegation response JSON and parsed body.
     * @category Wallet API
     */
    export interface IMasterDelegationSignResponse {
        response: IMasterDelegationResponse;
        responseJson: string;
    }
    "#,
}

try_from! ( args: MasterDelegationSignResponse, IMasterDelegationSignResponse, {
    let obj = IMasterDelegationSignResponse::default();
    obj.set("response", &serde_wasm_bindgen::to_value(&args.response)?)?;
    obj.set("responseJson", &JsValue::from_str(&args.response_json))?;
    Ok(obj)
});

// ---

declare! {
    IPrvKeyDataEnumerateRequest,
    r#"
    /**
     * 
     * 
     * @category Wallet API
     */
    export interface IPrvKeyDataEnumerateRequest { }
    "#,
}

try_from! ( _args: IPrvKeyDataEnumerateRequest, PrvKeyDataEnumerateRequest, {
    Ok(PrvKeyDataEnumerateRequest { })
});

declare! {
    IPrvKeyDataEnumerateResponse,
    r#"
    /**
     * 
     * Response returning a list of private key ids, their optional names and properties.
     * 
     * @see {@link IPrvKeyDataInfo}
     * @category Wallet API
     */
    export interface IPrvKeyDataEnumerateResponse {
        prvKeyDataList: IPrvKeyDataInfo[],
    }
    "#,
}

try_from! ( args: PrvKeyDataEnumerateResponse, IPrvKeyDataEnumerateResponse, {
    Ok(to_value(&args)?.into())
});

// ---

declare! {
    IPrvKeyDataCreateRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IPrvKeyDataCreateRequest {
        /** Wallet encryption secret */
        walletSecret: string;
        /** Optional name of the private key */
        name? : string;
        /** 
         * Optional key secret (BIP39 passphrase).
         * 
         * If supplied, all operations requiring access 
         * to the key will require the `paymentSecret` 
         * to be provided.
         */
        paymentSecret? : string;
        /** BIP39 mnemonic phrase (12 or 24 words) if kind is mnemonic */
        mnemonic? : string;
        /** Secret key if kind is secretKey */
        secretKey? : string;
        /** Kind of the private key data */
        kind : "mnemonic" | "secretKey";
    }
    "#,
}

try_from! ( args: IPrvKeyDataCreateRequest, PrvKeyDataCreateRequest, {
    let wallet_secret = args.get_secret("walletSecret")?;
    let name = args.try_get_string("name")?;
    let payment_secret = args.try_get_secret("paymentSecret")?;
    let kind = args.get_string("kind")?;
    let (secret, kind) = match kind.as_str() {
        "mnemonic" => (args.get_secret("mnemonic")?, PrvKeyDataVariantKind::Mnemonic),
        "secretKey" => {
            let mut hex_key = args.get_string("secretKey")?;
            let mut secret = [0u8; 32];
            faster_hex::hex_decode(hex_key.as_bytes(), &mut secret).map_err(|err|Error::custom(format!("secretKey: {err}")))?;
            hex_key.zeroize();
            let secret = Secret::new(secret.to_vec());
            (secret, PrvKeyDataVariantKind::SecretKey)
        },
        _ => return Err(Error::custom("Invalid kind, supported: mnemonic, secretKey".to_string())),
    };

    //log_info!("secret: {:?}", secret);

    let prv_key_data_args = PrvKeyDataCreateArgs {
        name,
        payment_secret,
        kind,
        secret,
    };

    Ok(PrvKeyDataCreateRequest { wallet_secret, prv_key_data_args })
});

// TODO
declare! {
    IPrvKeyDataCreateResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IPrvKeyDataCreateResponse {
        prvKeyDataId: HexString;
    }
    "#,
}

try_from!(args: PrvKeyDataCreateResponse, IPrvKeyDataCreateResponse, {
    Ok(to_value(&args)?.into())
});

// ---

declare! {
    IPrvKeyDataRemoveRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IPrvKeyDataRemoveRequest {
        walletSecret: string;
        prvKeyDataId: HexString;
    }
    "#,
}

try_from! ( args: IPrvKeyDataRemoveRequest, PrvKeyDataRemoveRequest, {
    let wallet_secret = args.get_secret("walletSecret")?;
    let prv_key_data_id = args.get_prv_key_data_id("prvKeyDataId")?;
    Ok(PrvKeyDataRemoveRequest { wallet_secret, prv_key_data_id })
});

declare! {
    IPrvKeyDataRemoveResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IPrvKeyDataRemoveResponse { }
    "#,
}

// TODO
try_from! ( _args: PrvKeyDataRemoveResponse, IPrvKeyDataRemoveResponse, {
    Ok(IPrvKeyDataRemoveResponse::default())
});

// ---

declare! {
    IPrvKeyDataGetRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IPrvKeyDataGetRequest {
        walletSecret: string;
        prvKeyDataId: HexString;
    }
    "#,
}

try_from! ( args: IPrvKeyDataGetRequest, PrvKeyDataGetRequest, {
    let wallet_secret = args.get_secret("walletSecret")?;
    let prv_key_data_id = args.get_prv_key_data_id("prvKeyDataId")?;
    Ok(PrvKeyDataGetRequest { wallet_secret, prv_key_data_id })
});

declare! {
    IPrvKeyDataGetResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IPrvKeyDataGetResponse {
        // prvKeyData: PrvKeyData,
    }
    "#,
}

// TODO
try_from! ( _args: PrvKeyDataGetResponse, IPrvKeyDataGetResponse, {
    todo!();
    // let response = IPrvKeyDataGetResponse::default();
    // Ok(response)
});

// ---

declare! {
    IMasterAnchorListRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IMasterAnchorListRequest { }
    "#,
}

try_from!(_args: IMasterAnchorListRequest, MasterAnchorListRequest, {
    Ok(MasterAnchorListRequest {})
});

declare! {
    IMasterAnchorInfo,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IMasterAnchorInfo {
        id: HexString;
        anchor?: HexString;
        level?: number;
        isEncrypted: boolean;
    }
    "#,
}

declare! {
    IMasterAnchorListResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IMasterAnchorListResponse {
        anchors: IMasterAnchorInfo[];
    }
    "#,
}

try_from!(args: MasterAnchorListResponse, IMasterAnchorListResponse, {
    Ok(to_value(&args)?.into())
});

// ---

declare! {
    IMasterSeedExportRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IMasterSeedExportRequest {
        walletSecret: string;
        masterId: HexString;
        confirmation: string;
    }
    "#,
}

try_from! ( args: IMasterSeedExportRequest, MasterSeedExportRequest, {
    let wallet_secret = args.get_secret("walletSecret")?;
    let master_id = args.get_prv_key_data_id("masterId")?;
    let confirmation = args.get_string("confirmation")?;
    Ok(MasterSeedExportRequest { wallet_secret, master_id, confirmation })
});

declare! {
    IMasterSeedExportResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IMasterSeedExportResponse {
        seedHex: HexString;
    }
    "#,
}

try_from!(args: MasterSeedExportResponse, IMasterSeedExportResponse, {
    Ok(to_value(&args)?.into())
});

// ---

declare! {
    IAccountsEnumerateRequest,
    r#"
    /**
     * 
     * 
     * @category Wallet API
     */
    export interface IAccountsEnumerateRequest { }
    "#,
}

try_from!(_args: IAccountsEnumerateRequest, AccountsEnumerateRequest, {
    Ok(AccountsEnumerateRequest { })
});

declare! {
    IAccountsEnumerateResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsEnumerateResponse {
        accountDescriptors: IAccountDescriptor[];
    }
    "#,
}

// TODO
try_from! ( args: AccountsEnumerateResponse, IAccountsEnumerateResponse, {
    let response = IAccountsEnumerateResponse::default();
    let account_descriptors = args.account_descriptors.into_iter().map(IAccountDescriptor::try_from).collect::<Result<Vec<IAccountDescriptor>>>()?;
    response.set("accountDescriptors", &Array::from_iter(account_descriptors.into_iter()))?;
    Ok(response)
});

// ---

declare! {
    IAccountsRenameRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsRenameRequest {
        accountId: string;
        name?: string;
        walletSecret: string;
    }
    "#,
}

try_from! ( args: IAccountsRenameRequest, AccountsRenameRequest, {
    let account_id = args.get_account_id("accountId")?;
    let name = args.try_get_string("name")?;
    let wallet_secret = args.get_secret("walletSecret")?;
    Ok(AccountsRenameRequest { account_id, name, wallet_secret })
});

declare! {
    IAccountsRenameResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsRenameResponse { }
    "#,
}

try_from! ( _args: AccountsRenameResponse, IAccountsRenameResponse, {
    Ok(IAccountsRenameResponse::default())
});

// ---

// TODO
declare! {
    IAccountsDiscoveryRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsDiscoveryRequest {
        discoveryKind: AccountsDiscoveryKind,
        accountScanExtent: number,
        addressScanExtent: number,
        bip39_passphrase?: string,
        bip39_mnemonic: string,
    }
    "#,
}

// TODO
try_from! (args: IAccountsDiscoveryRequest, AccountsDiscoveryRequest, {

    let discovery_kind = args.get_value("discoveryKind")?;
    let discovery_kind = if let Some(discovery_kind) = discovery_kind.as_string() {
        discovery_kind.parse()?
    } else {
        AccountsDiscoveryKind::try_enum_from(&discovery_kind)?
    };
    let account_scan_extent = args.get_u32("accountScanExtent")?;
    let address_scan_extent = args.get_u32("addressScanExtent")?;
    let bip39_passphrase = args.try_get_secret("bip39_passphrase")?;
    let bip39_mnemonic = args.get_secret("bip39_mnemonic")?;

    Ok(AccountsDiscoveryRequest {
        discovery_kind,
        account_scan_extent,
        address_scan_extent,
        bip39_passphrase,
        bip39_mnemonic,
    })
});

declare! {
    IAccountsDiscoveryResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsDiscoveryResponse {
        lastAccountIndexFound : number;
    }
    "#,
}

try_from! ( args: AccountsDiscoveryResponse, IAccountsDiscoveryResponse, {
    Ok(to_value(&args)?.into())
});

// ---

declare! {
    IAccountsCreateRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export type IAccountsCreateRequest = {
        walletSecret: string;
        type: "bip32";
        accountName:string;
        accountIndex?:number;
        prvKeyDataId:string;
        paymentSecret?:string;
    } | {
        walletSecret: string;
        type: "kaspa-keypair-standard";
        accountName:string;
        prvKeyDataId:string;
        paymentSecret?:string;
        ecdsa?:boolean;
    } | {
        walletSecret: string;
        type: "kaspa-stealth";
        accountName?:string;
        accountIndex?:number;
        prvKeyDataId:string;
        paymentSecret?:string;
    };

    //   |{
    //     walletSecret: string;
    //     type: "bip32-readonly";
    //     accountName:string;
    //     accountIndex?:number;
    //     pubkey:HexString;
    //     paymentSecret?:string;
    //  }
    "#,
}

try_from! (args: IAccountsCreateRequest, AccountsCreateRequest, {
    let wallet_secret = args.get_secret("walletSecret")?;

    let kind = AccountKind::try_from(args.try_get_value("type")?.ok_or(Error::custom("type is required"))?)?;

    let account_create_args = match kind.as_str() {
        crate::account::BIP32_ACCOUNT_KIND => {
            let prv_key_data_args = PrvKeyDataArgs {
                prv_key_data_id: args.try_get_prv_key_data_id("prvKeyDataId")?.ok_or(Error::custom("prvKeyDataId is required"))?,
                payment_secret: args.try_get_secret("paymentSecret")?,
            };

            let account_args = AccountCreateArgsBip32 {
                account_name: args.try_get_string("accountName")?,
                account_index: args.get_u64("accountIndex").ok(),
            };

            AccountCreateArgs::Bip32 { prv_key_data_args, account_args }

        }
        crate::account::KEYPAIR_ACCOUNT_KIND => {
            AccountCreateArgs::Keypair {
                prv_key_data_id: args.try_get_prv_key_data_id("prvKeyDataId")?.ok_or(Error::custom("prvKeyDataId is required"))?,
                account_name: args.try_get_string("accountName")?,
                ecdsa: args.get_bool("ecdsa").unwrap_or(false),
            }
        }
        crate::account::STEALTH_ACCOUNT_KIND => {
            let prv_key_data_args = PrvKeyDataArgs {
                prv_key_data_id: args.try_get_prv_key_data_id("prvKeyDataId")?.ok_or(Error::custom("prvKeyDataId is required"))?,
                payment_secret: args.try_get_secret("paymentSecret")?,
            };
            AccountCreateArgs::Stealth {
                prv_key_data_args,
                account_name: args.try_get_string("accountName")?,
                account_index: args.get_u64("accountIndex").ok(),
            }
        }
        crate::account::MLDSA_MASTER_ACCOUNT_KIND => {
            let prv_key_data_id = args.try_get_prv_key_data_id("prvKeyDataId")?.ok_or(Error::custom("prvKeyDataId is required"))?;
            let level_raw = args.get_u8("level").unwrap_or(2);
            let level = MlDsaLevel::from_u8(level_raw).ok_or(Error::custom("invalid MLDSA level"))?;
            AccountCreateArgs::MldsaMaster {
                prv_key_data_id,
                level,
                account_name: args.try_get_string("accountName")?,
            }
        }
        _ => {
            return Err(Error::custom("only BIP32/kaspa-keypair-standard/kaspa-stealth/kaspa-mldsa-master accounts are supported"));
        }
    };

    Ok(AccountsCreateRequest { wallet_secret, account_create_args })
});

declare! {
    IAccountsCreateResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsCreateResponse {
        accountDescriptor : IAccountDescriptor;
    }
    "#,
}

declare! {
    IMasterAccountInfo,
    r#"
    /**
     * Master account descriptor.
     * @category Wallet API
     */
    export interface IMasterAccountInfo {
        accountId: HexString;
        anchor: HexString;
        level: number;
        status: string;
    }
    "#,
}

declare! {
    IMasterAccountsListResponse,
    r#"
    /**
     * Master accounts list response.
     * @category Wallet API
     */
    export interface IMasterAccountsListResponse {
        accounts: IMasterAccountInfo[];
    }
    "#,
}

declare! {
    ICreateMasterAccountRequest,
    r#"
    /**
     * Create MLDSA master account.
     * @category Wallet API
     */
    export interface ICreateMasterAccountRequest {
        walletSecret: string;
        prvKeyDataId: HexString;
        level: number;
        accountName?: string;
    }
    "#,
}

declare! {
    ICreateMasterAccountResponse,
    r#"
    /**
     * Create MLDSA master account response.
     * @category Wallet API
     */
    export interface ICreateMasterAccountResponse {
        accountDescriptor: IAccountDescriptor;
    }
    "#,
}

declare! {
    IAttachStealthToMasterRequest,
    r#"
    /**
     * Attach stealth account to master.
     * @category Wallet API
     */
    export interface IAttachStealthToMasterRequest {
        walletSecret: string;
        stealthId: HexString;
        masterId: HexString;
    }
    "#,
}

declare! {
    IDetachStealthFromMasterRequest,
    r#"
    /**
     * Detach stealth account from master.
     * @category Wallet API
     */
    export interface IDetachStealthFromMasterRequest {
        walletSecret: string;
        stealthId: HexString;
    }
    "#,
}

try_from!(args: AccountsCreateResponse, IAccountsCreateResponse, {
    let response = IAccountsCreateResponse::default();
    response.set("accountDescriptor", &IAccountDescriptor::try_from(args.account_descriptor)?.into())?;
    Ok(response)
});

try_from!(args: crate::wallet::MasterAccountInfo, IMasterAccountInfo, {
    let response = IMasterAccountInfo::default();
    response.set("accountId", &args.account_id.into())?;
    response.set("anchor", &JsValue::from(args.anchor.to_vec().to_hex()))?;
    response.set("level", &JsValue::from(args.level))?;
    response.set("status", &JsValue::from(serde_json::to_string(&args.status)?))?;
    Ok(response)
});

try_from!(args: Vec<crate::wallet::MasterAccountInfo>, IMasterAccountsListResponse, {
    let response = IMasterAccountsListResponse::default();
    let accounts = Array::new();
    for info in args.into_iter() {
        accounts.push(&IMasterAccountInfo::try_from(info)?.into());
    }
    response.set("accounts", &accounts)?;
    Ok(response)
});

// ---
// STEALTH ACCOUNT OPERATIONS
// ---

declare! {
    IStealthAccountUnlockRequest,
    r#"
    /**
     * Request to unlock a stealth account for scanning and spending.
     * Must be called before scanning for stealth UTXOs or sending from stealth account.
     *
     * @category Wallet API
     */
    export interface IStealthAccountUnlockRequest {
        accountId: HexString;
        walletSecret: string;
        paymentSecret?: string;
    }
    "#,
}

declare! {
    IStealthAccountUnlockResponse,
    r#"
    /**
     * Response from unlocking a stealth account.
     *
     * @category Wallet API
     */
    export interface IStealthAccountUnlockResponse {
        stealthAddress: string;
    }
    "#,
}

declare! {
    IStealthAccountLockRequest,
    r#"
    /**
     * Request to lock a stealth account (clear keys from memory).
     *
     * @category Wallet API
     */
    export interface IStealthAccountLockRequest {
        accountId: HexString;
    }
    "#,
}

declare! {
    IStealthAccountLockResponse,
    r#"
    /**
     * Response from locking a stealth account.
     *
     * @category Wallet API
     */
    export interface IStealthAccountLockResponse { }
    "#,
}

declare! {
    IStealthAccountScanRequest,
    r#"
    /**
     * Request to scan blockchain for stealth UTXOs belonging to this account.
     * Account must be unlocked first.
     *
     * @category Wallet API
     */
    export interface IStealthAccountScanRequest {
        accountId: HexString;
    }
    "#,
}

declare! {
    IStealthAccountScanResponse,
    r#"
    /**
     * Response from stealth account scan.
     *
     * @category Wallet API
     */
    export interface IStealthAccountScanResponse {
        utxosFound: number;
    }
    "#,
}

// ---

declare! {
    IAccountsEnsureDefaultRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsEnsureDefaultRequest {
        walletSecret: string;
        paymentSecret?: string;
        type : AccountKind | string;
        mnemonic? : string;
    }
    "#,
}

try_from! (args: IAccountsEnsureDefaultRequest, AccountsEnsureDefaultRequest, {
    let wallet_secret = args.get_secret("walletSecret")?;
    let payment_secret = args.try_get_secret("paymentSecret")?;
    let account_kind = AccountKind::try_from(args.get_value("type")?)?;
    let mnemonic_phrase = args.try_get_secret("mnemonic")?;

    Ok(AccountsEnsureDefaultRequest { wallet_secret, payment_secret, account_kind, mnemonic_phrase })
});

declare! {
    IAccountsEnsureDefaultResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsEnsureDefaultResponse {
        accountDescriptor : IAccountDescriptor;
    }
    "#,
}

try_from!(args: AccountsEnsureDefaultResponse, IAccountsEnsureDefaultResponse, {
    let response = IAccountsEnsureDefaultResponse::default();
    response.set("accountDescriptor", &IAccountDescriptor::try_from(args.account_descriptor)?.into())?;
    Ok(response)
});

// ---

declare! {
    IAccountsImportRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsImportRequest {
        walletSecret: string;
        // TODO
    }
    "#,
}

try_from! ( _args: IAccountsImportRequest, AccountsImportRequest, {
    unimplemented!();
    // Ok(AccountsImportRequest { })
});

declare! {
    IAccountsImportResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsImportResponse {
        // TODO
    }
    "#,
}

try_from! ( _args: AccountsImportResponse, IAccountsImportResponse, {
    unimplemented!();
    // let response = IAccountsImportResponse::default();
    // Ok(response)
});

// ---

declare! {
    IAccountsActivateRequest,
    "IAccountsActivateRequest",
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsActivateRequest {
        accountIds?: HexString[],
    }
    "#,
}

try_from! (args: IAccountsActivateRequest, AccountsActivateRequest, {
    Ok(from_value::<AccountsActivateRequest>(args.into())?)
});

declare! {
    IAccountsActivateResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsActivateResponse { }
    "#,
}

try_from! ( _args: AccountsActivateResponse, IAccountsActivateResponse, {
    Ok(IAccountsActivateResponse::default())
});

// ---

declare! {
    IAccountsDeactivateRequest,
    "IAccountsDeactivateRequest",
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsDeactivateRequest {
        accountIds?: string[];
    }
    "#,
}

try_from! ( args: IAccountsDeactivateRequest, AccountsDeactivateRequest, {
    Ok(from_value::<AccountsDeactivateRequest>(args.into())?)
});

declare! {
    IAccountsDeactivateResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsDeactivateResponse { }
    "#,
}

try_from! ( _args: AccountsDeactivateResponse, IAccountsDeactivateResponse, {
    Ok(IAccountsDeactivateResponse::default())
});

// ---

declare! {
    IAccountsGetRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsGetRequest {
        accountId: string;
    }
    "#,
}

try_from! ( args: IAccountsGetRequest, AccountsGetRequest, {
    Ok(from_value::<AccountsGetRequest>(args.into())?)
});

declare! {
    IAccountsGetResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsGetResponse {
        accountDescriptor: IAccountDescriptor;
    }
    "#,
}

try_from! ( args: AccountsGetResponse, IAccountsGetResponse, {
    Ok(to_value(&args)?.into())
});

// ---

declare! {
    IAccountsCreateNewAddressRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsCreateNewAddressRequest {
        accountId: string;
        addressKind?: NewAddressKind | string,
    }
    "#,
}

try_from!(args: IAccountsCreateNewAddressRequest, AccountsCreateNewAddressRequest, {
    let account_id = args.get_account_id("accountId")?;
    let value = args.get_value("addressKind")?;
    let kind: NewAddressKind = if let Some(string) = value.as_string() {
        string.parse()?
    } else if let Ok(kind) = NewAddressKind::try_enum_from(&value) {
        kind
    } else {
        NewAddressKind::Receive
    };
    Ok(AccountsCreateNewAddressRequest { account_id, kind })
});

declare! {
    IAccountsCreateNewAddressResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsCreateNewAddressResponse {
        address: Address;
    }
    "#,
}

try_from! ( args: AccountsCreateNewAddressResponse, IAccountsCreateNewAddressResponse, {
    Ok(to_value(&args)?.into())
});

// ---

declare! {
    IAccountsSendRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsSendRequest {
        /**
         * Hex identifier of the account.
         */
        accountId : HexString;
        /**
         * Wallet encryption secret.
         */
        walletSecret : string;
        /**
         * Optional key encryption secret or BIP39 passphrase.
         */
        paymentSecret? : string;
        /**
         * Fee rate in sompi per 1 gram of mass.
         */
        feeRate? : number;
        /**
         * Priority fee.
         */
        priorityFeeSompi? : IFees | bigint;
        /**
         * Optional minimum randomization offset (sompi) applied to the final priority fee.
         */
        feeRandomizationMinSompi?: bigint;
        /**
         * Optional maximum randomization offset (sompi) applied to the final priority fee.
         */
        feeRandomizationMaxSompi?: bigint;
        /**
         * 
         */
        payload? : Uint8Array | HexString;
        /**
         * If not supplied, the destination will be the change address resulting in a UTXO compound transaction.
         */
        destination? : IPaymentOutput[];
    }
    "#,
}

try_from! ( args: IAccountsSendRequest, AccountsSendRequest, {
    let account_id = args.get_account_id("accountId")?;
    let wallet_secret = args.get_secret("walletSecret")?;
    let payment_secret = args.try_get_secret("paymentSecret")?;
    let fee_rate = args.get_f64("feeRate").ok();
    let priority_fee_sompi = args.get::<IFees>("priorityFeeSompi")?.try_into()?;
    let fee_randomization_min = js_value_to_optional_u64(args.get_value("feeRandomizationMinSompi")?, "feeRandomizationMinSompi")?;
    let fee_randomization_max = js_value_to_optional_u64(args.get_value("feeRandomizationMaxSompi")?, "feeRandomizationMaxSompi")?;
    let fee_randomization = build_fee_randomization_from_js(fee_randomization_min, fee_randomization_max)?;
    let payload = args.try_get_value("payload")?.map(|v| v.try_as_vec_u8()).transpose()?;

    let outputs = args.get_value("destination")?;
    let destination: PaymentDestination =
        if outputs.is_undefined() { PaymentDestination::Change } else { PaymentOutputs::try_owned_from(outputs)?.into() };

    Ok(AccountsSendRequest {
        account_id,
        wallet_secret,
        payment_secret,
        fee_rate,
        priority_fee_sompi,
        fee_randomization,
        destination,
        payload,
    })
});

declare! {
    IAccountsSendResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsSendResponse {
        /**
         * Summary produced by the transaction generator.
         */
        generatorSummary : GeneratorSummary;
        /**
         * Hex identifiers of successfully submitted transactions.
         */
        transactionIds : HexString[];
    }
    "#,
}

try_from!(args: AccountsSendResponse, IAccountsSendResponse, {

    let response = IAccountsSendResponse::default();
    response.set("generatorSummary", &GeneratorSummary::from(args.generator_summary).into())?;
    response.set("transactionIds", &to_value(&args.transaction_ids)?)?;
    Ok(response)
});

// ---

declare! {
    IAccountsPskbSignRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsPskbSignRequest {
        /**
         * Hex identifier of the account.
         */
        accountId : HexString;
        /**
         * Wallet encryption secret.
         */
        walletSecret : string;
        /**
         * Optional key encryption secret or BIP39 passphrase.
         */
        paymentSecret? : string;

        /**
         * PSKB to sign.
         */
        pskb : string;

        /**
         * Address to sign for.
         */
        signForAddress? : Address | string;
    }
    "#,
}

try_from! ( args: IAccountsPskbSignRequest, AccountsPskbSignRequest, {
    let account_id = args.get_account_id("accountId")?;
    let wallet_secret = args.get_secret("walletSecret")?;
    let payment_secret = args.try_get_secret("paymentSecret")?;
    let pskb = args.get_string("pskb")?;
    let sign_for_address = match args.try_get_value("signForAddress")? {
        Some(v) => Some(Address::try_cast_from(&v)?.into_owned()),
        None => None,
    };
    Ok(AccountsPskbSignRequest { account_id, wallet_secret, payment_secret, pskb, sign_for_address })
});

declare! {
    IAccountsPskbSignResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsPskbSignResponse {
        /**
         * signed PSKB.
         */
        pskb: string;
    }
    "#,
}

try_from!(args: AccountsPskbSignResponse, IAccountsPskbSignResponse, {

    let response = IAccountsPskbSignResponse::default();
    response.set("pskb", &args.pskb.into())?;
    Ok(response)
});

// ---

declare! {
    IAccountsPskbBroadcastRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsPskbBroadcastRequest {
        accountId : HexString;
        pskb : string;
    }
    "#,
}

try_from! ( args: IAccountsPskbBroadcastRequest, AccountsPskbBroadcastRequest, {
    let account_id = args.get_account_id("accountId")?;
    let pskb = args.get_string("pskb")?;
    Ok(AccountsPskbBroadcastRequest { account_id, pskb })
});

declare! {
    IAccountsPskbBroadcastResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsPskbBroadcastResponse {
        transactionIds : HexString[];
    }
    "#,
}

try_from! ( args: AccountsPskbBroadcastResponse, IAccountsPskbBroadcastResponse, {
    Ok(to_value(&args)?.into())
});

declare! {
    IAccountsPskbSendRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsPskbSendRequest {
        /**
         * Hex identifier of the account.
         */
        accountId : HexString;
        /**
         * Wallet encryption secret.
         */
        walletSecret : string;
        /**
         * Optional key encryption secret or BIP39 passphrase.
         */
        paymentSecret? : string;

        /**
         * PSKB to sign.
         */
        pskb : string;

        /**
         * Address to sign for.
         */
        signForAddress? : Address | string;
    }
    "#,
}

try_from! ( args: IAccountsPskbSendRequest, AccountsPskbSendRequest, {
    let account_id = args.get_account_id("accountId")?;
    let wallet_secret = args.get_secret("walletSecret")?;
    let payment_secret = args.try_get_secret("paymentSecret")?;
    let pskb = args.get_string("pskb")?;
    let sign_for_address = match args.try_get_value("signForAddress")? {
        Some(v) => Some(Address::try_cast_from(&v)?.into_owned()),
        None => None,
    };
    Ok(AccountsPskbSendRequest { account_id, wallet_secret, payment_secret, pskb, sign_for_address })
});

// ---

declare! {
    IAccountsPskbSendResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsPskbSendResponse {
        transactionIds : HexString[];
    }
    "#,
}

try_from! ( args: AccountsPskbSendResponse, IAccountsPskbSendResponse, {
    Ok(to_value(&args)?.into())
});

// ---

declare! {
    IAccountsGetUtxosRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsGetUtxosRequest {
        accountId : HexString;
        addresses : Address[] | string[];
        minAmountSompi? : bigint;
    }
    "#,
}

try_from! ( args: IAccountsGetUtxosRequest, AccountsGetUtxosRequest, {
    let account_id = args.get_account_id("accountId")?;
    let addresses = args.try_get_addresses("addresses")?;
    let min_amount_sompi = args.get_u64("minAmountSompi").ok();
    Ok(AccountsGetUtxosRequest { account_id, addresses, min_amount_sompi })
});

declare! {
    IAccountsGetUtxosResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsGetUtxosResponse {
        utxos : UtxoEntry[];
    }
    "#,
}

try_from! ( args: AccountsGetUtxosResponse, IAccountsGetUtxosResponse, {
    let response = IAccountsGetUtxosResponse::default();


    let utxos = args.utxos.into_iter().map(|entry| entry.to_js_object()).collect::<Result<Vec<js_sys::Object>>>()?;
    let utxos = js_sys::Array::from_iter(utxos.into_iter());
    response.set("utxos", &utxos)?;
    Ok(response)
});

// ---

declare! {
    IAccountsTransferRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsTransferRequest {
        sourceAccountId : HexString;
        destinationAccountId : HexString;
        walletSecret : string;
        paymentSecret? : string;
        feeRate? : number;
        priorityFeeSompi? : IFees | bigint;
        feeRandomizationMinSompi?: bigint;
        feeRandomizationMaxSompi?: bigint;
        transferAmountSompi : bigint;
    }
    "#,
}

try_from! ( args: IAccountsTransferRequest, AccountsTransferRequest, {
    let source_account_id = args.get_account_id("sourceAccountId")?;
    let destination_account_id = args.get_account_id("destinationAccountId")?;
    let wallet_secret = args.get_secret("walletSecret")?;
    let payment_secret = args.try_get_secret("paymentSecret")?;
    let fee_rate = args.get_f64("feeRate").ok();
    let priority_fee_sompi = args.try_get::<IFees>("priorityFeeSompi")?.map(Fees::try_from).transpose()?;
    let transfer_amount_sompi = args.get_u64("transferAmountSompi")?;
    let fee_randomization_min =
        js_value_to_optional_u64(args.get_value("feeRandomizationMinSompi")?, "feeRandomizationMinSompi")?;
    let fee_randomization_max =
        js_value_to_optional_u64(args.get_value("feeRandomizationMaxSompi")?, "feeRandomizationMaxSompi")?;
    let fee_randomization = build_fee_randomization_from_js(fee_randomization_min, fee_randomization_max)?;

    Ok(AccountsTransferRequest {
        source_account_id,
        destination_account_id,
        wallet_secret,
        payment_secret,
        fee_rate,
        priority_fee_sompi,
        transfer_amount_sompi,
        fee_randomization,
    })
});

declare! {
    IAccountsTransferResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsTransferResponse {
        generatorSummary : GeneratorSummary;
        transactionIds : HexString[];
    }
    "#,
}

try_from! ( args: AccountsTransferResponse, IAccountsTransferResponse, {
    let response = IAccountsTransferResponse::default();
    response.set("generatorSummary", &GeneratorSummary::from(args.generator_summary).into())?;
    response.set("transactionIds", &to_value(&args.transaction_ids)?)?;
    Ok(response)
});

// ---

declare! {
    IAccountsEstimateRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsEstimateRequest {
        accountId : HexString;
        destination : IPaymentOutput[];
        feeRate? : number;
        priorityFeeSompi : IFees | bigint;
        feeRandomizationMinSompi?: bigint;
        feeRandomizationMaxSompi?: bigint;
        payload? : Uint8Array | string;
    }
    "#,
}

try_from! ( args: IAccountsEstimateRequest, AccountsEstimateRequest, {
    let account_id = args.get_account_id("accountId")?;
    let fee_rate = args.get_f64("feeRate").ok();
    let priority_fee_sompi = args.get::<IFees>("priorityFeeSompi")?.try_into()?;
    let fee_randomization_min =
        js_value_to_optional_u64(args.get_value("feeRandomizationMinSompi")?, "feeRandomizationMinSompi")?;
    let fee_randomization_max =
        js_value_to_optional_u64(args.get_value("feeRandomizationMaxSompi")?, "feeRandomizationMaxSompi")?;
    let fee_randomization = build_fee_randomization_from_js(fee_randomization_min, fee_randomization_max)?;
    let payload = args.try_get_value("payload")?.map(|v| v.try_as_vec_u8()).transpose()?;

    let outputs = args.get_value("destination")?;
    let destination: PaymentDestination =
        if outputs.is_undefined() { PaymentDestination::Change } else { PaymentOutputs::try_owned_from(outputs)?.into() };

    Ok(AccountsEstimateRequest { account_id, fee_rate, priority_fee_sompi, fee_randomization, destination, payload })
});

declare! {
    IAccountsEstimateResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsEstimateResponse {
        generatorSummary : GeneratorSummary;
    }
    "#,
}

try_from! ( args: AccountsEstimateResponse, IAccountsEstimateResponse, {
    let response = IAccountsEstimateResponse::default();
    response.set("generatorSummary", &GeneratorSummary::from(args.generator_summary).into())?;
    Ok(response)
});

// ---

declare! {
    IFeeRateEstimateBucket,
    r#"
    export interface IFeeRateEstimateBucket {
        feeRate : number;
        seconds : number;
    }
    "#,
}

declare! {
    IFeeRateEstimateRequest,
    r#"
    export interface IFeeRateEstimateRequest { }
    "#,
}

try_from! ( _args: IFeeRateEstimateRequest, FeeRateEstimateRequest, {
    Ok(FeeRateEstimateRequest { })
});

declare! {
    IFeeRateEstimateResponse,
    r#"
    export interface IFeeRateEstimateResponse {
        priority : IFeeRateEstimateBucket,
        normal : IFeeRateEstimateBucket,
        low : IFeeRateEstimateBucket,
    }
    "#,
}

try_from! ( args: FeeRateEstimateResponse, IFeeRateEstimateResponse, {
    Ok(to_value(&args)?.into())
});

declare! {
    IFeeRatePollerEnableRequest,
    r#"
    export interface IFeeRatePollerEnableRequest {
        intervalSeconds : number;
    }
    "#,
}

try_from! ( args: IFeeRatePollerEnableRequest, FeeRatePollerEnableRequest, {
    let interval_seconds = args.get_u64("intervalSeconds")?;
    Ok(FeeRatePollerEnableRequest { interval_seconds })
});

declare! {
    IFeeRatePollerEnableResponse,
    r#"
    export interface IFeeRatePollerEnableResponse { }
    "#,
}

try_from! ( _args: FeeRatePollerEnableResponse, IFeeRatePollerEnableResponse, {
    Ok(IFeeRatePollerEnableResponse::default())
});

declare! {
    IFeeRatePollerDisableRequest,
    r#"
    export interface IFeeRatePollerDisableRequest { }
    "#,
}

try_from! ( _args: IFeeRatePollerDisableRequest, FeeRatePollerDisableRequest, {
    Ok(FeeRatePollerDisableRequest { })
});

declare! {
    IFeeRatePollerDisableResponse,
    r#"
    export interface IFeeRatePollerDisableResponse { }
    "#,
}

try_from! ( _args: FeeRatePollerDisableResponse, IFeeRatePollerDisableResponse, {
    Ok(IFeeRatePollerDisableResponse::default())
});

// ---

declare! {
    ITransactionsDataGetRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface ITransactionsDataGetRequest {
        accountId : HexString;
        networkId : NetworkId | string;
        filter? : TransactionKind[];
        start : bigint;
        end : bigint;
    }
    "#,
}

try_from! ( args: ITransactionsDataGetRequest, TransactionsDataGetRequest, {
    let account_id = args.get_account_id("accountId")?;
    let network_id = args.get_network_id("networkId")?;
    let filter = args.get_vec("filter").ok().map(|filter| {
        filter.into_iter().map(TransactionKind::try_from).collect::<Result<Vec<TransactionKind>>>()
    }).transpose()?;
    let start = args.get_u64("start")?;
    let end = args.get_u64("end")?;

    let request = TransactionsDataGetRequest {
        account_id,
        network_id,
        filter,
        start,
        end,
    };
    Ok(request)
});

declare! {
    ITransactionsDataGetResponse,
    r#"
    /**
     * 
     * 
     * @category Wallet API
     */
    export interface ITransactionsDataGetResponse {
        accountId : HexString;
        transactions : ITransactionRecord[];
        start : bigint;
        total : bigint;
    }
    "#,
}

try_from! ( args: TransactionsDataGetResponse, ITransactionsDataGetResponse, {
    Ok(to_value(&args)?.into())
});

// ---

declare! {
    INetworkParams,
    r#"
    /**
     * 
     * 
     * @category Wallet API
     */
    export interface INetworkParams {
        coinbaseTransactionMaturityPeriodDaa : number;
        coinbaseTransactionStasisPeriodDaa : number;
        userTransactionMaturityPeriodDaa : number;
        additionalCompoundTransactionMass : number;
    }
    "#,
}

try_from! ( args: &NetworkParams, INetworkParams, {
    let response = INetworkParams::default();
    response.set("coinbaseTransactionMaturityPeriodDaa", &to_value(&args.coinbase_transaction_maturity_period_daa)?)?;
    response.set("coinbaseTransactionStasisPeriodDaa", &to_value(&args.coinbase_transaction_stasis_period_daa)?)?;
    response.set("userTransactionMaturityPeriodDaa", &to_value(&args.user_transaction_maturity_period_daa)?)?;
    response.set("additionalCompoundTransactionMass", &to_value(&args.additional_compound_transaction_mass)?)?;
    Ok(response)
});

// ---

declare! {
    ITransactionsReplaceNoteRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface ITransactionsReplaceNoteRequest {
        /**
         * The id of account the transaction belongs to.
         */
        accountId: HexString,
        /**
         * The network id of the transaction.
         */
        networkId: NetworkId | string,
        /**
         * The id of the transaction.
         */
        transactionId: HexString,
        /**
         * Optional note string to replace the existing note.
         * If not supplied, the note will be removed.
         */
        note?: string,
    }
    "#,
}

try_from! ( args: ITransactionsReplaceNoteRequest, TransactionsReplaceNoteRequest, {

    let account_id = args.get_account_id("accountId")?;
    let network_id = args.get_network_id("networkId")?;
    let transaction_id = args.get_transaction_id("transactionId")?;
    let note = args.try_get_string("note")?;

    Ok(TransactionsReplaceNoteRequest {
        account_id,
        network_id,
        transaction_id,
        note,
    })
});

declare! {
    ITransactionsReplaceNoteResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface ITransactionsReplaceNoteResponse { }
    "#,
}

try_from! ( _args: TransactionsReplaceNoteResponse, ITransactionsReplaceNoteResponse, {
    Ok(ITransactionsReplaceNoteResponse::default())
});

// ---

// TODO
declare! {
    ITransactionsReplaceMetadataRequest,
    r#"
    /**
     * Metadata is a wallet-specific string that can be used to store arbitrary data.
     * It should contain a serialized JSON string with `key` containing the custom
     * data stored by the wallet.  When interacting with metadata, the wallet should
     * always deserialize the JSON string and then serialize it again after making
     * changes, preserving any foreign keys that it might encounter.
     *  
     * To preserve foreign metadata, the pattern of access should be:
     * `Get -> Modify -> Replace`
     * 
     * @category Wallet API
     */
    export interface ITransactionsReplaceMetadataRequest {
        /**
         * The id of account the transaction belongs to.
         */
        accountId: HexString,
        /**
         * The network id of the transaction.
         */
        networkId: NetworkId | string,
        /**
         * The id of the transaction.
         */
        transactionId: HexString,
        /**
         * Optional metadata string to replace the existing metadata.
         * If not supplied, the metadata will be removed.
         */
        metadata?: string,    
    }
    "#,
}

try_from! ( args: ITransactionsReplaceMetadataRequest, TransactionsReplaceMetadataRequest, {
    let account_id = args.get_account_id("accountId")?;
    let network_id = args.get_network_id("networkId")?;
    let transaction_id = args.get_transaction_id("transactionId")?;
    let metadata = args.try_get_string("metadata")?;

    Ok(TransactionsReplaceMetadataRequest {
        account_id,
        network_id,
        transaction_id,
        metadata,
    })
});

declare! {
    ITransactionsReplaceMetadataResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface ITransactionsReplaceMetadataResponse { }
    "#,
}

try_from! ( _args: TransactionsReplaceMetadataResponse, ITransactionsReplaceMetadataResponse, {
    Ok(ITransactionsReplaceMetadataResponse::default())
});

// ---

declare! {
    IAddressBookEnumerateRequest,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAddressBookEnumerateRequest { }
    "#,
}

try_from! ( _args: IAddressBookEnumerateRequest, AddressBookEnumerateRequest, {
    Ok(AddressBookEnumerateRequest { })
});

declare! {
    IAddressBookEnumerateResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAddressBookEnumerateResponse {
        // TODO
    }
    "#,
}

try_from! ( _args: AddressBookEnumerateResponse, IAddressBookEnumerateResponse, {
    Err(Error::NotImplemented)
});

// ---
// ---

declare! {
    IAccountsCommitRevealRequest,
    r#"
    /**
     * 
     * Atomic commit reveal operation using parameterized account address to
     * dynamically generate the commit P2SH address.
     * 
     * The account address is selected through addressType and addressIndex
     * and will be used to complete the script signature.
     * 
     * A placeholder of format {{pubkey}} is to be provided inside ScriptSig
     * in order to be superseded by the selected address' payload.
     * 
     * The selected address will also be used to spend reveal transaction to.
     * 
     * The default revealFeeSompi is 100_000 sompi.
     *  
     * @category Wallet API
     */
    export interface IAccountsCommitRevealRequest {
        accountId : HexString;
        addressType : CommitRevealAddressKind;
        addressIndex : number;
        scriptSig : Uint8Array | HexString;
        walletSecret : string;
        commitAmountSompi : bigint;
        paymentSecret? : string;
        feeRate? : number;
        revealFeeSompi : bigint;
        payload? : Uint8Array | HexString;
    }
    "#,
}

try_from! ( args: IAccountsCommitRevealRequest, AccountsCommitRevealRequest, {
    let account_id = args.get_account_id("accountId")?;
    let address_type = args.get_value("addressType")?;

    let address_type = if let Some(address_type) = address_type.as_string() {
        address_type.parse()?
    } else {
        CommitRevealAddressKind::try_enum_from(&address_type)?
    };

    let address_index = args.get_u32("addressIndex")?;
    let script_sig = args.get_vec_u8("scriptSig")?;
    let wallet_secret = args.get_secret("walletSecret")?;
    let payment_secret = args.try_get_secret("paymentSecret")?;
    let commit_amount_sompi = args.get_u64("commitAmountSompi")?;
    let fee_rate = args.get_f64("feeRate").ok();

    let reveal_fee_sompi = args.get_u64("revealFeeSompi")?;

    let payload = args.try_get_value("payload")?.map(|v| v.try_as_vec_u8()).transpose()?;

    Ok(AccountsCommitRevealRequest {
        account_id,
        address_type,
        address_index,
        script_sig,
        wallet_secret,
        payment_secret,
        commit_amount_sompi,
        fee_rate,
        reveal_fee_sompi,
        payload,
    })
});

declare! {
    IAccountsCommitRevealResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsCommitRevealResponse {
        transactionIds : HexString[];
    }
    "#,
}

try_from! ( args: AccountsCommitRevealResponse, IAccountsCommitRevealResponse, {
    let response = IAccountsCommitRevealResponse::default();
    response.set("transactionIds", &to_value(&args.transaction_ids)?)?;
    Ok(response)
});

// ---

declare! {
    IAccountsCommitRevealManualRequest,
    r#"
    /**
     * 
     * Atomic commit reveal operation using given payment outputs.
     * 
     * The startDestination stands for the commit transaction and the endDestination
     * for the reveal transaction.
     * 
     * The scriptSig will be used to spend the UTXO of the first transaction and
     * must therefore match the startDestination output P2SH.
     * 
     * Set revealFeeSompi or reflect the reveal fee transaction on endDestination
     * output amount. 
     * 
     * The default revealFeeSompi is 100_000 sompi.
     * 
     * @category Wallet API
     */
    export interface IAccountsCommitRevealManualRequest {
        accountId : HexString;
        scriptSig : Uint8Array | HexString;
        startDestination: IPaymentOutput;
        endDestination: IPaymentOutput;
        walletSecret : string;
        paymentSecret? : string;
        feeRate? : number;
        revealFeeSompi : bigint;
        payload? : Uint8Array | HexString;
    }
    "#,
}

try_from! ( args: IAccountsCommitRevealManualRequest, AccountsCommitRevealManualRequest, {
    let account_id = args.get_account_id("accountId")?;
    let script_sig = args.get_vec_u8("scriptSig")?;
    let wallet_secret = args.get_secret("walletSecret")?;
    let payment_secret = args.try_get_secret("paymentSecret")?;

    let commit_output = args.get_value("startDestination")?;
    let start_destination: PaymentDestination =
    if commit_output.is_undefined() { PaymentDestination::Change } else { PaymentOutputs::try_owned_from(commit_output)?.into() };

    let reveal_output = args.get_value("endDestination")?;
    let end_destination: PaymentDestination =
    if reveal_output.is_undefined() { PaymentDestination::Change } else { PaymentOutputs::try_owned_from(reveal_output)?.into() };

    let fee_rate = args.get_f64("feeRate").ok();
    let reveal_fee_sompi = args.get_u64("revealFeeSompi")?;

    let payload = args.try_get_value("payload")?.map(|v| v.try_as_vec_u8()).transpose()?;

    Ok(AccountsCommitRevealManualRequest {
        account_id,
        script_sig,
        wallet_secret,
        payment_secret,
        start_destination,
        end_destination,
        fee_rate,
        reveal_fee_sompi,
        payload,
    })
});

declare! {
    IAccountsCommitRevealManualResponse,
    r#"
    /**
     * 
     *  
     * @category Wallet API
     */
    export interface IAccountsCommitRevealManualResponse {
        transactionIds : HexString[];
    }
    "#,
}

try_from! ( args: AccountsCommitRevealManualResponse, IAccountsCommitRevealManualResponse, {
    let response = IAccountsCommitRevealManualResponse::default();
    response.set("transactionIds", &to_value(&args.transaction_ids)?)?;
    Ok(response)
});

// ---

#[cfg(all(test, target_arch = "wasm32"))]
mod tests {
    use super::*;
    use js_sys::{Object, Reflect};
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_test::wasm_bindgen_test;

    #[wasm_bindgen_test]
    fn master_anchor_list_response_js_roundtrip() {
        let anchors = vec![
            MasterAnchorInfo { id: PrvKeyDataId::new(1), anchor: Some("deadbeef".into()), level: Some(2), is_encrypted: false },
            MasterAnchorInfo { id: PrvKeyDataId::new(2), anchor: None, level: None, is_encrypted: true },
        ];

        let rust_response = MasterAnchorListResponse { anchors: anchors.clone() };
        let js_response = IMasterAnchorListResponse::try_from(rust_response).expect("js response");
        let decoded: MasterAnchorListResponse = from_value(JsValue::from(js_response)).expect("roundtrip decode");

        assert_eq!(decoded.anchors, anchors);
    }

    #[wasm_bindgen_test]
    fn master_seed_export_js_bridge() {
        let master_id = PrvKeyDataId::new(42);
        let request_object = Object::new();
        Reflect::set(&request_object, &JsValue::from_str("walletSecret"), &JsValue::from_str("secret")).expect("walletSecret");
        Reflect::set(&request_object, &JsValue::from_str("masterId"), &JsValue::from_str(&master_id.to_hex())).expect("masterId");
        Reflect::set(&request_object, &JsValue::from_str("confirmation"), &JsValue::from_str("EXPORT")).expect("confirmation");

        let js_request: IMasterSeedExportRequest = request_object.unchecked_into();
        let rust_request = MasterSeedExportRequest::try_from(js_request).expect("request parse");

        assert_eq!(rust_request.master_id, master_id);
        assert_eq!(rust_request.confirmation, "EXPORT");
        assert_eq!(rust_request.wallet_secret.as_str().unwrap(), "secret");

        let js_response =
            IMasterSeedExportResponse::try_from(MasterSeedExportResponse { seed_hex: "cafebabe".into() }).expect("response");
        let seed_hex_value = Reflect::get(&JsValue::from(js_response), &JsValue::from_str("seedHex")).expect("seedHex");
        assert_eq!(seed_hex_value.as_string().unwrap(), "cafebabe");
    }
}
