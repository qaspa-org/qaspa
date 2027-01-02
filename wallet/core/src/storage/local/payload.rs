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
    /// Current writer and maximum readable payload version. Unsigned versions 0 through this value are readable;
    /// older legacy payloads below FIRST_PAYMENT_KEYS_VERSION contain no PQ inventory.
    pub const STORAGE_VERSION: u32 = 5;
    /// the last payload version without the optional PQ root
    pub const LAST_ROOTLESS_VERSION: u32 = 3;
    /// the last payload version before the operation's bounded source address
    pub const LAST_PRE_SOURCE_VERSION: u32 = 4;
    pub const FIRST_PAYMENT_KEYS_VERSION: u32 = 2;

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
        let payment_keys: PaymentKeyInventory = match version {
            version if version < Self::FIRST_PAYMENT_KEYS_VERSION => Default::default(),
            Self::FIRST_PAYMENT_KEYS_VERSION => {
                crate::storage::payment_keys::PaymentKeyInventoryV2::deserialize_reader(reader)?.into()
            }
            Self::LAST_ROOTLESS_VERSION => crate::storage::payment_keys::PaymentKeyInventoryV3::deserialize_reader(reader)?.into(),
            Self::LAST_PRE_SOURCE_VERSION => crate::storage::payment_keys::PaymentKeyInventoryV4::deserialize_reader(reader)?.into(),
            _ => BorshDeserialize::deserialize_reader(reader)?,
        };

        Ok(Self { prv_key_data, accounts, address_book, encrypt_transactions, payment_keys })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::*;

    #[test]
    fn reported_versions_match_real_readers_and_writers() -> Result<()> {
        use crate::storage::local::WalletStorage;
        let format = WalletStorage::format();
        let mut payload = Payload::new(vec![], vec![], vec![]);
        payload.payment_keys = crate::storage::payment_keys::capacity_fixture(1, 1);
        for version in 0..=format.payload_read_max {
            let mut bytes = vec![];
            StorageHeader::new(Payload::STORAGE_MAGIC, version).serialize(&mut bytes)?;
            BorshSerialize::serialize(&payload.prv_key_data, &mut bytes)?;
            BorshSerialize::serialize(&payload.accounts, &mut bytes)?;
            BorshSerialize::serialize(&payload.address_book, &mut bytes)?;
            if version >= 1 {
                BorshSerialize::serialize(&payload.encrypt_transactions, &mut bytes)?;
            }
            let inv = &payload.payment_keys;
            let operations: Vec<crate::storage::payment_keys::PaymentOperationV4> =
                inv.operations.iter().map(Into::into).collect();
            if version == Payload::FIRST_PAYMENT_KEYS_VERSION {
                borsh::to_writer(&mut bytes, &(&inv.batches, &inv.keys, &operations, inv.retry_scope, inv.next_operation))?;
            } else if version == Payload::LAST_ROOTLESS_VERSION {
                borsh::to_writer(
                    &mut bytes,
                    &(&inv.batches, &inv.keys, &operations, inv.retry_scope, inv.next_operation, &inv.chain),
                )?;
            } else if version == Payload::LAST_PRE_SOURCE_VERSION {
                borsh::to_writer(
                    &mut bytes,
                    &(&inv.batches, &inv.keys, &operations, inv.retry_scope, inv.next_operation, &inv.chain, &inv.root),
                )?;
            } else if version > Payload::LAST_PRE_SOURCE_VERSION {
                BorshSerialize::serialize(&payload.payment_keys, &mut bytes)?;
            }
            let decoded = Payload::try_from_slice(&bytes)?;
            let has_pq = version >= format.pq_payload_read_min;
            assert_eq!(decoded.payment_keys.keys().len(), usize::from(has_pq));
            assert_eq!(decoded.payment_keys.operations().len(), usize::from(has_pq));
            if has_pq {
                let key = &decoded.payment_keys.keys()[0];
                assert_eq!(
                    (key.material, key.version, key.suite),
                    (format.payment_material_kind, format.payment_material_version, format.write_suite_by_profile["pq-devnet-1"])
                );
                assert_eq!(key.reconstruct(&decoded.payment_keys.batch(key.batch)?.chain)?.seed().len(), format.payment_seed_bytes);
                assert_eq!(decoded.payment_keys.operations()[0].full_hash(), payload.payment_keys.operations()[0].full_hash());
            }
        }
        let mut bytes = borsh::to_vec(&payload)?;
        assert_eq!(bytes[4..8], format.payload_write.to_le_bytes());
        bytes[4..8].copy_from_slice(&(format.payload_read_max + 1).to_le_bytes());
        assert!(Payload::try_from_slice(&bytes).is_err());
        let wallet =
            WalletStorage::try_new(None, None, &Secret::from("public-test"), EncryptionKind::XChaCha20Poly1305, payload, vec![])?;
        let mut outer = borsh::to_vec(&wallet)?;
        assert_eq!(outer[4..8], format.container_write.to_le_bytes());
        WalletStorage::try_from_slice(&outer)?.payload(&Secret::from("public-test"))?;
        outer[4..8].copy_from_slice(&(format.container_read_max + 1).to_le_bytes());
        assert!(WalletStorage::try_from_slice(&outer).is_err());
        Ok(())
    }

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
        assert_eq!(bytes[4..8], Payload::STORAGE_VERSION.to_le_bytes());
        bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
        // an empty inventory (three empty vectors and two u64 counters), its empty chain records and no root
        bytes.truncate(bytes.len() - 28 - 4 - 1);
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
        v2.truncate(v2.len() - 4 - 1);
        assert!(Payload::try_from_slice(&v2)?.payment_keys.chain.is_empty());
        Ok(())
    }
}
