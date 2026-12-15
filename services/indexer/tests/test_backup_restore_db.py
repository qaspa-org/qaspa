"""
G7.6: back up a disposable indexer database with pg_dump, restore it into a separate database with pg_restore, verify
schema and identity before resuming, resume from the durable cursor and compare with the oracle and a clean replay.

Tools: pg_dump/pg_restore >= the server version on PATH, or a command prefix in INDEXER_TEST_PG_TOOLS (for example
"docker exec -i <postgres container>") with INDEXER_TEST_PG_TOOLS_URL, the same database as seen by those tools.
Commands used (printed with measured durations):
  pg_dump --format=custom --no-owner --dbname=<source url>  > backup
  pg_restore --no-owner --exit-on-error --dbname=<separate restore url>  < backup
"""
import asyncio
from contextlib import contextmanager
import os
import re
import shlex
import shutil
import subprocess
import time
from unittest.mock import MagicMock
from uuid import uuid4

import pytest

from tests.test_recovery_db import (  # also points the engine at INDEXER_TEST_DATABASE_URL, or skips
    CHAIN_PAY, CHAIN_SPEND, GENESIS, Endpoint, PlanNode, accept, capabilities, check, cursor_at, h, ingest,
    mapping_pass, run_indexer, snapshot, via)
from tests.test_accepted_state_db import TEST_URL, reset_schema
import dbsession
from helper import KeyValueStore
from kaspad.KaspadMultiClient import NoAvailableKaspadError
from sqlalchemy import create_engine, text

TOOLS = shlex.split(os.getenv("INDEXER_TEST_PG_TOOLS", ""))
TOOLS_URL = os.getenv("INDEXER_TEST_PG_TOOLS_URL", TEST_URL)
if not TOOLS and not (shutil.which("pg_dump") and shutil.which("pg_restore")):
    pytest.skip("pg_dump/pg_restore not available (set INDEXER_TEST_PG_TOOLS)", allow_module_level=True)

def restore_url(url, name):
    if not re.fullmatch(r"postgres(ql)?://[^/?]+/[A-Za-z0-9_]+_test", url):
        raise RuntimeError("refusing restore: source URL must name a disposable _test database without a query string")
    return url.rsplit("/", 1)[0] + "/" + name


def timed(args, data=None):
    started = time.monotonic()
    out = subprocess.run(TOOLS + args, input=data, capture_output=True, check=True).stdout
    return out, time.monotonic() - started


@contextmanager
def backup_and_restore():
    """Restore into a database owned by this invocation, and remove only that database."""
    name = f"qaspa_restore_{uuid4().hex}_test"
    url = restore_url(TEST_URL, name)
    tools_url = restore_url(TOOLS_URL, name)
    if url == TEST_URL or tools_url == TOOLS_URL or TEST_URL.rsplit("/", 1)[1] != TOOLS_URL.rsplit("/", 1)[1]:
        raise RuntimeError("refusing restore: source and tool database names must match and differ from the restore target")
    dump, dump_s = timed(["pg_dump", "--format=custom", "--no-owner", f"--dbname={TOOLS_URL}"])
    with dbsession.engine.connect().execution_options(isolation_level="AUTOCOMMIT") as c:
        c.execute(text(f"CREATE DATABASE {name}"))
    try:
        _, restore_s = timed(["pg_restore", "--no-owner", "--exit-on-error", f"--dbname={tools_url}"], data=dump)
        print(f"pg_dump {len(dump)} bytes in {dump_s:.2f}s; pg_restore in {restore_s:.2f}s")
        yield url
    finally:
        with dbsession.engine.connect().execution_options(isolation_level="AUTOCOMMIT") as c:
            c.execute(text(f"DROP DATABASE {name}"))

class use_database:
    """Points every indexer session at another database (the restored copy) for the duration of the block."""

    def __init__(self, url):
        self.engine = create_engine(url)

    def __enter__(self):
        self.previous = dbsession.engine
        dbsession.engine = self.engine
        dbsession.session_maker.configure(bind=self.engine)

    def __exit__(self, *exc):
        dbsession.engine = self.previous
        dbsession.session_maker.configure(bind=self.previous)
        self.engine.dispose()


def verify_before_start(expected_identity):
    """What an operator checks before starting the indexer on a restored copy: schema, identity, cursor."""
    assert dbsession.require_schema() >= dbsession.REQUIRED_SCHEMA_VERSION
    network, start, from_genesis = expected_identity
    assert KeyValueStore.chain_identity()[0] == network
    assert (KeyValueStore.get("history_start_hash"), KeyValueStore.get("history_from_genesis")) == \
        (start, "true" if from_genesis else "false")
    assert KeyValueStore.get("expected_genesis_hash") == GENESIS
    KeyValueStore.verify_expected_genesis(GENESIS)


def fresh(target_daa=None):
    """A migrated, bound, empty index (reset_schema applies the migration SQL; record it as `api migrate` would)."""
    reset_schema()
    with dbsession.engine.begin() as c:
        c.execute(text("CREATE TABLE goose_db_version (id serial PRIMARY KEY, version_id bigint NOT NULL, "
                       "is_applied boolean NOT NULL, tstamp timestamp DEFAULT now())"))
        c.execute(text("INSERT INTO goose_db_version (version_id, is_applied) "
                       "SELECT v, true FROM generate_series(0, :n) v"), {"n": dbsession.REQUIRED_SCHEMA_VERSION})
    KeyValueStore.initialize_chain_identity("test", GENESIS, True, target_daa=target_daa)
    return PlanNode()


@pytest.fixture
def node():
    return fresh()


