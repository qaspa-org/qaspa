"""Tests for REST API endpoints."""

# LEGACY: These Python E2E tests should be migrated to Go.
# See: qaspa-rest-api/internal/ for corresponding Go tests.
# Go tests provide better integration with the codebase and faster execution.

import re

import pytest

from helpers.api_client import QaspaAPIClient


@pytest.mark.e2e
async def test_ping(api: QaspaAPIClient):
    """GET /ping returns 'pong'."""
    response = await api.ping()
    assert response == "pong"


@pytest.mark.e2e
async def test_health(api: QaspaAPIClient):
    """GET /health returns healthy status."""
    health = await api.health()
    assert "status" in health
    assert health["status"] == "healthy"


@pytest.mark.e2e
async def test_blockdag_info(api: QaspaAPIClient, wait_for_blocks: int):
    """GET /info/blockdag identifies indexed observations, not virtual state."""
    info = await api.get_blockdag_info()

    ready = (await api.client.get("/ready")).json()
    assert info["networkName"] == ready["coverage"]["network_name"]
    assert info["networkName"]
    assert info["source"] == "index"
    assert info["readinessEndpoint"] == "/ready"
    assert isinstance(info["blockCount"], str)
    assert re.fullmatch(r"0|[1-9][0-9]*", info["blockCount"])
    assert int(info["blockCount"]) > 0
    assert re.fullmatch(r"[0-9a-f]{64}", info["indexedChainBlockHash"])
    assert isinstance(info["indexedChainDaaScore"], str)
    assert re.fullmatch(r"0|[1-9][0-9]*", info["indexedChainDaaScore"])
    for absent in ("headerCount", "virtualDaaScore", "tipHashes", "pastMedianTime"):
        assert absent not in info


@pytest.mark.e2e
async def test_coin_supply(api: QaspaAPIClient):
    """GET /info/coinsupply returns supply info."""
    supply = await api.get_coin_supply()

    assert isinstance(supply["circulatingSompi"], str)
    assert re.fullmatch(r"0|[1-9][0-9]*", supply["circulatingSompi"])
    assert type(supply["circulatingSupply"]) is int
    assert supply["circulatingSupply"] == int(supply["circulatingSompi"]) // 100_000_000
    assert supply["circulatingSupplyRounding"] == "floor-whole-coins"
    assert supply["maxSupplyAvailable"] is False
    assert supply["source"] == "indexed-utxos"
    assert supply["readinessEndpoint"] == "/ready"
    assert "maxSompi" not in supply
    assert "maxSupply" not in supply


@pytest.mark.e2e
async def test_halving(api: QaspaAPIClient):
    """GET /info/halving explicitly withholds an unsupported calendar."""
    halving = await api.get_halving()

    assert halving == {
        "available": False,
        "reason": "selected-network-emission-calendar-unavailable",
    }


@pytest.mark.e2e
async def test_blocks_list(api: QaspaAPIClient, wait_for_blocks: int):
    """GET /blocks returns list of blocks."""
    blocks = await api.get_blocks(limit=10)

    assert isinstance(blocks, list)
    assert len(blocks) > 0
    assert len(blocks) <= 10

    block = blocks[0]
    assert "hash" in block


@pytest.mark.e2e
async def test_blocks_pagination(api: QaspaAPIClient, wait_for_blocks: int):
    """GET /blocks with pagination returns different pages."""
    page1 = await api.get_blocks(limit=5, offset=0)
    page2 = await api.get_blocks(limit=5, offset=5)

    if len(page1) == 5 and len(page2) > 0:
        hashes1 = {b["hash"] for b in page1}
        hashes2 = {b["hash"] for b in page2}
        assert hashes1.isdisjoint(hashes2), "Pagination returns duplicate blocks"


@pytest.mark.e2e
async def test_block_by_hash(api: QaspaAPIClient, sample_block: dict):
    """GET /blocks/{hash} returns block details."""
    block_hash = sample_block["verboseData"]["hash"]
    block = await api.get_block(block_hash)

    assert "header" in block
    assert "verboseData" in block
    assert block["verboseData"]["hash"] == block_hash


@pytest.mark.e2e
async def test_invalid_block_hash_returns_404(api: QaspaAPIClient):
    """GET /blocks/{invalid_hash} returns 404."""
    invalid_hash = "0" * 64

    with pytest.raises(api.NotFoundError):
        await api.get_block(invalid_hash)


@pytest.mark.e2e
async def test_transaction_by_id(
    api: QaspaAPIClient,
    sample_transaction: dict | None,
):
    """GET /transactions/{tx_id} returns transaction details."""
    if sample_transaction is None:
        pytest.skip("No sample transaction available")

    tx_id = sample_transaction["transaction_id"]
    tx = await api.get_transaction(tx_id)

    assert "transaction_id" in tx
    assert tx["transaction_id"] == tx_id


@pytest.mark.e2e
async def test_transaction_search(api: QaspaAPIClient, sample_block: dict):
    """POST /transactions/search returns matching transactions."""
    tx_ids = sample_block.get("verboseData", {}).get("transactionIds", [])
    if not tx_ids:
        pytest.skip("No transactions in sample block")

    result = await api.search_transactions(tx_ids[:3])

    assert isinstance(result, list)
    assert len(result) > 0


@pytest.mark.e2e
async def test_invalid_transaction_returns_404(api: QaspaAPIClient):
    """GET /transactions/{invalid_id} returns 404."""
    invalid_id = "0" * 64

    with pytest.raises(api.NotFoundError):
        await api.get_transaction(invalid_id)
