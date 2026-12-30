# Receipt: loss of a node or of the wallet entry on pq-testnet-2 (30 December 2026)

A record of tests that were actually run. All times are UTC. Durations have an error of about 2 seconds.

## What was tested

| Part | Version |
|---|---|
| Nodes and wallet nodes | `kaspad` `pq-testnet-2-0.1.3` |
| Released wallet | `kaspa-cli` `pq-testnet-2-0.1.3` |
| Fixed wallet | built from #377 at `beec01db8`. For the loss of the entry also with the reconnect loop that comes with this record (`wallet/core/src/wallet/connection.rs`) |
| Services on the stand | API, Explorer and landing of #376 at `701cafa75`; indexer and Socket.IO of `3b94189f9`, which #376 does not change |
| Wallet entry and node switch | private infrastructure repository, `5986596` and `8905463` |

Wallets use one address, `wss://testnet-rpc.qaspa.tech`. nginx and HAProxy behind it are on a server without a node. HAProxy sends a wallet to the wallet node next to `testnet-02.qaspa.tech` (node 2), or to the one next to `testnet.qaspa.tech` (node 1).

## Wallet: loss of a node

Real wallets on the public network, from a computer outside of the servers. "Silent" means that packets to one node were dropped without closing the connections, as when a server loses power.

| Failure | Connected again after | Balance | Payment | Incoming payment reported |
|---|---|---|---|---|
| Wallet node 2 stopped | under 1 s | right | accepted | yes |
| Wallet node 1 stopped | under 1 s | right | accepted | yes |
| Silent loss of node 2 | 11 s | right | accepted | fixed wallet yes, 0.1.3 no |
| Silent loss of node 1 | 11 s | right | accepted | fixed wallet yes, 0.1.3 no |

A wallet node that has just started answers "synced" while its height still lags. The entry gave it no wallets until it was within 100 blocks of the other one.

## Wallet: the connection breaks while a payment is sent

One open wallet, the fixed build. A small program between the wallet and the public address dropped exactly one message and cut the connection.

| Lost message | State in the wallet | `pq resume` | Result |
|---|---|---|---|
| The node's answer to `SubmitTransaction` | `possibly submitted`, then `accepted` from the node's view | sent nothing | one payment, the same transaction ID |
| `SubmitTransaction` itself | `possibly submitted` | sent the saved bytes again | one payment, the same transaction ID |

The receiver had each payment once: its balance was the exact sum of the payments minus its own two payments and their fees.

## Wallet: loss of the entry itself

Port 443 of the entry was closed for the test computer only.

| Failure | 0.1.3 | Fixed wallet |
|---|---|---|
| Entry refuses connections for 40 s | stays disconnected until `connect` | back by itself 28 s after the entry returned |
| Entry silent for 65 to 75 s | shows "connected" for 4 minutes | noticed after 37 s, back 2 s after the entry returned |

The wallet asks its node for a sign of life every 15 seconds and gives up on it after 30 seconds of silence, so it notices a silent loss within about 45 seconds. Between attempts it waits 6, 2, 4, 8, 16 and then 30 seconds.

`pq watch` during a silent loss of 50 s: it subscribed again when the entry was back and reported the payment sent after that.

## Wallet: the reserve entry

A second entry now runs next to wallet node 2, with the same name, the same limits and the same two wallet nodes behind it. It has its own certificate, nginx, HAProxy and tunnel to node 1, and needs nothing from the main entry. The switch between the two is a change of the DNS record by hand.

Two open wallets, one paying and one in `pq watch`. For the test the name was changed only on the test computer, and the entry in use was closed for that computer only, silently.

| Direction | Name changed after the loss | Connected again after the change | Then |
|---|---|---|---|
| Main to reserve | 18 s | both after 18 s | balance right, payment accepted and reported by `pq watch` |
| Reserve to main | 14 s | 9 s and 30 s | payment submitted and reported by `pq watch` |

