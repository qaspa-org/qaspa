#!/usr/bin/env python3.11
"""Services upgrade across a schema change (docs/product/execution/SERVICES_UPGRADE_TECH_PLAN.md).

Subcommands:
- `check`: every S0 condition that can be judged without writing anything, one line per check. Nothing is stopped,
  created or changed; the only file it writes is a probe pair for RENAME_EXCHANGE (plan 4.7), which it removes.
  Exit 0: every check passed; 1: a check failed; 2: invalid use.
- `prepare`: the same checks (a foreign session now refuses), then the operation's journal upgrades/<op>/state.json,
  the tool copy, a hot dump, the wheels of both venvs and explorer.next. The services keep running. It ends in
  PREPARED. Exit 1: refused, nothing written; 3: failed with an open operation.
- `apply <op>`: S1-S7 of a PREPARED operation (upgrade_run.py); any failure before DONE returns to the previous
  release.
- `recover <op>`: an operation that ended in S0 becomes ABORTED (the dump and the journal kept); any later one returns
  to the previous release: RESTORED, RESTORED_STOPPED or RESTORE_INCOMPLETE (plan 4.2, 4.6).
- `rollback <op>`: a DONE operation back to the previous release while the window of plan 4.3 is open; the same
  steps and end states as recover (plan 4.6). Outside the window it refuses before changing anything.
- `cleanup <op>`: what a finished operation keeps: after DONE the __prev_ copy and the previous release's files (only
  once the window is closed, or with --no-rollback); after a return the __failed_ database and the candidate's files;
  the wheels; the dump after 30 days (plan 4.11).

    python3.11 -I -B <candidate>/services/release-bundle/upgrade.py check --home "$QASPA_HOME" --candidate <candidate>
"""
import argparse
import contextlib
import ctypes
import ctypes.util
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import pgconn  # noqa: E402  (the candidate's own module, next to this file)
sys.modules.setdefault("upgrade", sys.modules[__name__])   # run as a script: `import upgrade` is this module

FINAL = {"DONE", "ABORTED", "RESTORED", "RESTORED_STOPPED"}
OP_ID_LENGTH = 25            # YYYYmmddTHHMMSSZ-<8 hex> (plan 4.11)
IDENTIFIER_BYTES = 63        # PostgreSQL truncates longer identifiers silently
GB = 1024 ** 3
DUMP_RATIO = 0.075           # dump/database size when no dump exists yet (plan 2; 0.9 / 12, not measured)
LOCAL_HOSTS = {"", "localhost", "127.0.0.1", "::1"}
URL_FIELDS_REFUSED = ("options", "application_name", "service")   # hidden destinations or overrides of PGOPTIONS / PGAPPNAME (plan 3.2)


def check(name, status, message):
    return {"check": name, "status": status, "message": message}


# --- pure rules (unit-tested without PostgreSQL) ------------------------------------------------------------------

def marker_check(states):
    """states: {op: state}. An operation not in a final state blocks every new one (plan 4.8)."""
    open_ops = sorted(op for op, state in states.items() if state not in FINAL)
    if open_ops:
        return check("marker", "fail", f"operation {open_ops[0]} is {states[open_ops[0]]}, not finished; run "
                                       f"upgrades/{open_ops[0]}/tool/upgrade.py recover {open_ops[0]} first")
    return check("marker", "ok", "no unfinished upgrade operation")


def schema_check(live, applied, installed, candidate):
    """Rule 3.1. live: the newest applied version; applied: set of applied versions; installed/candidate:
    {"version", "migrations": {version: bytes}, "supported_from"} of each bundle."""
    n, m = live, candidate["version"]
    problems = []
    if installed["version"] != n:
        problems.append(f"the installed bundle declares schema {installed['version']}, the database is at {n}")
    if applied != set(installed["migrations"]):
        extra, missing = sorted(applied - set(installed["migrations"])), sorted(set(installed["migrations"]) - applied)
        problems.append(f"hybrid database: applied migrations differ from the installed bundle's "
                        f"(not in the bundle {extra}, not applied {missing})")
    if problems:
        return check("schema", "fail", "; ".join(problems))
    if m == n:
        return check("schema", "fail", f"the candidate has the same schema {n}: this is a compatible update "
                                       "(PILOT.md update), not an upgrade")
    if not candidate["supported_from"] <= n < m:
        return check("schema", "fail", f"the candidate (schema {m}) upgrades only from schema "
                                       f"{candidate['supported_from']}..{m - 1}; the database is at {n}")
    changed = sorted(v for v, text in installed["migrations"].items() if candidate["migrations"].get(v) != text)
    if changed:
        return check("schema", "fail", f"the candidate changes or lacks applied migrations {changed}")
    return check("schema", "ok", f"{n} -> {m}: supported predecessor, applied migrations unchanged")


def readers_check(text, target):
    """upgrade.readers (plan 4.5): JSON {"readers": [{"name", "stop", "schema": [min, max] | "unknown"}]}.
    Every external reader of the database must declare a schema range that includes the target."""
    if text is None:
        return check("readers", "fail", "no $QASPA_HOME/upgrade.readers: declare every external reader of the "
                                        'database, or {"readers": []} if there is none (PILOT.md)')
    try:
        readers = json.loads(text)["readers"]
        assert isinstance(readers, list)
        for r in readers:
            assert isinstance(r, dict) and isinstance(r.get("name"), str) and r["name"] and isinstance(r.get("stop"), str)
            s = r.get("schema")
            assert s == "unknown" or (isinstance(s, list) and len(s) == 2 and all(type(x) is int for x in s) and s[0] <= s[1])
    except (ValueError, KeyError, TypeError, AssertionError):
        return check("readers", "fail", 'upgrade.readers is not {"readers": [{"name", "stop", "schema": [min, max] '
                                        '| "unknown"}]}')
    bad = [r["name"] for r in readers if r["schema"] == "unknown" or not r["schema"][0] <= target <= r["schema"][1]]
    if bad:
        return check("readers", "fail", f"readers without schema {target} in their declared range: {', '.join(bad)}")
    names = ", ".join(r["name"] for r in readers) or "none declared"
    return check("readers", "ok", f"every external reader supports schema {target} ({names}); stop them before the "
                                  "upgrade, start them after DONE")


