# Payment load for a closed pq-testnet-2 rehearsal

Sends a fixed number of payments at a fixed rate through one node and accounts for every one of them on all the nodes you name. For disposable test coins on a private network only.

- **Network.** Before anything else each node must prove the `pq-testnet-2` Chain ID, genesis and payment contract, be synced and run with `--utxoindex`.
- **Private targets only.** Node addresses must be loopback or private IP addresses. Use an SSH tunnel for a remote node.
- **Bounded.** At most 36,000 payments and 50 per second. All payments are signed and checked before the first one is sent. Each is sent once. A missed time slot is counted, never made up by a burst.
- **Stops by itself** after 5 failed submissions in a row or when 1,000 payments wait for acceptance (`--max-pending`). Ctrl-C or SIGTERM ends the sending. Payments already sent are still followed and reported.

Signing works only on Linux x86_64.

## Prepare

```bash
cargo build --release --locked -p payment-load
target/release/payment-load keygen payer.key
target/release/payment-load keygen recipient.key
```

Each command prints the address of the new key. **The key files are not encrypted.** Never send anything to them except test coins, and keep them out of Git, chat and shared folders.

Set the payer address as the miner's payout address before mining starts. Every block then gives the payer one coin, which can be spent after 1,000 DAA. Every fifth payment spends two coins, so N payments need 1.2 × N coins:

| Payments | Coins | Mining at 10 blocks per second, with maturity |
|---|---|---|
| 300 (1 per second for 5 min) | 360 | about 3 min |
| 1,500 (5 per second for 5 min) | 1,800 | about 5 min |
| 36,000 (10 per second for 1 hour) | 43,200 | about 75 min |

A coin is used once. Change of an earlier run can be spent when it is 100 DAA deep.

## Run

```bash
target/release/payment-load run --key-file payer.key --recipient RECIPIENT_ADDRESS \
  --node grpc://127.0.0.1:16210 --node grpc://127.0.0.1:26210 \
  --rate 1 --payments 300 --out load-1ps
```

The first node gets the payments. A payment counts as accepted when the virtual chain of every node has accepted it. Here the second node is reached through a tunnel on port 26210.

## Read the result

`load-1ps/report.json` has the totals and `load-1ps/payments.csv` one line per payment. The exit code is 0 only if `passed` is true, which means:

- all requested payments were sent on time and accepted on every node, none of them twice;
- the chain of every node was read up to its sink after the last payment (`chain_read_complete`), within 60 seconds;
- on every node the coins agree: each payment created its two outputs with the exact amounts, and the coins it spent are gone. For a payment that was not accepted, every coin must still be there and no output may exist.

`failed` counts payments that the node refused, or whose answer was lost, and that no node accepted. `unresolved` counts payments that were not refused but were not accepted on every node before `--drain` ran out. `acceptance_ms` is read every 500 ms, so it can be up to half a second too long.

This checks nodes and relay. The API, database and Explorer have to be compared with `payments.csv` separately, and it does not test the wallet.