def test_restored_copy_resumes_from_its_cursor_and_matches_a_clean_replay(node):
    ingest(node, "B1", "B2", "B3")
    node.select(CHAIN_PAY)
    accept(node)
    mapping_pass()
    source = snapshot()

    with backup_and_restore() as url, use_database(url):
        verify_before_start(node.identity)
        assert snapshot() == source
        assert KeyValueStore.get("last_id_counter_outputs") == "3"

        # resume: the chain moved on while the service was being restored
        node.observed.append("B4")
        node.select(CHAIN_SPEND)
        run_indexer(node, cursor_at("B4"))
        mapping_pass()
        resumed = check(node)  # oracle and clean replay (the replay runs in the restored copy)
        assert resumed["cursor"] == h("B4")
    assert snapshot() == source  # the source database was never touched


def test_restored_incomplete_history_backup_stays_incomplete(node):
    fresh(target_daa=10)
    ingest(node, "B1", "B2", "B3")
    node.select(CHAIN_PAY)
    accept(node)
    assert KeyValueStore.get(KeyValueStore.INCOMPLETE_KEY) == "backfill_in_progress"

    with backup_and_restore() as url, use_database(url):
        verify_before_start(node.identity)
        assert KeyValueStore.get(KeyValueStore.INCOMPLETE_KEY) == "backfill_in_progress"
        assert capabilities()["accepted_transactions"] == "incomplete"
        node.observed.append("B4")
        node.select(CHAIN_SPEND)
        run_indexer(node, cursor_at("B4"))
        assert KeyValueStore.get(KeyValueStore.INCOMPLETE_KEY) == "backfill_in_progress"  # DAA 4 < target 10
        assert capabilities()["full_history_to_checkpoint"] is False


def test_restored_partial_index_keeps_expected_genesis_and_rejects_reconfiguration(node):
    reset_schema()
    start = h("B2")
    KeyValueStore.initialize_chain_identity("test", start, False, expected_genesis=GENESIS)
    KeyValueStore.set("vspc_last_start_hash", start)
    before = snapshot()
    with backup_and_restore() as url, use_database(url):
        assert KeyValueStore.chain_identity() == ("test", start)
        KeyValueStore.verify_expected_genesis(GENESIS)
        with pytest.raises(RuntimeError, match="expected Genesis"):
            KeyValueStore.verify_expected_genesis("bb" * 32)
        assert snapshot() == before
        assert KeyValueStore.get("expected_genesis_hash") == GENESIS


def test_restored_partial_history_backup_keeps_its_coverage_partial():
    """A backup of an index whose history starts at a pruning point (B2) restores, and resumes, as partial history."""
    reset_schema()
    node = PlanNode(identity=("test", h("B2"), False))
    KeyValueStore.initialize_chain_identity(*node.identity, expected_genesis=GENESIS)
    ingest(node, "B2", "B3", "B4")
    chain = [("B3", ["pay"]), ("B4", ["spend"])]
    node.select(chain)
    accept(node)
    mapping_pass()
    partial = {"history_start_hash": h("B2"), "history_from_genesis": False,
               "accepted_transactions": "complete_in_range", "address_history": "complete_in_range",
               "current_funds": "unavailable", "full_history_to_checkpoint": False}
    assert capabilities() == partial
    source = snapshot()

    with backup_and_restore() as url, use_database(url):
        assert KeyValueStore.chain_identity()[0] == "test"
        KeyValueStore.verify_expected_genesis(GENESIS)
        assert snapshot() == source
        assert capabilities() == partial  # never upgraded to full history or indexed funds by the restore
        ingest(node, "F0")
        node.select(chain + [("F0", [])])
        accept(node)
        mapping_pass()
        assert snapshot()["cursor"] == h("F0")
        assert capabilities() == partial
    assert snapshot() == source


def test_restored_copy_with_a_wrong_chain_endpoint_stays_not_ready_and_intact(node):
    ingest(node, "B1", "B2", "B3")
    node.select(CHAIN_PAY)
    accept(node)

    with backup_and_restore() as url, use_database(url):
        verify_before_start(node.identity)
        restored = snapshot()
        node.observed.append("B4")
        node.select(CHAIN_SPEND)
        with pytest.raises(NoAvailableKaspadError):
            asyncio.run(via([Endpoint(node, "other", network="other")]).yield_to_database())
        assert snapshot() == dict(restored, incomplete="source_wrong_chain")
        assert capabilities()["accepted_transactions"] == "incomplete"


def test_restore_create_failure_never_drops_existing_database(monkeypatch):
    engine = MagicMock()
    connection = engine.connect.return_value.execution_options.return_value.__enter__.return_value
    connection.execute.side_effect = RuntimeError("database already exists")
    monkeypatch.setattr(dbsession, "engine", engine)
    monkeypatch.setitem(globals(), "timed", MagicMock(return_value=(b"dump", 0)))
    with pytest.raises(RuntimeError, match="already exists"):
        with backup_and_restore():
            pytest.fail("restore target was not created")
    statements = [str(call.args[0]) for call in connection.execute.call_args_list]
    assert len(statements) == 1 and statements[0].startswith("CREATE DATABASE ")


def test_restore_failure_cleans_only_created_database(monkeypatch):
    engine = MagicMock()
    connection = engine.connect.return_value.execution_options.return_value.__enter__.return_value
    monkeypatch.setattr(dbsession, "engine", engine)
    monkeypatch.setitem(globals(), "timed", MagicMock(side_effect=[(b"dump", 0), RuntimeError("restore failed")]))
    with pytest.raises(RuntimeError, match="restore failed"):
        with backup_and_restore():
            pytest.fail("restore was not completed")
    statements = [str(call.args[0]) for call in connection.execute.call_args_list]
    assert len(statements) == 2 and statements[0].startswith("CREATE DATABASE qaspa_restore_")
    assert statements[1] == statements[0].replace("CREATE DATABASE", "DROP DATABASE", 1)
