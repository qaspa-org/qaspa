# Qaspa Testnet Admin (Flutter)

Melos/pub workspace: `apps/admin` (the app), `packages/core/*` (domain + data: HTTP/WebSocket clients for the
testnet controller), `packages/features/*` (dashboard, nodes, miners, logs, DAG), `packages/ui/admin_design_system`.

The app reads one backend, the testnet controller (`testnet/controller`). The controller observes the nodes and
miners and serves the web build, its API and its WebSockets from one loopback port. It has two sources:

| `CLUSTER_SOURCE` | Nodes and miners | Lifecycle |
|---|---|---|
| `docker` (default) | the labelled containers of the local Docker devnet (`testnet/compose`) | the controller, only with `ALLOW_MUTATIONS=true` |
| `pilot` | the persistent PQ devnet of [`testnet/pilot`](../pilot/README.md): node gRPC and miner `/stats` on loopback | `pilot start/stop/restart` only; the controller never starts, stops or signals them |

## Ports

Everything stays on loopback. The admin keeps clear of the Services ports.

| Component | Address | Owner |
|---|---|---|
| Admin controller: web UI, `/api/v1/*`, `/ws/events`, `/ws/logs`, `/ws/dag` | `127.0.0.1:8090` (`HTTP_BIND`) | this admin |
| Admin web dev server (`make dev`) | `127.0.0.1:3090` | this admin |
| Admin controller metrics database (Docker devnet) | `127.0.0.1:5434` | this admin |
| Services API (`/ready`, REST) | `127.0.0.1:8080` | Services, see below |
| Services Socket.IO | `127.0.0.1:8081` | Services |
| Explorer | `127.0.0.1:3000` | Services |
| Services PostgreSQL | `127.0.0.1:5432` | Services |
| Pilot nodes A/B/C: gRPC, P2P, wallet Borsh | `16610/16611/17610`, `16620/...`, `16630/...` | `testnet/pilot` |
| Pilot miners 1/2/3: `/stats` | `19090`, `19091`, `19092` | `testnet/pilot` |

App defaults (`--dart-define` overrides):

