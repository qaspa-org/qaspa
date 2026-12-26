//!
//! Wallet data cache retained in memory during the wallet session.
//!

use crate::imports::*;
use crate::storage::local::wallet::WalletStorage;
use crate::storage::local::*;
use std::collections::HashMap;

pub struct Cache {
    pub wallet_title: Option<String>,
    pub user_hint: Option<Hint>,
    pub encryption_kind: EncryptionKind,
    pub prv_key_data: Encrypted,
    /// [`PaymentKeyInventory`], encrypted in memory like `prv_key_data`
    pub payment_keys: Encrypted,
    pub prv_key_data_info: Collection<PrvKeyDataId, PrvKeyDataInfo>,
    pub accounts: Collection<AccountId, AccountStorage>,
    pub metadata: Collection<AccountId, AccountMetadata>,
    pub address_book: Vec<AddressBookEntry>,
}

impl Cache {
    fn check_transaction_policy(payload: &Payload) -> Result<()> {
        // Neither local history backend can honor this policy. Reject it before the cache discards it.
        if payload.encrypt_transactions.is_some() {
            return Err(Error::TransactionHistoryEncryptionUnsupported);
        }
        Ok(())
    }

    pub fn from_wallet(wallet: WalletStorage, secret: &Secret) -> Result<Self> {
        let payload = wallet.payload(secret)?;
        Self::check_transaction_policy(&payload)?;

        let prv_key_data_info =
            payload.0.prv_key_data.iter().map(|pkdata| pkdata.into()).collect::<Vec<PrvKeyDataInfo>>().try_into()?;

        let prv_key_data_map = payload.0.prv_key_data.into_iter().map(|pkdata| (pkdata.id, pkdata)).collect::<HashMap<_, _>>();
        let prv_key_data: Decrypted<PrvKeyDataMap> = Decrypted::new(prv_key_data_map);
        let encryption_kind = wallet.encryption_kind;
        let prv_key_data = prv_key_data.encrypt(secret, encryption_kind)?;
        let accounts: Collection<AccountId, AccountStorage> = payload.0.accounts.try_into()?;
        let metadata: Collection<AccountId, AccountMetadata> = wallet.metadata.try_into()?;
        let user_hint = wallet.user_hint;
        let wallet_title = wallet.title;
        let address_book = payload.0.address_book.into_iter().collect();
        let payment_keys = Decrypted::new(payload.0.payment_keys).encrypt(secret, encryption_kind)?;

        Ok(Cache {
            wallet_title,
            user_hint,
            encryption_kind,
            prv_key_data,
            payment_keys,
            prv_key_data_info,
            accounts,
            metadata,
            address_book,
        })
    }

    pub fn from_payload(
        wallet_title: Option<String>,
        user_hint: Option<Hint>,
        payload: Payload,
        secret: &Secret,
        encryption_kind: EncryptionKind,
    ) -> Result<Self> {
        Self::check_transaction_policy(&payload)?;
        let prv_key_data_info = payload.prv_key_data.iter().map(|pkdata| pkdata.into()).collect::<Vec<PrvKeyDataInfo>>().try_into()?;

        let prv_key_data_map = payload.prv_key_data.into_iter().map(|pkdata| (pkdata.id, pkdata)).collect::<HashMap<_, _>>();
        let prv_key_data: Decrypted<PrvKeyDataMap> = Decrypted::new(prv_key_data_map);
        let prv_key_data = prv_key_data.encrypt(secret, encryption_kind)?;
        let accounts: Collection<AccountId, AccountStorage> = payload.accounts.try_into()?;
        let metadata: Collection<AccountId, AccountMetadata> = Collection::default();
        let address_book = payload.address_book.into_iter().collect();
        let payment_keys = Decrypted::new(payload.payment_keys).encrypt(secret, encryption_kind)?;

        Ok(Cache {
            wallet_title,
            user_hint,
            encryption_kind,
            prv_key_data,
            payment_keys,
            prv_key_data_info,
            accounts,
            metadata,
            address_book,
        })
    }

    pub fn to_wallet(
        &self,
        transactions: Option<Encryptable<HashMap<AccountId, Vec<TransactionRecord>>>>,
        secret: &Secret,
    ) -> Result<WalletStorage> {
        let prv_key_data: Decrypted<PrvKeyDataMap> = self.prv_key_data.decrypt(secret)?;
        let prv_key_data = prv_key_data.values().cloned().collect::<Vec<_>>();
        let accounts: Vec<AccountStorage> = (&self.accounts).try_into()?;
        let metadata: Vec<AccountMetadata> = (&self.metadata).try_into()?;
        let address_book = self.address_book.clone();
        let mut payload = Payload::new(prv_key_data, accounts, address_book);
        payload.payment_keys = self.payment_keys.decrypt::<PaymentKeyInventory>(secret)?.unwrap();
        let payload = Decrypted::new(payload).encrypt(secret, self.encryption_kind)?;

        Ok(WalletStorage {
            encryption_kind: self.encryption_kind,
            payload,
            metadata,
            user_hint: self.user_hint.clone(),
            title: self.wallet_title.clone(),
            transactions,
        })
    }
}