def url_check(parsed):
    """parsed: {keyword: Field} of DATABASE_URL (plan 6, 3.2, 2)."""
    problems = []
    try:
        pgconn.validate_destination_environment(parsed)
    except pgconn.Refused as e:
        problems.append(str(e))
    orphans = sorted(k for k, f in parsed.items() if f.envvar is None)
    if orphans:
        problems.append(f"sets {', '.join(orphans)}, which a client program cannot take from the environment")
    refused = [k for k in URL_FIELDS_REFUSED if k in parsed]
    if refused:
        problems.append(f"sets {', '.join(refused)}, which would override the operation's destination, timeouts or session names")
    host = parsed["host"].value if "host" in parsed else ""
    hosts = host.split(",")
    if len(hosts) != 1 or not (hosts[0] in LOCAL_HOSTS or hosts[0].startswith("/")):
        problems.append(f"host {host!r} is not this host (127.0.0.1, localhost or a unix socket): the free space of "
                        "the database cannot be checked")
    address = parsed["hostaddr"].value if "hostaddr" in parsed else ""   # libpq connects here, whatever host says
    if address and address not in LOCAL_HOSTS:
        problems.append(f"hostaddr {address!r} is not this host: the free space of the database cannot be checked")
    if problems:
        return check("connection", "fail", "DATABASE_URL " + "; ".join(problems))
    return check("connection", "ok", "DATABASE_URL: local server, no field the operation cannot pass on")


def names_check(database, prev_left):
    limit = IDENTIFIER_BYTES - len("__failed_") - OP_ID_LENGTH
    if len(database.encode()) > limit:
        return check("names", "fail", f"database name {database!r} is too long: {database}__failed_<op> would exceed "
                                      f"{IDENTIFIER_BYTES} bytes (the name may have at most {limit})")
    if prev_left:
        ops = sorted({n.rpartition("__prev_")[2] for n in prev_left})
        return check("names", "fail", f"{', '.join(prev_left)} of a previous operation still exist; remove it first: "
                     + "; ".join(f"python3.11 -I -B $QASPA_HOME/upgrades/{o}/tool/upgrade.py cleanup --home $QASPA_HOME {o}"
                                 for o in ops))
    return check("names", "ok", f"{database}__prev_<op> and __failed_<op> fit; no previous copy left")


def space_check(c, r, wal_extra, d, volumes):
    """Plan 2: C (copy) and R (rebuilt relations) on the data volume T, R + max_wal_size + wal_keep_size on the WAL
    volume W, D (dump) on the backups volume K; terms on one file system add up. volumes: {"T"|"W"|"K": (device,
    free, total)}. Each file system must keep max(5 GB, 15 %) free after the operation."""
    need, seen = {}, {}
    for role, amount in (("T", c + r), ("W", r + wal_extra), ("K", d)):
        device, free, total = volumes[role]
        need[device] = need.get(device, 0) + amount
        seen.setdefault(device, (free, total, []))[2].append(role)
    short = []
    for device, (free, total, roles) in seen.items():
        floor = max(5 * GB, total * 0.15)
        if free - need[device] < floor:
            short.append(f"{'+'.join(roles)}: needs {need[device] / GB:.1f} GB plus a {floor / GB:.1f} GB reserve, "
                         f"{free / GB:.1f} GB free")
    if short:
        return check("space", "fail", "not enough space before stopping anything: " + "; ".join(short))
    return check("space", "ok", f"copy {c / GB:.1f} GB, rebuilt {r / GB:.1f} GB, WAL {(r + wal_extra) / GB:.1f} GB, "
                                f"dump {d / GB:.1f} GB fit with the reserve")


def properties_check(role_settings, unsettable, tablespace):
    """Plan 4.6: the database properties recorded in S2 must be re-applicable by the owner at rollback."""
    problems = []
    if tablespace != "pg_default":
        problems.append(f"the database is in tablespace {tablespace}, not pg_default (orphan search, plan 2)")
    if role_settings:
        problems.append(f"per-role settings in this database ({', '.join(role_settings)}) need CREATEROLE to restore")
    if unsettable:
        problems.append(f"database settings only a superuser can set: {', '.join(unsettable)}")
    if problems:
        return check("db_properties", "fail", "; ".join(problems))
    return check("db_properties", "ok", "owner, privileges, connection limit, settings and comment can be restored")


# --- facts ---------------------------------------------------------------------------------------------------------

def manifest(bundle):
    m = json.loads((bundle / "release-manifest.json").read_text())
    migrations = {}
    for path in (bundle / "services/migrations").glob("*.sql"):
        if match := re.match(r"(\d+)_", path.name):
            migrations[int(match[1])] = path.read_bytes()
    schema = m["db_schema"]
    return {"manifest": m, "version": schema["version"], "migrations": migrations,
            "supported_from": schema.get("supported_from", schema["version"] - 1),
            "metadata": {e["version"]: e for e in schema.get("migration_metadata", [])}}


