# Services for a pq-testnet-2 node

PostgreSQL, the indexer, the REST API, the Socket.IO server and the Explorer, on the same host as an archival node started from [the parent directory](../README.md). This is a separate Compose project with its own database: it does not touch the node, the devnet Compose project (`services/docker-compose.yml`) or a pilot.

Everything listens on `127.0.0.1`. The indexer, the API and the Socket.IO server run on the host network, because the node's gRPC (`127.0.0.1:16210`, `NODE_RPC` in `.env`) is reachable only there, and Socket.IO refuses a plaintext node connection that is not loopback.

| Port on 127.0.0.1 | Service |
|---|---|
| 3000 | Explorer |
| 5433 (`PG_PORT`) | PostgreSQL |
| 8080 | REST API |
| 8081 | Socket.IO |

## Start

The node must run with `utxoindex = true` and hold the chain from genesis (`archival = true` from the first block).
It must also have at least one peer and a recent block: a node without peers never reports itself synced, and the indexer and the Socket.IO server wait (`lagging`, "No eligible endpoint") until it does. So on a new network connect the nodes and start mining first.

```sh
cp .env.example .env && chmod 600 .env   # fill in QASPA_SERVICES_SHA, QASPA_PG_DIR and PG_PASSWORD
docker compose config --format json | python3 check.py
docker compose build
docker compose up -d
docker compose ps -a                     # migrate: Exited (0); the others: Up
```

`check.py` reads only the rendered configuration: it starts nothing, contacts no node or database and never prints the password. It refuses mixed networks, a database of another project, a node address Socket.IO cannot reach without TLS, ports open to other hosts and Explorer addresses the browser would block. Run it again after every change of `.env` or an override file.

`migrate` applies the database schema once, then the indexer and the API start. The indexer compares the genesis of the node with the profile and stops on any other network.

## Check

```sh
curl -sS http://127.0.0.1:8080/ready     # index: history from genesis, distance to the node
curl -sS http://127.0.0.1:8081/ready     # subscription to the node
docker compose logs --tail 50 indexer
```

`/ready` of the API answers 503 while the indexer catches up.

To open the Explorer from your computer, forward the three ports and visit http://127.0.0.1:3000:

```sh
ssh -N -L 3000:127.0.0.1:3000 -L 8080:127.0.0.1:8080 -L 8081:127.0.0.1:8081 USER@HOST
```

The addresses the browser calls are fixed when the Explorer image is built. After changing `API_URL`, `SOCKET_URL` or `EXPLORER_ORIGIN` in `.env`, run `docker compose build explorer && docker compose up -d`.

## Stop

`docker compose stop` stops the Services and leaves the node running. The database stays in `QASPA_PG_DIR`; the indexer continues from its saved position after `docker compose start`.
