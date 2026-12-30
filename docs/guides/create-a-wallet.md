# Create a wallet

The wallet holds the keys that control your test coins. Use it to receive and send payments, or to create a payout address for mining. A wallet is optional if you only want to run a node.

> **Test coins have no value.** The network can reset, and nothing carries over to Mainnet. Use a new password for this wallet.

## What you need

- **Linux x86_64** with glibc 2.39 or newer, for example Ubuntu 24.04. The wallet does not create keys on macOS or Windows; use a Linux server or virtual machine.
- Access to the public wallet RPC or [your own synchronized node](run-a-node.md). Mining is optional.

This guide uses the random-key wallet. Its encrypted backup files protect the keys; recovery words are not part of this flow.

## 1. Download

These commands use release `0.1.4`. Check [JOIN](../../testnet/deploy/pq-testnet-2/JOIN.md) for the current release before downloading.

```sh
URL=https://github.com/qaspa-org/qaspa/releases/download/pq-testnet-2-0.1.4
FILE=qaspa-pq-testnet-2-programs-linux-x86_64.tar.gz
mkdir -p ~/qaspa ~/qaspa-backups && cd ~/qaspa &&
  curl -fLO "$URL/$FILE" && curl -fLO "$URL/SHA256SUMS" &&
  grep " $FILE\$" SHA256SUMS | sha256sum -c - &&
  tar -xzf "$FILE" && ./kaspa-cli
```

You must see `qaspa-pq-testnet-2-programs-linux-x86_64.tar.gz: OK`. If a download or the check fails, the commands stop there and the wallet does not start. Do not go on; run the block again.

The last command opens the wallet's own command line. Type the `network`, `connect` and `pq` commands there, not in the Linux shell. To leave it, type `exit`.

**To update from an older release,** leave the wallet with `exit` and run the same block again. Your wallet file in `~/.kaspa` and your backups stay as they are. Then connect and open the wallet as before.

## 2. Connect to the testnet

Enter wallet commands **one at a time**: wait for the `$` prompt before the next one. If you paste several lines together, the wallet can join them into one wrong command.

```text
network testnet-2
connect wss://testnet-rpc.qaspa.tech
```

`testnet-2` selects Qaspa's `pq-testnet-2` profile in this release. If you run your own local node, you can use `connect ws://127.0.0.1:17210` instead.

If the connection is lost, the wallet connects again by itself, with pauses of up to 30 seconds. `disconnect` stops that. After a change of the network with `network`, type `connect` again.

## 3. Create the wallet and its keys

`me` is a wallet name; choose your own if you prefer. Enter a new password twice and keep it safe: nobody can recover it for you. Later `pq` commands ask for it again. The wallet file is kept in `~/.kaspa`.

```text
pq create me
pq keys generate 2 2 1
```

This makes five keys: two for receiving payments, two for change and one for mining rewards. They are saved but cannot be used until you finish the backup step.

## 4. Back up the keys

The wallet does not use new keys until you confirm that a checked copy exists on another device. **If you lose both the wallet and the backup, the coins are gone.** To open the backup you also need the password.

**Export.** Replace `YOU` with your Linux user name. The command prints the SHA-256 of the file; you need it below.

```text
pq backup export /home/YOU/qaspa-backups/me-0.wallet
pq backup verify 0 /home/YOU/qaspa-backups/me-0.wallet
```

**Copy the file to another device.** Leave the wallet open. For example, run this on your other computer:

```sh
scp YOU@SERVER:qaspa-backups/me-0.wallet .
sha256sum me-0.wallet
```

On a Mac, use `shasum -a 256 me-0.wallet`. The value must be the same as the one printed by the export. If it differs, delete the copy and copy the file again.

**Confirm.** Only when the copy on the other device has the right value, return to the wallet. Put that value instead of `SHA256` and say where the copy really is:

```text
pq backup custody 0 SHA256 my laptop, Documents folder
```

**Checkpoint:** the wallet must report `batch 0 covered`.

`0` is this key batch's number. After another `pq keys generate`, use the new batch number and a new backup filename for the same export, verify, copy and custody steps. An older backup cannot recover keys generated later. Keep the existing backups too.

## 5. Get your addresses

```text
pq payout
pq receive first-payment
```

- `pq payout` prints your reusable mining reward address. Use it only if you choose to [start mining](mine.md).
- `pq receive` prints an address to give to somebody who pays you. `first-payment` is a label of your choice; use a new one for every payment you expect.

Both addresses must start with `qaspa-test2`. A new wallet has no coins. Receive a payment from another tester, or mine and wait for the rewards to mature.

Use `pq keys list` to check remaining keys and capacity. If fresh keys run out, generate and back up another batch before requesting more addresses or sending a payment that needs change.

## Next time

Start the wallet again from the Linux shell:

```sh
cd ~/qaspa && ./kaspa-cli
```

It remembers the network, but not the node. Inside the wallet, reconnect and open it (`me` is the name from step 3):

```text
connect wss://testnet-rpc.qaspa.tech
pq open me
pq balance
```

## Send a payment

Amounts are in sompi: **1 coin = 100,000,000 sompi**. You need a synced node and enough `spendable` balance for the payment and fee. Replace `ADDRESS` with the recipient's full Qaspa Testnet receive address. This sends one coin with a fee cap of 0.01 coin:

```text
pq send ADDRESS 100000000 1000000
```

Check the printed destination, amount and fee cap before entering your password. The wallet then prints an operation id; save it and check the payment with:

```text
pq status OPERATION_ID
```

`accepted` means accepted in your node's current view; it can change after a reorganization. Mining rewards must [mature before spending](mine.md#3-see-your-coins).

If the wallet or connection stops during a send, keep the wallet file and use `pq status OPERATION_ID`. If no id was printed, `pq status` lists saved operations. If a retry is needed, use `pq resume OPERATION_ID`: it resubmits the saved transaction bytes. Do not run a new `pq send` to retry an uncertain payment.

## Restore from a backup

On a new Linux x86_64 computer, download the same wallet release, copy over your backup, connect as in step 2 and run:

```text
pq restore /home/YOU/qaspa-backups/me-0.wallet
pq balance
```

Enter the password used when that backup was exported. Restoring keeps the saved keys for discovering funds, but retires unused keys from new issuance because their later use is unknown. To issue new addresses or get fresh change keys, run `pq keys generate 2 2 1`, then repeat step 4 with the new batch number and filename.

A backup contains the keys and operations saved when it was made. It cannot recover later keys or missing payment records. Keep the original wallet file if you still have it; do not recreate uncertain sends after restoring an older copy.

## If something goes wrong

| What you see | What to do |
|---|---|
| `GLIBC_2.39 not found` | Your Linux is too old. Use Ubuntu 24.04 or newer |
| Cannot connect | Check the endpoint in JOIN.md. For a local node, check `docker ps` and use `ws://127.0.0.1:17210`. |
| `Too many coins for the public wallet address` | The public endpoint does not serve addresses that hold more than 5,000,000 coins in total. Connect to your own node |
| `Insufficient funds` after mining | A reward can be spent only after 1,000 DAA, about 100 seconds at full speed. Wait and try again |
| No covered key available | Finish step 4 for the new batch; after a restore, generate and back up a fresh batch |

Report other problems in [Qaspa issues](https://github.com/qaspa-org/qaspa/issues). Never post wallet files, backup files or passwords.