def read_env_file(path):
    env = {}
    for line in Path(path).read_text().splitlines():
        if line.strip() and not line.lstrip().startswith("#"):
            key, sep, value = line.partition("=")
            if sep:
                env[key.strip()] = value.strip().strip('"')
    return env


def read_pilot_env(home):
    """The pilot.env values the upgrade needs, as pilot.sh gets them: the file is shell code that bash sources after
    ops.sh, so $QASPA_HOME, $BACKUPS, quotes and comments mean what they mean there."""
    path = Path(home) / "pilot.env"
    if not path.exists():
        return {}
    names = ("PILOT_INSTANCE", "UPGRADE_PG_DATA_FS", "UPGRADE_PG_WAL_FS", "PILOT_CATCHUP_SECONDS")
    # Match pilot.sh: inherit exported variables and source under strict shell options. Do not
    # source in an `if`/`||` condition, which would disable errexit inside the entire file.
    try:
        r = subprocess.run(["bash", "-euo", "pipefail", "-c",
                            '. "$1"; . "$2" >/dev/null; shift 2; for n; do printf "%s\\0" "${!n-}"; done', "pilot.env",
                            str(Path(__file__).resolve().parent / "ops.sh"), str(path), *names],
                           capture_output=True, text=True, timeout=30, env={**os.environ, "QASPA_HOME": str(home)})
    except subprocess.TimeoutExpired as e:
        raise OSError(f"{path} cannot be read as shell code: timed out") from e
    values = r.stdout.split("\0")[:-1]
    if r.returncode != 0 or len(values) != len(names):
        # Shell diagnostics may contain expanded secrets from the operator's environment.
        raise OSError(f"{path} cannot be read as shell code: exit {r.returncode}")
    return {name: value for name, value in zip(names, values) if value}


def operation_states(home):
    states = {}
    for path in sorted((home / "upgrades").glob("*/state.json")):
        try:
            states[path.parent.name] = json.loads(path.read_text()).get("state", "unreadable")
        except ValueError:
            states[path.parent.name] = "unreadable"
    return states


def installed_check(home, candidate):
    """verify_tree of the candidate's ops.sh on the installed bundle against bundle.installed, or INSTALLED_SEAL and
    INSTALLED_COMMIT for an installation from before that record (plan 3.1)."""
    record = home / "bundle.installed"
    if record.exists():
        fields = dict(line.split("=", 1) for line in record.read_text().splitlines() if "=" in line)
        seal, commit, source = fields.get("seal", ""), fields.get("commit", ""), "bundle.installed"
    else:
        seal, commit, source = os.environ.get("INSTALLED_SEAL", ""), os.environ.get("INSTALLED_COMMIT", ""), "INSTALLED_SEAL"
    if not (re.fullmatch(r"[0-9a-f]{64}", seal) and re.fullmatch(r"[0-9a-f]{40}", commit)):
        return check("installed", "fail", "no bundle.installed record: pass INSTALLED_SEAL and INSTALLED_COMMIT of "
                                          "the installed release")
    r = subprocess.run(["bash", "-c", '. "$1"; verify_tree "$2" "$3" "$4"', "verify",
                        str(candidate / "services/release-bundle/ops.sh"), str(home / "bundle"), seal, commit],
                       capture_output=True, text=True, env={**os.environ, "QASPA_HOME": str(home)})
    if r.returncode != 0:
        return check("installed", "fail", f"the installed bundle is not release {commit} with seal {seal} ({source}): "
                                          + (r.stderr.strip().splitlines() or ["verify_tree failed"])[-1])
    return check("installed", "ok", f"installed bundle verified as {commit[:12]} ({source})")


def identity_check(installed, candidate):
    a, b = installed["manifest"]["profile"], candidate["manifest"]["profile"]
    if (a["genesis_hash"], a["chain_id"]) != (b["genesis_hash"], b["chain_id"]):
        return check("identity", "fail", "the candidate is another chain (genesis or chain id): a new instance")
    return check("identity", "ok", f"same chain {a['chain_id'][:12]}")


def rename_exchange_check(home):
    """Plan 4.7: the swap of bundle and bundle.next is one renameat2(RENAME_EXCHANGE)."""
    libc = ctypes.CDLL(ctypes.util.find_library("c"), use_errno=True)
    if not hasattr(libc, "renameat2"):
        return check("rename_exchange", "fail", "this C library has no renameat2 (Linux only)")
    try:
        probe = Path(tempfile.mkdtemp(prefix=".rename-exchange-", dir=home))
    except OSError as e:
        return check("rename_exchange", "fail", f"{home}: cannot create a probe directory: {e.strerror}")
    try:
        (probe / "a").mkdir()
        (probe / "b").mkdir()
        (probe / "a/mark").touch()
        at_fdcwd, exchange = -100, 2
        if libc.renameat2(at_fdcwd, str(probe / "a").encode(), at_fdcwd, str(probe / "b").encode(), exchange) != 0:
            return check("rename_exchange", "fail", f"{home}: renameat2(RENAME_EXCHANGE) failed: "
                                                    f"{os.strerror(ctypes.get_errno())}")
        if not (probe / "b/mark").exists() or (probe / "a/mark").exists():
            return check("rename_exchange", "fail", f"{home}: RENAME_EXCHANGE did not exchange the directories")
        return check("rename_exchange", "ok", f"{home} supports RENAME_EXCHANGE")
    finally:
        shutil.rmtree(probe, ignore_errors=True)


