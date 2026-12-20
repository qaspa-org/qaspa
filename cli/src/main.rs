cfg_if::cfg_if! {
    if #[cfg(target_arch = "wasm32")] {
        fn main() {}
    } else {
        use kaspa_cli_lib::{kaspa_cli, TerminalOptions};

        #[tokio::main]
        async fn main() {
            let arguments: Vec<_> = std::env::args_os().collect();
            if arguments.iter().any(|arg| arg == "--print-pq-wallet-format") {
                if arguments.len() != 2 {
                    eprintln!("--print-pq-wallet-format takes no other arguments and opens no wallet");
                    std::process::exit(2);
                }
                use kaspa_wallet_core::storage::{local::WalletStorage, payment_keys::{MAX_BATCH_KEYS, MAX_INVENTORY_KEYS, MAX_OPERATIONS}};
                let report = serde_json::json!({
                    "schema": "qaspa.pq-wallet-format.v1",
                    "scope": "compiled reader/writer capabilities; no wallet opened or migrated",
                    "format": WalletStorage::format(),
                    "capacity": {"max_batch_keys": MAX_BATCH_KEYS, "max_inventory_keys": MAX_INVENTORY_KEYS,
                                 "max_payment_records": MAX_OPERATIONS},
                    "key_retention": "all allocated/spent keys and original signed payments are retained"
                });
                println!("{}", serde_json::to_string_pretty(&report).expect("wallet format report is JSON"));
                return;
            }
            let result = kaspa_cli(TerminalOptions::new().with_prompt("$ "), None).await;
            if let Err(err) = result {
                println!("{err}");
            }
        }
    }
}
