# Qaspa Testnet Admin (Flutter)

Melos/pub workspace: `apps/admin` (the app), `packages/core/*` (domain + data: HTTP/WebSocket clients for the
testnet controller), `packages/features/*` (dashboard, nodes, miners, logs, DAG), `packages/ui/admin_design_system`.

The app talks to two backends, both over plain HTTP/WebSocket on loopback:

| Backend | Default | Override (`--dart-define`) | Used by |
|---|---|---|---|
| Testnet controller (`testnet/controller`) | `http://localhost:8081`, `ws://localhost:8081/ws/...` | `ADMIN_API_URL`, `EVENTS_WS_URL`, `LOGS_WS_URL`, `CONTROLLER_BASE_URL`, `DAG_WS_URL` | Cluster overview, Nodes, Miners, Logs, DAG |
| Qaspa services API (`services/api`) | `http://127.0.0.1:8080` | `SERVICES_API_URL` | Services card on the Dashboard (`GET /ready`) |

## Watch-only

The admin only observes. By default the UI shows no add/start/stop/restart/remove actions and the API client
refuses `POST`/`DELETE` without sending them. The controller is watch-only too: unless `ALLOW_MUTATIONS=true`, it
answers every request other than `GET`/`HEAD`/`OPTIONS` with 403. It sends no CORS headers unless
`CORS_ALLOWED_ORIGINS` lists origins (never `*`).

Ports: the controller binary binds `127.0.0.1:8080` by default (`HTTP_BIND`), which is also the services API's
port. The app expects the controller on `8081`, so run it there (`make run-controller`, or
`HTTP_BIND=127.0.0.1:8081`) whenever the services API is on `8080`.

For a throwaway local devnet only, both sides can opt in to cluster changes:
`--dart-define=ADMIN_ALLOW_MUTATIONS=true` for the app and `ALLOW_MUTATIONS=true` for the controller (the
`make add-miner(s)` / `make up-dag` recipes need the controller opt-in).

## Run locally

Requires Flutter >= 3.35 (the lockfile pins vector_math 2.2.0).

```bash
cd testnet/admin_flutter
flutter pub get
cd apps/admin
flutter run -d macos                       # desktop: no browser CORS involved
flutter run -d chrome --web-port=3000      # web: the controller must list this origin (make run-controller does)
```

Local devnet with the controller (from `testnet/`): `make up` (Docker, controller on `127.0.0.1:8081`) or
`make run-controller` (cargo, `127.0.0.1:8081`, allows `http://localhost:3000` and `http://127.0.0.1:3000`).

Checks: `flutter analyze` and `flutter test` in each package (or `melos run analyze` / `melos run test`).

## Closed pilot over an SSH tunnel

The pilot (`services/release-bundle/PILOT.md`) keeps the node, API, Socket.IO and Explorer on the server's
loopback and runs no testnet controller. Forward the API only:

```bash
ssh -N -L 8080:127.0.0.1:8080 <you>@<server>
cd testnet/admin_flutter/apps/admin
flutter run -d macos --dart-define=SERVICES_API_URL=http://127.0.0.1:8080
```

The Services card then shows the API status, every `/ready` check, the network and the index cursor DAA vs the
node's virtual DAA. The controller-backed parts (cluster, nodes, miners, logs, DAG) show "unavailable" there.

- The pilot API only allows the Explorer origin (`CORS_ALLOWED_ORIGINS=http://127.0.0.1:3000`). A web build
  works if it uses exactly that origin and the Explorer's port 3000 is not forwarded at the same time:
  `flutter run -d chrome --web-hostname 127.0.0.1 --web-port 3000`. On any other origin, use the desktop build.
- If you also forward the Explorer's ports (`-L 8081:... -L 3000:...`), local `8081` is the pilot's Socket.IO, not a
  controller; the cluster pages just fail to load. Nothing is sent to it but `GET`s and WebSocket opens.