| Define | Default |
|---|---|
| `ADMIN_API_URL`, `CONTROLLER_BASE_URL` | `http://127.0.0.1:8090` |
| `EVENTS_WS_URL`, `LOGS_WS_URL`, `DAG_WS_URL` | `ws://127.0.0.1:8090/ws/events`, `.../ws/logs`, `.../ws/dag` |
| `SERVICES_API_URL` | `http://127.0.0.1:8090/api/v1/services` (the controller's read-only proxy of the Services `/ready`) |
| `ADMIN_ALLOW_MUTATIONS` | `false` |

Open the served UI as `http://127.0.0.1:8090/`, the origin the defaults use. On another origin (for example
`http://localhost:8090/` or the dev server), list it in the controller's `CORS_ALLOWED_ORIGINS`.

The Services card on the Dashboard reads `GET /ready` through the controller (`SERVICES_READY_URL`, default
`http://127.0.0.1:8080/ready`). The controller passes 200 and 503 (`not_ready`, same JSON) through and answers 502
with `{"error": ...}` when the API is unreachable. This way the Services API needs no admin origin in its
`CORS_ALLOWED_ORIGINS` (it allows only the Explorer, `http://127.0.0.1:3000`). To read the API directly instead,
build with `--dart-define=SERVICES_API_URL=http://127.0.0.1:8080`; then only the desktop app, or a web page on an
origin the API allows, can read it.

The card does not wait for the cluster data: it polls `/ready` on its own while the Cluster Overview below it is
still connecting to the controller or shows the controller's error. Through the proxy it depends on the controller
and says so: with the controller down the card shows `controller unreachable` (Services readiness unknown), with the
controller up but the Services API down it shows the controller's 502. With a direct `SERVICES_API_URL` the card
keeps working while the controller is down. The card names the path it uses (proxy or direct).

## Watch-only, browser origins

The admin only observes by default:

- The app shows no add/start/stop/restart/remove actions, and its API client refuses `POST`/`DELETE` without
  sending them.
- The controller answers every request other than `GET`/`HEAD`/`OPTIONS` with 403 unless `ALLOW_MUTATIONS=true`.
  With `CLUSTER_SOURCE=pilot` it stays watch-only even then.
- CORS headers are sent only for the origins in `CORS_ALLOWED_ORIGINS` (comma-separated, never `*`; empty by
  default).
- WebSocket handshakes and mutating requests are also checked against `Origin`, because CORS does not cover them.
  Allowed are: the origins in `CORS_ALLOWED_ORIGINS`; the same origin as the controller (`Origin` is
  `http://` + `Host`) when `Host` is `127.0.0.1`, `localhost` or `[::1]`; and requests without `Origin`. Browsers
  always send `Origin` on these requests, so a missing one means curl, websocat or the desktop app, which can reach
  the loopback port anyway. Any other origin gets 403, including a DNS-rebound name and `null`.

The admin is private. The controller listens on `127.0.0.1:8090` by default, and Compose publishes it on
`127.0.0.1` only. To reach it on a server, use an SSH tunnel such as `ssh -L 8090:127.0.0.1:8090 <host>` and open
`http://127.0.0.1:8090/`. Do not publish the port. For now there is no login, and the checks above are the whole
access model.

For a throwaway local Docker devnet only, both sides can opt in to changes. From `testnet/`:

```bash
make up-admin ALLOW_MUTATIONS=true   # web build with ADMIN_ALLOW_MUTATIONS=true, controller recreated with ALLOW_MUTATIONS=true
make add-miners ALLOW_MUTATIONS=true # add-miner/add-miners/up-dag refuse to run without it
make up-admin                        # back to watch-only (rebuild + recreate)
```

`ADMIN_ALLOW_MUTATIONS` follows `ALLOW_MUTATIONS` unless given. `make up`, `make up-admin` and `make build-controller`
recreate the controller container (`--force-recreate`), so it picks up the setting and serves the current
`apps/admin/build/web`. `make build-flutter` builds with a host Flutter. `make build-flutter-docker` builds in
`ghcr.io/cirruslabs/flutter:3.35.7` (compose service `admin-web`). Both pass the setting as
`--dart-define=ADMIN_ALLOW_MUTATIONS=...`.

## Persistent PQ devnet (testnet/pilot)

The admin's Nodes, Miners and DAG views can show the persistent PQ devnet started by `testnet/pilot`. Its three
nodes and two (optionally three) miners are host processes owned by the pilot launcher. Run the controller on the
same host with `CLUSTER_SOURCE=pilot`:

```bash
# on the pilot host, after `pilot start`
cd testnet && make build-flutter-docker            # or build-flutter
make run-controller-pilot PILOT_HOME=$QASPA_HOME DATABASE_URL=postgres://USER:PASSWORD@127.0.0.1:5432/qaspa_admin
```

- The controller needs a PostgreSQL database for its metrics history. Use a separate database, not the Services
  database.
- The endpoints have one source, the pilot. The target runs `pilot status --json` once and turns its
  `nodes.*.grpc`/`nodes.*.ports` and `miners.*.stats_endpoint`/`node` into `PILOT_NODES` (`name=host:grpc[/p2p]`) and
  `PILOT_MINERS` (`name=host:stats@node`) with `testnet/scripts/pilot_endpoints.py`. The controller has no built-in
  pilot ports: with `CLUSTER_SOURCE=pilot` and either variable unset it stops with an error that says how to set them.
- Every miner slot the pilot reports is listed, also one that is not started. `miner-3` shows as `unreachable` until
  `pilot miner stop` and `pilot miner start --count 3`, then turns `running` without a controller restart.
- To override, set `PILOT_NODES` and `PILOT_MINERS` yourself; the target then uses them as given. Set `PILOT` if
  `pilot.py` needs another interpreter, for example `PILOT="/opt/venv/bin/python pilot/pilot.py"`.
- Each endpoint is probed every `POLL_INTERVAL_MS` (2 s). One that accepts a TCP connection is `running` and is read
  with the controller's existing gRPC monitor (`getBlockDagInfo`, peers, server info, mempool) and miner `/stats`
  poller. Otherwise it shows as `unreachable` and recovers on its own once the pilot restarts it.
- The DAG view connects to the selected node's gRPC like in the Docker devnet.
- Logs are not streamed in this mode; the Logs page says to use `pilot logs <component>` on the host.

Operators reach the admin over SSH, next to the Services forwards from the pilot README:

```bash
ssh -N -L 8090:127.0.0.1:8090 user@server
# then open http://127.0.0.1:8090/
```

### Services (not on master yet)

The Services side (indexer, API, Socket.IO, Explorer and its pilot launcher `pilot.sh`) is in PR
[#55](https://github.com/qaspa-org/qaspa/pull/55), branch `mvp/services-recovery`, not on master yet. See
`services/release-bundle/PILOT.md` and `services/release-bundle/services.env.example` there. Its endpoints are the
ones in the ports table: API `127.0.0.1:8080`, Socket.IO `127.0.0.1:8081`, Explorer `127.0.0.1:3000`. The admin
only reads the API's `/ready`, through the controller. Without Services running, the Dashboard's Services card shows
the 502 from the controller and an operator hint; the cluster views work regardless.

## Run locally

Requires Flutter >= 3.35 (checked with 3.35.0 and 3.35.7). `fl_chart` ^1.1.1 needs `vector_math` ^2.2.0, and Flutter
3.32 pins `vector_math` 2.1.4, so `flutter pub get` fails there (checked with 3.32.8), although the pubspecs still
declare `flutter: ">=3.32.0"`.

```bash
cd testnet && make up          # Docker devnet + controller on http://127.0.0.1:8090/ (serves apps/admin/build/web)
make dev                       # Flutter dev server on http://127.0.0.1:3090 (needs a controller, e.g. make run-controller)
make run-controller            # cargo controller on 127.0.0.1:8090, allows the dev server origins
```

Or the app directly:

```bash
cd testnet/admin_flutter && flutter pub get && cd apps/admin
flutter run -d macos                                                  # desktop: no browser origin involved
flutter run -d chrome --web-hostname 127.0.0.1 --web-port 3090       # web: the controller must list this origin
```

Checks: `flutter analyze` and `flutter test` in each package (or `melos run analyze` / `melos run test`), and
`cargo test -p testnet-controller` for the controller.