- The real DNS record was tried separately, by the owner of the zone: its TTL is now 60 s, it was pointed to the reserve and back, and public DNS and a new `wss://` connection were right in both directions. That check had no open wallet, subscription or payment.
- With the real record an open wallet also has to wait until its resolver forgets the old address, about 60 s.
- A payment started 1 s after the loss ended with an error before anything was sent: the wallet could not read its coins. No operation was left behind, and a new payment worked.
- An open wallet stays on the entry it is connected to. After the record is changed back it moves only when that connection ends.
- A payment that arrived just before the loss was in the balance but `pq watch` printed no line for it. Fixed in this change and tried again: a payment made 9 s after the receiver had lost its entry was reported once, right after it was connected through the other entry. The balance was the exact sum of all payments.

Load on the server of the reserve entry, which also has an archival node, wallet node 2 and the Services. Simulated wallets, each with a subscription to the DAA score and one request every 2 seconds, through nginx, TLS and HAProxy of the reserve. One wallet node takes at most 200.

| | No wallets | 60 wallets | 180 wallets |
|---|---|---|---|
| Archival node, cores | 0.37 | 0.33 | 0.39 |
| Wallet node 2, cores | 0.27 | 0.30 | 0.46 |
| nginx, HAProxy and filter, cores | 0.03 | 0.43 | 1.10 |
| Idle processor time of 6 cores, the test program included | 71 % | 65 % | 42 % |
| Answer to a wallet, median and 99 % | | 8 and 55 ms | 35 and 650 ms |
| Newest block in the Explorer, at most | 5 s old | 6 s old | 7 s old |

Memory of both nodes stayed the same within 0.03 GB, and no connection failed.

## Services: a node that answers but stands still

A private stand with its own chain from the pq-testnet-2 genesis, about 9 blocks per second, and the node switch with its production settings: 600 blocks of lag, three checks in a row, 5 minutes before the return.

| Time | Event |
|---|---|
| 13:54:00 | node 1 loses its link to the miner: it answers "synced" and stays at height 3314 |
| 13:55:36 | the switch moves the Services to node 2, 96 s after the failure |
| 13:55:55 | index, API, Socket.IO, Explorer and the graph on the landing are fresh, 19 s after the switch |
| 13:56:10 | node 1 gets its link back and catches up |
| 14:01:34 | the Services are back on node 1 |

- No Service was restarted.
- At the end, with the miner stopped: 9736 blocks in the index and the same 9736 hashes on both nodes, none missing, none twice. The block counter and the supply counter equalled the real count and sum.
- Below the limit nothing switches: with fake nodes a lag of 500 blocks caused no switch.
- A node that does not answer at all (process paused): on node 2 after 30 s, index level again after 34 s.

## Services of the public network: a node that does not answer

After the rollout of #376 (`e4c9acc8e`) the Services of the public testnet use the node switch. For 60 s the switch could not reach the node of its own server, node 2. A client outside of the servers read the public Explorer every 3 seconds and listened to its live feed.

| Time | Event |
|---|---|
| 14:55:52 | node 2 is out of reach for the switch |
| 14:56:19 | the switch moves the Services to node 1, 27 s after the failure |
| 14:56:30 | the public Explorer shows fresh blocks, 38 s after the failure; until then its API gave 503 or no answer in time |
| 14:56:52 | node 2 is within reach again |
| 15:01:57 | the Services are back on node 2; the client got no error |

- No Service was restarted.
- After both switches the last 12000 blocks in the index had no missing parent and no duplicate, and the block counter equalled the real count.

## Not run

- Power-off of a whole server. Only links and single programs were stopped.
- Loss of the entry's server for all wallets.
- An open wallet with a subscription and a payment during a change of the real DNS record. The two halves were tested apart.
- Large lists of coins under load: the simulated wallets asked for the state of the node only.
- Loss of the server with the database: the Explorer has no replica.
- A node that answers but stands still, with the Services of the public network. There only a node that does not answer was tried.
- More than three wallets at once during a failure.