def own_pid(pidfile):
    """The pid of a service ops.sh started, or None if its .id record does not name that live process: after a crash or
    a reboot the pid may belong to another program (ops.sh: proc_identity, service_state)."""
    try:
        name, pid, boot, start = pidfile.with_suffix(".id").read_text().split()
        fields = Path(f"/proc/{int(pid)}/stat").read_text().rsplit(") ", 1)[1].split()
        now = Path("/proc/sys/kernel/random/boot_id").read_text().strip(), fields[19]
        same = name == pidfile.stem and pid == pidfile.read_text().strip() and now == (boot, start)
        return int(pid) if same else None
    except (OSError, ValueError, IndexError):
        return None


def loopback_ports(ss_output, pids, server_port):
    """Local ports of the loopback connections from `pids` to server_port, from `ss -Htnp`."""
    ports = set()
    for line in ss_output.splitlines():
        parts = line.split()
        if len(parts) < 6 or not any(int(p) in pids for p in re.findall(r"pid=(\d+)", parts[-1])):
            continue
        (address, port), (peer, peer_port) = (end.rsplit(":", 1) for end in parts[3:5])
        if peer_port == str(server_port) and all(a.strip("[]").removeprefix("::ffff:") in ("127.0.0.1", "::1")
                                                 for a in (address, peer)):
            ports.add(int(port))
    return ports


def own_backend_ports(run, server_port):
    """Local TCP ports of the connections of this installation's service processes (and their children) to PostgreSQL:
    their sessions are not foreign (plan 4.5). Unix-socket sessions cannot be matched and count as foreign."""
    pids = {pid for pid in map(own_pid, Path(run).glob("*.pid")) if pid is not None}
    parents = {}
    for stat in Path("/proc").glob("[0-9]*/stat"):
        try:
            parents[int(stat.parent.name)] = int(stat.read_text().rsplit(")", 1)[1].split()[1])
        except (OSError, ValueError, IndexError):
            pass
    grown = True
    while grown:
        children = {p for p, parent in parents.items() if parent in pids} - pids
        grown, pids = bool(children), pids | children
    try:
        out = subprocess.run(["ss", "-Htnp"], capture_output=True, text=True, timeout=10).stdout
    except (OSError, subprocess.TimeoutExpired):
        return set()
    return loopback_ports(out, pids, server_port)


def quoted(identifier):
    return '"' + identifier.replace('"', '""') + '"'


