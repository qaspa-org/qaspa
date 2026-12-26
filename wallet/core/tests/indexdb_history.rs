#![cfg(target_arch = "wasm32")]

use indexed_db_futures::prelude::*;
use js_sys::{Date, Object, Reflect, Uint8Array};
use kaspa_consensus_core::network::{NetworkId, NetworkType};
use kaspa_wallet_core::storage::local::transaction::indexdb::TransactionStore;
use kaspa_wallet_core::storage::{Binding, Encryptable, TransactionData, TransactionId, TransactionRecord, TransactionRecordStore};
use kaspa_wallet_core::utxo::UtxoContextId;
use std::collections::HashSet;
use wasm_bindgen::JsValue;
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen_test]
async fn keeps_transactions_with_the_same_timestamp() {
    for old_version in [None, Some(1), Some(2)] {
        let history = TransactionStore::new("test");
        let first = TransactionRecord {
            id: TransactionId::from_bytes([1; 32]),
            unixtime_msec: Some(1_700_000_000_000),
            value: 42,
            binding: Binding::Custom(UtxoContextId::default()),
            block_daa_score: 100,
            network_id: NetworkId::new(NetworkType::Mainnet),
            transaction_data: TransactionData::External { utxo_entries: vec![], aggregate_input_value: 42 },
            note: Some("keep this note".into()),
            metadata: None,
        };
        let second = TransactionRecord { id: TransactionId::from_bytes([2; 32]), ..first.clone() };
        let db_name = history.make_db_name(&first.binding.to_hex(), &first.network_id.to_string());

        let timestamp_ms = first.unixtime_msec.unwrap();
        let timestamp = Date::new(&JsValue::from_f64(timestamp_ms as f64));
        if let Some(version) = old_version {
            let mut request = IdbDatabase::open_u32(&db_name, version).unwrap();
            request.set_on_upgrade_needed(Some(|evt: &IdbVersionChangeEvent| {
                let store = evt.db().create_object_store("transactions")?;
                let params = IdbIndexParameters::new();
                params.set_unique(true);
                for name in ["id", "timestamp", "data"] {
                    store.create_index_with_params(name, &IdbKeyPath::str(name), &params)?;
                }
                Ok(())
            }));
            let db = request.await.unwrap();
            let tx = db.transaction_on_one_with_mode("transactions", IdbTransactionMode::Readwrite).unwrap();
            let store = tx.object_store("transactions").unwrap();
            // Version 1 set seconds on the current date instead of setting epoch milliseconds.
            let value = Object::new();
            let old_timestamp = if version == 1 {
                let date = Date::new_0();
                date.set_utc_seconds((timestamp_ms / 1000) as u32);
                date
            } else {
                timestamp.clone()
            };
            let data = borsh::to_vec(&Encryptable::from(first.clone())).unwrap();
            Reflect::set(&value, &"id".into(), &first.id.to_string().into()).unwrap();
            Reflect::set(&value, &"timestamp".into(), &old_timestamp).unwrap();
            Reflect::set(&value, &"data".into(), &Uint8Array::from(data.as_slice()).into()).unwrap();
            store.put_key_val_owned(first.id.to_string(), &value).unwrap();
            tx.await.into_result().unwrap();
            db.close();

            history.store(&[&second]).await.unwrap();
        } else {
            history.store(&[&first, &second]).await.unwrap();
        }

        let range = history.load_range(&first.binding, &first.network_id, None, 0..2).await.unwrap();
        assert_eq!(range.total, 2);
        assert_eq!(range.transactions.iter().map(|record| record.id).collect::<HashSet<_>>(), HashSet::from([first.id, second.id]));
        assert!(range.transactions.iter().all(|record| record.unixtime_msec == first.unixtime_msec && record.note == first.note));

        let db = IdbDatabase::open_u32(&db_name, 3).unwrap().await.unwrap();
        let tx = db.transaction_on_one("transactions").unwrap();
        let store = tx.object_store("transactions").unwrap();
        let index = store.index("timestamp").unwrap();
        assert_eq!(index.count_with_key(&timestamp).unwrap().await.unwrap(), 2);

        if old_version.is_none() {
            // Seed an ID index conflict so a valid put fails asynchronously.
            let third = TransactionRecord { id: TransactionId::from_bytes([3; 32]), ..first };
            let tx = db.transaction_on_one_with_mode("transactions", IdbTransactionMode::Readwrite).unwrap();
            let store = tx.object_store("transactions").unwrap();
            let fixture = Object::new();
            Reflect::set(&fixture, &"id".into(), &third.id.to_string().into()).unwrap();
            store.put_key_val_owned("fixture", &fixture).unwrap();
            tx.await.into_result().unwrap();

            assert!(history.store(&[&third]).await.is_err());
        }
    }
}
