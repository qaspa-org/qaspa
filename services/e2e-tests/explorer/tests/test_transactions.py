"""Tests for transaction indexing and retrieval."""

# LEGACY: These Python E2E tests should be migrated to Go.
# See: qaspa-rest-api/internal/features/transactions/*_test.go
# Go tests provide better integration with the codebase and faster execution.

import pytest

from helpers.api_client import QaspaAPIClient


@pytest.mark.e2e
async def test_coinbase_transactions_indexed(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """
    Coinbase transactions are correctly indexed.

    Coinbase transactions should:
    - Have no inputs (or empty inputs array)
    - Have outputs with miner reward
    """
    blocks = await api.get_blocks(limit=10)

    for block_summary in blocks:
        block = await api.get_block(block_summary["hash"])
        tx_ids = block.get("verboseData", {}).get("transactionIds", [])

        if not tx_ids:
            continue

        tx = await api.get_transaction(tx_ids[0])

        inputs = tx.get("inputs") or []
        outputs = tx.get("outputs") or []

        assert len(inputs) == 0, (
            f"Coinbase should have no inputs, got {len(inputs)}"
        )
        assert len(outputs) > 0, "Coinbase should have outputs"

        return

    pytest.skip("No blocks with transactions found")


@pytest.mark.e2e
async def test_transaction_has_required_fields(
    api: QaspaAPIClient,
    sample_transaction: dict | None,
):
    """Transaction contains all required fields."""
    if sample_transaction is None:
        pytest.skip("No sample transaction available")

    required_fields = [
        "transaction_id",
        "block_hash",
        "block_time",
        "is_accepted",
    ]

    for field in required_fields:
        assert field in sample_transaction, f"Missing field: {field}"


@pytest.mark.e2e
async def test_transaction_outputs_have_amounts(
    api: QaspaAPIClient,
    sample_transaction: dict | None,
):
    """Transaction outputs have valid amounts."""
    if sample_transaction is None:
        pytest.skip("No sample transaction available")

    outputs = sample_transaction.get("outputs") or []

    for i, output in enumerate(outputs):
        assert "amount" in output, f"Output {i} missing amount"
        assert output["amount"] >= 0, f"Output {i} has negative amount"


@pytest.mark.e2e
async def test_transaction_search_returns_matching(
    api: QaspaAPIClient,
    sample_block: dict,
):
    """POST /transactions/search returns all requested transactions."""
    tx_ids = sample_block.get("verboseData", {}).get("transactionIds", [])

    if len(tx_ids) < 2:
        pytest.skip("Not enough transactions for search test")

    search_ids = tx_ids[:3]
    result = await api.search_transactions(search_ids)

    assert len(result) == len(search_ids), (
        f"Expected {len(search_ids)} transactions, got {len(result)}"
    )

    result_ids = {tx["transaction_id"] for tx in result}
    for tx_id in search_ids:
        assert tx_id in result_ids, f"Transaction {tx_id} not in search results"


@pytest.mark.e2e
async def test_transaction_block_reference(
    api: QaspaAPIClient,
    sample_transaction: dict | None,
):
    """Transaction references valid block."""
    if sample_transaction is None:
        pytest.skip("No sample transaction available")

    block_hash = sample_transaction.get("block_hash")
    if not block_hash:
        pytest.skip("Transaction has no block_hash")

    if isinstance(block_hash, list):
        block_hash = block_hash[0]

    block = await api.get_block(block_hash)
    assert block is not None, f"Referenced block {block_hash} not found"


@pytest.mark.e2e
async def test_multiple_transactions_from_block(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """All transactions from a block are accessible via API."""
    blocks = await api.get_blocks(limit=20)

    for block_summary in blocks:
        block = await api.get_block(block_summary["hash"])
        tx_ids = block.get("verboseData", {}).get("transactionIds", [])

        if len(tx_ids) >= 2:
            for tx_id in tx_ids[:5]:
                tx = await api.get_transaction(tx_id)
                assert tx["transaction_id"] == tx_id
            return

    pytest.skip("No blocks with multiple transactions found")


@pytest.mark.e2e
async def test_transactions_count(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """GET /transactions/count returns total transaction count."""
    try:
        result = await api.get_transactions_count()

        assert isinstance(result, dict)

        # Should have count field
        possible_fields = ["count", "total", "totalCount"]
        has_field = any(f in result for f in possible_fields)
        assert has_field, f"Expected count field, got {list(result.keys())}"

        # Count should be >= 0
        count = result.get("count") or result.get("total") or result.get("totalCount", 0)
        assert int(count) >= 0
    except api.NotFoundError:
        pytest.skip("Transactions count endpoint not implemented")


@pytest.mark.e2e
async def test_transactions_count_by_date(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """GET /transactions/count/{date} returns count for specific date."""
    from datetime import datetime

    try:
        today = datetime.now().strftime("%Y-%m-%d")
        result = await api.get_transactions_count_by_date(today)

        assert isinstance(result, dict)

        # Count should be >= 0
        count = result.get("count") or result.get("total") or result.get("totalCount", 0)
        assert int(count) >= 0
    except api.NotFoundError:
        pytest.skip("Transactions count by date endpoint not implemented")


@pytest.mark.e2e
async def test_transactions_count_invalid_date_returns_400(
    api: QaspaAPIClient,
):
    """GET /transactions/count/{invalid_date} returns 400."""
    try:
        with pytest.raises(api.APIError) as exc_info:
            await api.get_transactions_count_by_date("not-a-date")
        assert exc_info.value.status_code == 400
    except api.NotFoundError:
        pytest.skip("Transactions count by date endpoint not implemented")


@pytest.mark.e2e
async def test_transactions_count_consistency(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """Total count should be >= count of returned transactions."""
    try:
        count_result = await api.get_transactions_count()
        txs = await api.get_transactions(limit=100)

        total = count_result.get("count") or count_result.get("total") or count_result.get("totalCount", 0)

        # Total should be >= number of returned transactions
        assert int(total) >= len(txs)
    except api.NotFoundError:
        pytest.skip("Transactions count endpoint not implemented")