def database_checks(url, home, pilot_env, installed, candidate, strict=False, facts=None):
    out = []
    with pgconn.Connection(url, connect_timeout=10) as conn:
        (database, role, oid, started, createdb, owner, tablespace, archive_mode,
         max_wal, wal_keep, size) = conn.query(
            "SELECT current_database(), current_user, d.oid, extract(epoch FROM pg_postmaster_start_time())::text, r.rolcreatedb, "
            "d.datdba = r.oid, t.spcname, current_setting('archive_mode'), "
            "pg_size_bytes(current_setting('max_wal_size')), pg_size_bytes(current_setting('wal_keep_size')), "
            "pg_database_size(d.oid) FROM pg_database d JOIN pg_roles r ON r.rolname = current_user "
            "JOIN pg_tablespace t ON t.oid = d.dattablespace WHERE d.datname = current_database()")[0]
        if facts is not None:
            facts.update(database=database, oid=oid, schema=None)
        applied = {int(v) for (v,) in conn.query("SELECT version_id FROM goose_db_version WHERE is_applied AND version_id > 0")}
        out.append(schema_check(max(applied, default=0), applied, installed, candidate))
        if facts is not None:
            facts["schema"] = max(applied, default=0)
        missing = [what for ok, what in ((createdb == "t", f"ALTER ROLE {quoted(role)} CREATEDB"),
                                         (owner == "t", f"ALTER DATABASE {quoted(database)} OWNER TO {quoted(role)}")) if not ok]
        out.append(check("role", "fail", "the services role lacks rights; as a superuser run: " + "; ".join(missing))
                   if missing else check("role", "ok", f"{role} has CREATEDB and owns {database}"))
        role_settings = [r for (r,) in conn.query(
            "SELECT coalesce(r.rolname, s.setrole::text) FROM pg_db_role_setting s LEFT JOIN pg_roles r ON r.oid = s.setrole "
            "WHERE s.setdatabase = $1::oid AND s.setrole <> 0", (oid,))]
        unsettable = [name for (name,) in conn.query(
            "SELECT split_part(c, '=', 1) FROM pg_db_role_setting s, unnest(s.setconfig) c "
            "LEFT JOIN pg_settings p ON p.name = split_part(c, '=', 1) "
            "WHERE s.setdatabase = $1::oid AND s.setrole = 0 AND p.context IS DISTINCT FROM 'user' "
            "AND p.name IS NOT NULL", (oid,))]
        out.append(properties_check(role_settings, unsettable, tablespace))
        prev_left = [n for (n,) in conn.query("SELECT datname FROM pg_database WHERE starts_with(datname, $1) "
                                              "ORDER BY 1", (f"{database}__prev_",))]
        out.append(names_check(database, prev_left))
        try:
            with pgconn.Connection(url, dbname="postgres", connect_timeout=10) as service:
                same = service.query("SELECT oid::text, extract(epoch FROM pg_postmaster_start_time())::text "
                                     "FROM pg_database WHERE datname = $1",
                                     (database,))
            out.append(check("service_db", "ok", "the postgres database of the same cluster is reachable")
                       if same == [(oid, started)] else
                       check("service_db", "fail", "the postgres database answers from another cluster"))
        except pgconn.Refused as e:
            out.append(check("service_db", "fail", f"the services role cannot connect to the postgres database ({e}); "
                                                   "allow it in pg_hba.conf (plan 4.5)"))
        slots = [n for (n,) in conn.query("SELECT slot_name FROM pg_replication_slots WHERE NOT active")]
        rebuilds = sorted({n for v, e in candidate["metadata"].items() if v > max(applied, default=0) for n in e["rebuilds"]})
        r = sum(int(s or 0) for (s,) in conn.query(
            "SELECT pg_total_relation_size(to_regclass('public.' || quote_ident(n))) FROM unnest($1::text[]) n",
            ("{" + ",".join(rebuilds) + "}",))) if rebuilds else 0
        foreign = conn.query(
            "SELECT pid, usename, coalesce(host(client_addr), 'local'), coalesce(client_port, -1), application_name "
            "FROM pg_stat_activity WHERE datname = current_database() AND backend_type = 'client backend' "
            "AND pid <> pg_backend_pid() ORDER BY pid")
        server_port = conn.query("SELECT inet_server_port()")[0][0]   # none on a unix socket
    if archive_mode != "off" or slots:
        out.append(check("wal", "fail", "WAL would not be released: " + "; ".join(
            ([f"archive_mode = {archive_mode}"] if archive_mode != "off" else []) +
            ([f"inactive replication slots {', '.join(slots)}"] if slots else []))))
    else:
        out.append(check("wal", "ok", "no WAL archiving, no inactive replication slot"))
    paths = {"T": pilot_env.get("UPGRADE_PG_DATA_FS", ""), "W": pilot_env.get("UPGRADE_PG_WAL_FS", ""),
             "K": str(home / "backups")}
    unset = [k for k, role in (("UPGRADE_PG_DATA_FS", "T"), ("UPGRADE_PG_WAL_FS", "W")) if not paths[role]]
    if unset:
        out.append(check("space", "fail", f"set {' and '.join(unset)} in pilot.env to a path on the PostgreSQL data / "
                                          "WAL file system (the services role cannot read data_directory)"))
    else:
        volumes, unreadable = {}, []
        for role, path in paths.items():
            try:
                st, dev = os.statvfs(path), os.stat(path).st_dev
                volumes[role] = (dev, st.f_bavail * st.f_frsize, st.f_blocks * st.f_frsize)
            except OSError as e:
                unreadable.append(f"{path}: {e.strerror}")
        if unreadable:
            out.append(check("space", "fail", "the free space cannot be read: " + "; ".join(unreadable)))
        else:
            dump = home / "backups/latest.dump"
            d = dump.stat().st_size if dump.exists() else int(int(size) * DUMP_RATIO)
            out.append(space_check(int(size), r, int(max_wal) + int(wal_keep), d, volumes))
    ports = own_backend_ports(home / "run", server_port) if server_port else set()
    others = [f"pid {pid} {user}@{addr}:{port} {app or '-'}" for pid, user, addr, port, app in foreign
              if not (addr in ("127.0.0.1", "::1") and int(port) in ports)]
    if others:
        out.append(check("sessions", "fail" if strict else "warn",
                         ("foreign sessions; stop them first: " if strict else
                          "foreign sessions now (the upgrade refuses while any remains): ") + "; ".join(others)))
    else:
        out.append(check("sessions", "ok", "no foreign session"))
    return out


def run_check(home, candidate, strict=False, facts=None):
    installed = manifest(home / "bundle")
    cand = manifest(candidate)
    out = [marker_check(operation_states(home)), installed_check(home, candidate), identity_check(installed, cand)]
    readers = home / "upgrade.readers"
    out.append(readers_check(readers.read_text() if readers.exists() else None, cand["version"]))
    env = read_env_file(home / "services.env")
    url = env.get("DATABASE_URL", "")
    try:
        out.append(url_check(pgconn.fields(url)))
    except pgconn.Refused as e:
        out.append(check("connection", "fail", f"DATABASE_URL: {e}"))
    if out[-1]["status"] == "ok":
        try:
            out += database_checks(url, home, read_pilot_env(home), installed, cand, strict, facts)
        except (pgconn.Refused, OSError) as e:
            out.append(check("database", "fail", str(e)))
    else:
        out.append(check("database", "not_run", "the connection check failed"))
    # the URL stays in the environment: pg_tools_match is a shell function, so its argument is no process's argv
    tools = subprocess.run(["bash", "-c", '. "$1"; pg_tools_match "$QASPA_CHECK_URL"', "tools",
                            str(candidate / "services/release-bundle/ops.sh")],
                           capture_output=True, text=True, env={**os.environ, "QASPA_HOME": str(home), "QASPA_CHECK_URL": url})
    out.append(check("pg_tools", "ok", "pg_dump and pg_restore match the server") if tools.returncode == 0 else
               check("pg_tools", "fail", pgconn.redact(tools.stderr.strip() or "pg_tools_match failed", url)))
    out.append(rename_exchange_check(home))
    return [{**c, "message": pgconn.redact(c["message"], url)} for c in out]


# --- S0 with writes: prepare, and recovery of an operation that ended in S0 (plan 4.1, 4.2, 4.9, 4.10, 5, 6) -------

