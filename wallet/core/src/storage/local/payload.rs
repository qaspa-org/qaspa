//!
//! Encrypted wallet payload storage.
//!

use crate::imports::*;
use crate::storage::{AddressBookEntry, PaymentKeyInventory, PrvKeyData, PrvKeyDataId};
use kaspa_bip32::Mnemonic;
use zeroize::{Zeroize, ZeroizeOnDrop};

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct Payload {
    pub prv_key_data: Vec<PrvKeyData>,
    pub accounts: Vec<AccountStorage>,
    pub address_book: Vec<AddressBookEntry>,
    pub encrypt_transactions: Option<EncryptionKind>,
    /// typed PQ payment keys, version 2 and later
    #[serde(skip)]
    pub payment_keys: PaymentKeyInventory,
}

impl Payload {
    const STORAGE_MAGIC: u32 = 0x41544144;
    const STORAGE_VERSION: u32 = 3;

    pub fn new(prv_key_data: Vec<PrvKeyData>, accounts: Vec<AccountStorage>, address_book: Vec<AddressBookEntry>) -> Self {
        Self { prv_key_data, accounts, address_book, encrypt_transactions: None, payment_keys: Default::default() }
    }
}

impl ZeroizeOnDrop for Payload {}

impl Zeroize for Payload {
    fn zeroize(&mut self) {
        self.prv_key_data.zeroize();
        self.payment_keys.zeroize();
    }
}

impl Payload {
    pub fn add_prv_key_data(
        &mut self,
        mnemonic: Mnemonic,
        payment_secret: Option<&Secret>,
        encryption_kind: EncryptionKind,
    ) -> Result<PrvKeyData> {
        let prv_key_data = PrvKeyData::try_new_from_mnemonic(mnemonic, payment_secret, encryption_kind)?;

        if !self.prv_key_data.iter().any(|existing_key_data| prv_key_data.id == existing_key_data.id) {
            self.prv_key_data.push(prv_key_data.clone());
            Ok(prv_key_data)
        } else {
            Err(Error::custom("private key data id already exists in the wallet"))
        }
    }

    pub fn find_prv_key_data(&self, id: &PrvKeyDataId) -> Option<&PrvKeyData> {
        self.prv_key_data.iter().find(|prv_key_data| prv_key_data.id == *id)
    }
}

impl BorshSerialize for Payload {
    fn serialize<W: std::io::Write>(&self, writer: &mut W) -> std::io::Result<()> {
        StorageHeader::new(Self::STORAGE_MAGIC, Self::STORAGE_VERSION).serialize(writer)?;
        BorshSerialize::serialize(&self.prv_key_data, writer)?;
        BorshSerialize::serialize(&self.accounts, writer)?;
        BorshSerialize::serialize(&self.address_book, writer)?;
        BorshSerialize::serialize(&self.encrypt_transactions, writer)?;
        BorshSerialize::serialize(&self.payment_keys, writer)?;
        BorshSerialize::serialize(&self.payment_keys.chain, writer)?;

        Ok(())
    }
}

impl BorshDeserialize for Payload {
    fn deserialize_reader<R: std::io::Read>(reader: &mut R) -> IoResult<Self> {
        let header = StorageHeader::deserialize_reader(reader)?;
        let header = header.try_magic(Self::STORAGE_MAGIC)?;
        let header = header.try_version(Self::STORAGE_VERSION)?;
        let version = header.version;

        let prv_key_data = BorshDeserialize::deserialize_reader(reader)?;
        let accounts = BorshDeserialize::deserialize_reader(reader)?;
        let address_book = BorshDeserialize::deserialize_reader(reader)?;
        let encrypt_transactions = if version >= 1 { BorshDeserialize::deserialize_reader(reader)? } else { None };
        let mut payment_keys: PaymentKeyInventory =
            if version >= 2 { BorshDeserialize::deserialize_reader(reader)? } else { Default::default() };
        if version >= 3 {
            payment_keys.chain = BorshDeserialize::deserialize_reader(reader)?;
        }

        Ok(Self { prv_key_data, accounts, address_book, encrypt_transactions, payment_keys })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::*;

    #[test]
    fn test_storage_wallet_payload() -> Result<()> {
        let storable_in = Payload::new(vec![], vec![], vec![]);
        let guard = StorageGuard::new(&storable_in);
        let _storable_out = guard.validate()?;

        Ok(())
    }
    #[test]
    fn version_1_payload_reads_with_no_payment_keys() -> Result<()> {
        let mut bytes = borsh::to_vec(&Payload::new(vec![], vec![], vec![]))?;
        assert_eq!(bytes[4..8], 3u32.to_le_bytes());
        bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
        // an empty inventory (three empty vectors and two u64 counters) and its empty chain records
        bytes.truncate(bytes.len() - 28 - 4);
        let payload = Payload::try_from_slice(&bytes)?;
        assert!(payload.payment_keys.is_empty());
        Ok(())
    }

    #[test]
    fn chain_records_need_version_3_and_survive_it() -> Result<()> {
        let mut payload = Payload::new(vec![], vec![], vec![]);
        payload.payment_keys.chain.push(crate::storage::payment_keys::OperationChain {
            id: "s-1".into(),
            anchor: Some([1; 32]),
            accepting_block: Some([2; 32]),
        });
        let bytes = borsh::to_vec(&payload)?;
        assert_eq!(Payload::try_from_slice(&bytes)?.payment_keys.chain, payload.payment_keys.chain);
        // the same inventory as a version 2 payload, written before chain records existed
        let mut v2 = borsh::to_vec(&Payload::new(vec![], vec![], vec![]))?;
        v2[4..8].copy_from_slice(&2u32.to_le_bytes());
        v2.truncate(v2.len() - 4);
        assert!(Payload::try_from_slice(&v2)?.payment_keys.chain.is_empty());
        Ok(())
    }
}
