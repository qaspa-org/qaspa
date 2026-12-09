"""Tests for data consistency between API and database."""

# LEGACY: These Python E2E tests should be migrated to Go.
# See: qaspa-rest-api/internal/ for corresponding Go tests.
# Go tests provide better integration with the codebase and faster execution.

import pytest
import asyncpg

from helpers.api_client import QaspaAPIClient


@pytest.mark.e2e
async def test_block_count_matches_db(
    api: QaspaAPIClient,
    db: asyncpg.Pool,
    wait_for_blocks: int,
):
    """Block count in API matches database."""
    info = await api.get_blockdag_info()
    api_count = int(info["blockCount"])

    db_count = await db.fetchval("SELECT COUNT(*) FROM blocks")

    assert abs(api_count - db_count) < 10, (
        f"Block count mismatch: API={api_count}, DB={db_count}"
    )


@pytest.mark.e2e
async def test_transactions_linked_to_blocks(db: asyncpg.Pool):
    """Accepted transactions are linked to blocks."""
    # Only check accepted transactions - pending transactions may not have blocks yet
    orphans = await db.fetch("""
        SELECT t.transaction_id
        FROM transactions t
        LEFT JOIN transaction_blocks tb ON t.transaction_id = tb.transaction_id
        WHERE tb.transaction_id IS NULL AND t.is_accepted = TRUE
        LIMIT 10
    """)

    assert len(orphans) == 0, (
        f"Found orphan accepted transactions without blocks: {[r['transaction_id'] for r in orphans]}"
    )


@pytest.mark.e2e
async def test_accepted_transactions_have_accepting_block(db: asyncpg.Pool):
    """Accepted transactions have accepting_block_hash."""
    invalid = await db.fetch("""
        SELECT transaction_id
        FROM transactions
        WHERE is_accepted = TRUE AND accepting_block_hash IS NULL
        LIMIT 10
    """)

    assert len(invalid) == 0, (
        f"Accepted transactions without accepting_block: {[r['transaction_id'] for r in invalid]}"
    )


@pytest.mark.e2e
async def test_block_data_matches_api(
    api: QaspaAPIClient,
    db: asyncpg.Pool,
    sample_block: dict,
):
    """Block data in API matches database."""
    block_hash = sample_block["verboseData"]["hash"]

    db_block = await db.fetchrow(
        "SELECT hash, daa_score, blue_score FROM blocks WHERE hash = $1",
        block_hash,
    )

    assert db_block is not None, f"Block {block_hash} not in database"

    api_daa = int(sample_block["header"]["daaScore"])
    api_blue = int(sample_block["header"]["blueScore"])

    assert db_block["daa_score"] == api_daa, (
        f"DAA score mismatch: API={api_daa}, DB={db_block['daa_score']}"
    )
    assert db_block["blue_score"] == api_blue, (
        f"Blue score mismatch: API={api_blue}, DB={db_block['blue_score']}"
    )


@pytest.mark.e2e
async def test_transaction_data_matches_api(
    api: QaspaAPIClient,
    db: asyncpg.Pool,
    sample_transaction: dict | None,
):
    """Transaction data in API matches database."""
    if sample_transaction is None:
        pytest.skip("No sample transaction available")

    tx_id = sample_transaction["transaction_id"]

    db_tx = await db.fetchrow(
        "SELECT transaction_id, is_accepted FROM transactions WHERE transaction_id = $1",
        tx_id,
    )

    assert db_tx is not None, f"Transaction {tx_id} not in database"

    api_accepted = sample_transaction.get("is_accepted", False)
    assert db_tx["is_accepted"] == api_accepted, (
        f"is_accepted mismatch: API={api_accepted}, DB={db_tx['is_accepted']}"
    )


@pytest.mark.e2e
async def test_no_duplicate_blocks(db: asyncpg.Pool):
    """No duplicate block hashes in database."""
    duplicates = await db.fetch("""
        SELECT hash, COUNT(*) as cnt
        FROM blocks
        GROUP BY hash
        HAVING COUNT(*) > 1
        LIMIT 10
    """)

    assert len(duplicates) == 0, (
        f"Found duplicate blocks: {[r['hash'] for r in duplicates]}"
    )


@pytest.mark.e2e
async def test_no_duplicate_transactions(db: asyncpg.Pool):
    """No duplicate transaction IDs in database."""
    duplicates = await db.fetch("""
        SELECT transaction_id, COUNT(*) as cnt
        FROM transactions
        GROUP BY transaction_id
        HAVING COUNT(*) > 1
        LIMIT 10
    """)

    assert len(duplicates) == 0, (
        f"Found duplicate transactions: {[r['transaction_id'] for r in duplicates]}"
    )


@pytest.mark.e2e
async def test_outputs_have_valid_references(db: asyncpg.Pool):
    """Transaction outputs reference valid transactions."""
    invalid = await db.fetch("""
        SELECT o.transaction_id
        FROM tx_outputs o
        LEFT JOIN transactions t ON o.transaction_id = t.transaction_id
        WHERE t.transaction_id IS NULL
        LIMIT 10
    """)

    assert len(invalid) == 0, (
        f"Outputs with invalid transaction references: {[r['transaction_id'] for r in invalid]}"
    )


@pytest.mark.e2e
async def test_inputs_have_valid_references(db: asyncpg.Pool):
    """Transaction inputs reference valid transactions."""
    invalid = await db.fetch("""
        SELECT i.transaction_id
        FROM tx_inputs i
        LEFT JOIN transactions t ON i.transaction_id = t.transaction_id
        WHERE t.transaction_id IS NULL
        LIMIT 10
    """)

    assert len(invalid) == 0, (
        f"Inputs with invalid transaction references: {[r['transaction_id'] for r in invalid]}"
    )
