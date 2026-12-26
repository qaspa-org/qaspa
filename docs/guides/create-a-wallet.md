# Create a wallet

The wallet holds the keys that own your coins. You need it before mining, because the miner sends rewards to an address of your wallet.

> **Test coins have no value**, and the test network can be reset. Do not reuse a password that protects anything real.

## What you need

- **Linux x86_64** with glibc 2.39 or newer, for example Ubuntu 24.04. The wallet does not create keys on macOS or Windows; use a Linux server or virtual machine.
- A running node on the same computer: [Run a node](run-a-node.md).

## 1. Download

```sh
URL=https://github.com/qaspa-org/qaspa/releases/download/pq-testnet-2-0.1.0
FILE=qaspa-pq-testnet-2-programs-linux-x86_64.tar.gz
mkdir -p ~/qaspa ~/qaspa-backups && cd ~/qaspa &&
  curl -fLO $URL/$FILE && curl -fLO $URL/SHA256SUMS &&
  grep " $FILE\$" SHA256SUMS | sha256sum -c - &&
  tar -xzf $FILE && ./kaspa-cli
```

You must see `qaspa-pq-testnet-2-programs-linux-x86_64.tar.gz: OK`. If a download or the check fails, the commands stop there and the wallet does not start. Do not go on; run the block again.

The last command opens the wallet's own command line. The commands below are typed there, not in the normal shell. To leave it, type `exit`.

## 2. Connect to your node

```text
network testnet-2
connect ws://127.0.0.1:17210
```

## 3. Create the wallet and its keys

`me` is the name of the wallet; choose any. You are asked for a new password twice, and nobody can recover it for you. After that, every `pq` command asks for it again. The wallet file is kept in `~/.kaspa`.

```text
pq create me
pq keys generate 2 2 1
```

This makes five keys: two to receive payments, two for change and one for mining rewards.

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

`0` is the number of this group of keys. If you run `pq keys generate` again, the new group gets the next number and needs its own export, copy and confirmation.

## 5. Get your addresses

```text
pq payout
pq receive first-payment
```

- `pq payout` prints the address for mining rewards. You need it to [start mining](mine.md).
- `pq receive` prints an address to give to somebody who pays you. `first-payment` is a label of your choice; use a new one for every payment you expect.

Both addresses start with `qaspa-test2`.

## Next time

The wallet remembers the network, but not the node:

```text
connect ws://127.0.0.1:17210
pq open me
pq balance
```

## Send a payment

Amounts are in sompi: 1 coin is 100,000,000 sompi. This sends one coin and pays a fee of at most 0.01 coin:

```text
pq send ADDRESS 100000000 1000000
```

It prints an operation id. Check the payment with it:

```text
pq status OPERATION_ID
```

`accepted` means the payment is in the blockchain. A reward from mining can be spent only after it matures; see [Mine](mine.md#3-see-your-coins). If the wallet or the connection stops in the middle, do not send again: use `pq status`, then `pq resume OPERATION_ID`. It resubmits the same payment and cannot pay twice.

## Restore from a backup

On a new computer, download the wallet, connect as in step 2 and run:

```text
pq restore /home/YOU/qaspa-backups/me-0.wallet
pq balance
```

## If something goes wrong

| What you see | What to do |
|---|---|
| `GLIBC_2.39 not found` | Your Linux is too old. Use Ubuntu 24.04 or newer |
| Cannot connect | Check that the node runs: `docker ps`. Use the full address `ws://127.0.0.1:17210` |
| `Insufficient funds` after mining | A reward can be spent only after 1,000 DAA, about 100 seconds at full speed. Wait and try again |
| `pq payout` refuses | The backup is not confirmed yet. Finish step 4 |