S0_STATES = {"S0", "PREPARED"}   # PREPARED: S0 done, nothing stopped; apply goes on from here
TOOL_FILES = ("upgrade.py", "upgrade_run.py", "upgrade_steps.py", "holder.py", "pgconn.py", "ops.sh")
IDENTITY_KEYS = ("network_name", "history_start_hash", "history_from_genesis", "vspc_last_start_hash")
CHAIN_KEYS = IDENTITY_KEYS[:3]   # fixed for a database; vspc_last_start_hash is the cursor, which moves on
EXIT_REFUSED, EXIT_OPEN = 1, 3   # refused before anything was written; failed with an open operation (run recover)


_command_locks = {}


@contextlib.contextmanager
def command_lock(home):
    """upgrades/.lock: one upgrade command that changes anything (prepare, recover, and the later steps) per
    installation. Taken before the journal is read and held to the end; a killed command frees it. Yields False when
    another process holds it; a command that calls another in the same process holds it already."""
    key = os.path.realpath(home)
    if key in _command_locks:
        yield True
        return
    import fcntl
    (Path(key) / "upgrades").mkdir(exist_ok=True)
    with open(Path(key) / "upgrades/.lock", "a") as f:
        try:
            fcntl.flock(f, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            yield False
            return
        _command_locks[key] = f
        try:
            yield True
        finally:
            del _command_locks[key]


def new_op_id():
    import time
    return time.strftime("%Y%m%dT%H%M%SZ", time.gmtime()) + "-" + os.urandom(4).hex()


def fsync_dir(path):
    fd = os.open(path, os.O_RDONLY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def proc_start(pid):
    """Start time of a process in clock ticks since boot (field 22 of /proc/<pid>/stat), or None if it is gone."""
    try:
        return Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[19]
    except (OSError, IndexError):
        return None


class Journal:
    """upgrades/<op>/state.json, replaced atomically: temporary file, fsync, rename, fsync of the directory (plan 6).
    Every step is written as intent before it runs and done after it."""

    def __init__(self, directory, record):
        self.dir, self.path, self.record = Path(directory), Path(directory) / "state.json", record

    @classmethod
    def load(cls, directory):
        return cls(directory, json.loads((Path(directory) / "state.json").read_text()))

    def write(self):
        temporary = self.path.with_suffix(".tmp")
        with open(temporary, "w") as f:
            json.dump(self.record, f, indent=2)
            f.flush()
            os.fsync(f.fileno())
        os.replace(temporary, self.path)
        fsync_dir(self.dir)

    def mark(self, step, status, **detail):
        import time
        self.record.setdefault("steps", []).append({"step": step, "status": status, "time": time.time(), **detail})
        self.write()
        if os.environ.get("QASPA_UPGRADE_KILL_AT") == f"{step}:{status}":   # fault injection (plan 8.2)
            os.kill(os.getpid(), 9)

    def state(self, state):
        self.record["state"] = state
        self.write()

    def child(self, step, argv, env=None, cwd=None, output=None):
        """A client program in its own process group, recorded before it is waited for (plan 4.12)."""
        log = open(output or os.devnull, "ab")
        try:
            child = subprocess.Popen(argv, env=env, cwd=cwd, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
        finally:
            log.close()
        self.record.setdefault("children", []).append({"step": step, "pid": child.pid, "start": proc_start(child.pid)})
        self.write()
        if child.wait() != 0:
            raise StepFailed(f"{step}: {Path(argv[0]).name} exited {child.returncode}" + (f" (log {output})" if output else ""))


class StepFailed(Exception):
    pass


def sha256_file(path):
    import hashlib
    digest = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def copy_tool(candidate, target):
    """Plan 4.10: the files recovery needs, each checked against the candidate's seal list after an fsync."""
    listed = dict(reversed(line.split("  ", 1)) for line in (candidate / "artifact-inputs.sha256").read_text().splitlines()
                  if "  " in line)
    target.mkdir(mode=0o700)
    for name in TOOL_FILES:
        source = f"services/release-bundle/{name}"
        data = (candidate / source).read_bytes()
        with open(target / name, "wb") as f:
            f.write(data)
            f.flush()
            os.fsync(f.fileno())
        if sha256_file(target / name) != listed.get(source):
            raise StepFailed(f"tool: {name} does not match the candidate's artifact-inputs.sha256")
    fsync_dir(target)


def dump_identity(dump):
    """The identity rows of `vars` in a custom-format dump, as RUNBOOK §6 backup extracts them."""
    out = subprocess.run(["pg_restore", "--data-only", "--table=vars", "--file=-", str(dump)],
                         capture_output=True, text=True, check=True).stdout
    rows, inside = {}, False
    for line in out.splitlines():
        if re.match(r"^COPY \S*vars \(key, value\) FROM stdin;$", line):
            inside = True
        elif inside and line == "\\.":
            inside = False
        elif inside:
            key, _, value = line.partition("\t")
            if key in IDENTITY_KEYS and value != "\\N":
                rows[key] = value
    return rows


def take_dump(journal, home, url, instance, op):
    """Plan 5: a hot pg_dump through libpq's environment (no URL in argv), listed, its identity equal to the live one."""
    path = home / "backups" / f"qaspa-{instance}-pre-upgrade-{op}.dump"
    env = pgconn.child_env(url)
    for name in [k for k, v in env.items() if v == url]:
        del env[name]
    env["PGAPPNAME"] = f"qaspa-upgrade-{op}-dump"
    old = os.umask(0o077)
    try:
        journal.child("dump", ["pg_dump", "--format=custom", f"--file={path}"], env=env,
                      output=journal.dir / "dump.log")
    finally:
        os.umask(old)
    subprocess.run(["pg_restore", "--list", str(path)], capture_output=True, check=True)
    dumped = dump_identity(path)
    # the indexer keeps running in S0: the dump's snapshot cursor is older than any later read of the live one, so only
    # the chain and history identity is compared; the snapshot's cursor is kept in the receipt
    with pgconn.Connection(url) as conn:
        live = {k: v for k, v in conn.query("SELECT key, value FROM vars WHERE key = ANY($1::text[]) AND value IS NOT NULL",
                                            ("{" + ",".join(CHAIN_KEYS) + "}",))}
    if not live or {k: v for k, v in dumped.items() if k in CHAIN_KEYS} != live:
        raise StepFailed("dump: the chain and history identity rows of the dump differ from the live database's")
    return {"path": str(path), "sha256": sha256_file(path), "bytes": path.stat().st_size,
            "cursor": dumped.get("vspc_last_start_hash")}


def prepare(home, candidate):
    facts = {}
    results = run_check(home, candidate, strict=True, facts=facts)
    for r in results:
        print(f"{r['status'].upper():8} {r['check']:16} {r['message']}")
    if any(r["status"] in ("fail", "not_run") for r in results):
        print("UPGRADE_PREPARE=REFUSED: nothing was written")
        return EXIT_REFUSED
    with command_lock(home) as held:
        if not held:
            print("UPGRADE_PREPARE=REFUSED: another upgrade command of this installation is running")
            return EXIT_REFUSED
        return prepare_locked(home, candidate, facts)


def prepare_locked(home, candidate, facts):
    if marker_check(operation_states(home))["status"] != "ok":   # again, under the lock
        print("UPGRADE_PREPARE=REFUSED: an unfinished operation appeared")
        return EXIT_REFUSED
    op = new_op_id()
    installed, cand = manifest(home / "bundle"), manifest(candidate)
    record = home / "bundle.installed"
    recorded = dict(l.split("=", 1) for l in record.read_text().splitlines() if "=" in l) if record.exists() else {
        "seal": os.environ.get("INSTALLED_SEAL", ""), "commit": os.environ.get("INSTALLED_COMMIT", "")}
    directory = home / "upgrades" / op
    directory.mkdir(mode=0o700)
    journal = Journal(directory, {
        "schema": "qaspa.services.upgrade.v1", "op": op, "state": "S0",
        "from": {"seal": recorded.get("seal"), "commit": recorded.get("commit"), "schema": facts["schema"]},
        "to": {"seal": sha256_file(candidate / "artifact-inputs.sha256"), "commit": cand["manifest"]["source"]["commit"],
               "schema": cand["version"]},
        "database": {"name": facts["database"], "oid": facts["oid"]},
        "candidate": str(candidate), "explorer_next": str(home / "explorer.next")})
    journal.write()
    fsync_dir(home / "upgrades")
    env = read_env_file(home / "services.env")
    pilot_env = read_pilot_env(home)
    url = env["DATABASE_URL"]
    try:
        journal.mark("tool", "intent")
        copy_tool(candidate, directory / "tool")
        journal.mark("tool", "done")
        journal.mark("dump", "intent")
        journal.record["dump"] = take_dump(journal, home, url, pilot_env.get("PILOT_INSTANCE", "pilot"), op)
        journal.mark("dump", "done")
        journal.mark("wheels", "intent")   # plan 4.9: every network fetch happens here, before anything stops
        wheels = directory / "wheels"
        journal.child("wheels", [str(home / "venv-indexer/bin/pip"), "download", "--quiet", "--no-cache-dir",
                                 "--dest", str(wheels / "indexer"), "-r", str(candidate / "services/indexer/requirements.txt")],
                      output=directory / "wheels.log")
        journal.child("wheels", [str(home / "venv-socket/bin/pip"), "download", "--quiet", "--no-cache-dir", "--require-hashes",
                                 "--dest", str(wheels / "socket"), "-r", str(candidate / "services/socket/requirements.txt")],
                      output=directory / "wheels.log")
        journal.mark("wheels", "done")
        journal.mark("explorer", "intent")
        explorer = home / "explorer.next"
        if explorer.exists():
            raise StepFailed(f"explorer: {explorer} already exists; remove it first")
        shutil.copytree(candidate / "services/explorer", explorer)
        subprocess.run(["chmod", "-R", "u+w", str(explorer)], check=True)
        journal.child("explorer", ["npm", "ci", "--omit=dev", "--no-audit", "--no-fund"], cwd=explorer,
                      output=directory / "explorer.log")
        (explorer / f".qaspa-upgrade-{op}").write_text(op + "\n")   # upgrade_steps.candidate_mark: which Explorer is new
        journal.mark("explorer", "done")
    except (StepFailed, OSError, subprocess.CalledProcessError, pgconn.Refused) as e:
        journal.record["failure"] = pgconn.redact(str(e), url)
        journal.write()
        tool = directory / "tool/upgrade.py"
        print(f"UPGRADE_PREPARE=FAILED {op}: {journal.record['failure']}; run: python3.11 -I -B "
              f"{tool if tool.exists() else Path(__file__).resolve()} recover --home {home} {op}")
        return EXIT_OPEN
    journal.state("PREPARED")
    print(f"UPGRADE_PREPARE=DONE {op}: dump {journal.record['dump']['path']}; wheels and explorer.next ready. "
          f"Next: python3.11 -I -B {directory}/tool/upgrade.py apply --home {home} {op} (or recover to abandon it)")
    return 0


def kill_children(journal):
    import signal
    for c in journal.record.get("children", []):
        if c.get("start") and proc_start(c["pid"]) == c["start"]:
            try:
                os.killpg(c["pid"], signal.SIGKILL)
            except ProcessLookupError:
                pass


def remove_tree(path):
    if path.exists() or path.is_symlink():
        subprocess.run(["chmod", "-R", "u+w", str(path)], check=False)
        shutil.rmtree(path)


def recover(home, op):
    """Plan 4.2, row S0: services were never stopped. Kill the recorded children, remove bundle.next, explorer.next
    and the wheels; the dump and the journal stay. ABORTED."""
    if not re.fullmatch(r"\d{8}T\d{6}Z-[0-9a-f]{8}", op):
        print(f"upgrade.py: {op!r} is not an operation id", file=sys.stderr)
        return 2
    with command_lock(home) as held:
        if not held:   # before the journal is read: a prepare in flight finishes, or this changes nothing
            print("upgrade.py: another upgrade command of this installation is running; nothing changed",
                  file=sys.stderr)
            return 2
        return recover_locked(home, op)


def recover_locked(home, op):
    directory = home / "upgrades" / op
    try:
        journal = Journal.load(directory)
    except (OSError, ValueError) as e:
        print(f"upgrade.py: cannot read {directory}/state.json: {e}", file=sys.stderr)
        return 2
    state = journal.record.get("state")
    if state in FINAL:
        print(f"UPGRADE_RECOVER={state} {op}: already final; nothing changed")
        return 0
    if state not in S0_STATES:
        import upgrade_run
        return upgrade_run.recover(home, op)
    kill_children(journal)
    # an apply killed after starting its holder but before leaving PREPARED left that holder on pilot.lock
    import upgrade_steps
    for holder in upgrade_steps.find_holders(home, directory / "tool"):
        upgrade_steps.release_holder(holder)
    journal.mark("recover", "intent")
    for path in (home / "bundle.next", home / "explorer.next", directory / "wheels"):
        remove_tree(path)
    fsync_dir(home)
    journal.mark("recover", "done")
    journal.state("ABORTED")
    dump = journal.record.get("dump", {}).get("path")
    print(f"UPGRADE_RECOVER=ABORTED {op}: nothing was stopped; bundle.next and explorer.next removed"
          + (f"; dump {dump} kept" if dump else ""))
    return 0


def main(argv=None):
    parser = argparse.ArgumentParser(prog="upgrade.py")
    sub = parser.add_subparsers(dest="command", required=True)
    c = sub.add_parser("check", help="judge every S0 condition without changing anything")
    c.add_argument("--home", required=True, type=Path)
    c.add_argument("--candidate", required=True, type=Path, help="the candidate's verified extraction")
    c.add_argument("--json", action="store_true")
    p = sub.add_parser("prepare", help="S0: the checks (foreign sessions refuse), then journal, dump, wheels, explorer.next")
    p.add_argument("--home", required=True, type=Path)
    p.add_argument("--candidate", required=True, type=Path, help="$QASPA_HOME/bundle.next, verified")
    a = sub.add_parser("apply", help="S1-S7 of a PREPARED operation; any failure returns to the previous release")
    a.add_argument("--home", required=True, type=Path)
    a.add_argument("op")
    r = sub.add_parser("recover", help="return an unfinished operation to the previous release (S0: ABORTED)")
    r.add_argument("--home", required=True, type=Path)
    r.add_argument("op")
    b = sub.add_parser("rollback", help="return a DONE operation to the previous release inside its window (plan 4.3)")
    b.add_argument("--home", required=True, type=Path)
    b.add_argument("--catchup-seconds", type=int, help="the previous indexer's catch-up limit, when the estimate exceeds it")
    b.add_argument("op")
    k = sub.add_parser("cleanup", help="remove what a finished operation keeps (copies, previous files, wheels, old dump)")
    k.add_argument("--home", required=True, type=Path)
    k.add_argument("--no-rollback", action="store_true", help="after DONE, end the rollback window now")
    k.add_argument("op")
    args = parser.parse_args(argv)
    if os.geteuid() == 0:
        print("upgrade.py: run as the services user, not root", file=sys.stderr)
        return 2
    if args.command == "prepare":
        return prepare(args.home.resolve(), args.candidate.resolve())
    if args.command == "recover":
        return recover(args.home.resolve(), args.op)
    if args.command in ("apply", "rollback", "cleanup"):
        if not re.fullmatch(r"\d{8}T\d{6}Z-[0-9a-f]{8}", args.op):
            print(f"upgrade.py: {args.op!r} is not an operation id", file=sys.stderr)
            return 2
        if not (args.home / "upgrades" / args.op / "state.json").exists():
            print(f"upgrade.py: no operation {args.op} in {args.home}/upgrades", file=sys.stderr)
            return 2
        import upgrade_run
        if args.command == "rollback":
            return upgrade_run.rollback(args.home.resolve(), args.op, args.catchup_seconds)
        if args.command == "cleanup":
            return upgrade_run.cleanup(args.home.resolve(), args.op, args.no_rollback)
        return upgrade_run.apply(args.home.resolve(), args.op)
    results = run_check(args.home.resolve(), args.candidate.resolve())
    failed = [r for r in results if r["status"] == "fail"]
    if args.json:
        print(json.dumps({"result": "fail" if failed else "ok", "checks": results}, indent=2))
    else:
        for r in results:
            print(f"{r['status'].upper():8} {r['check']:16} {r['message']}")
        print(f"UPGRADE_CHECK={'FAIL' if failed else 'OK'}" + (f" ({len(failed)} failed)" if failed else ""))
    return 1 if failed else 0

if __name__ == "__main__":
    sys.exit(main())
