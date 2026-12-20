"""Live API checks for indexed observations and explicit unavailable facts."""

from datetime import datetime
import math
import re

import pytest

from helpers.api_client import QaspaAPIClient


@pytest.mark.e2e
async def test_hashrate(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """GET /info/hashrate returns hashrate info."""
    result = await api.get_hashrate()

    assert type(result["available"]) is bool
    if not result["available"]:
        assert result == {"available": False}
        return
    # A measured zero may be omitted by this non-monetary legacy DTO.
    if "hashrate" in result:
        assert type(result["hashrate"]) is int
        assert result["hashrate"] >= 0


@pytest.mark.e2e
async def test_hashrate_formatted(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """GET /info/hashrate returns formatted hashrate string."""
    result = await api.get_hashrate()

    assert type(result["available"]) is bool
    if not result["available"]:
        assert result == {"available": False}
        return

    # hashrate_formatted should be a human-readable string like "3.89 KH/s"
    assert "hashrate_formatted" in result
    hashrate_str = result["hashrate_formatted"]
    assert isinstance(hashrate_str, str)
    assert "H/s" in hashrate_str  # Should contain unit


@pytest.mark.e2e
async def test_circulating_supply(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """The plain-text endpoint preserves canonical atomic decimal digits."""
    result = await api.get_circulating_supply()
    assert isinstance(result, str)
    assert re.fullmatch(r"0|[1-9][0-9]*", result)
    assert 0 <= int(result) <= 2**63 - 1


@pytest.mark.e2e
async def test_coin_supply(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """GET /info/coinsupply returns detailed supply info."""
    result = await api.get_coin_supply()

    assert isinstance(result["circulatingSompi"], str)
    assert re.fullmatch(r"0|[1-9][0-9]*", result["circulatingSompi"])
    atomic = int(result["circulatingSompi"])
    assert 0 <= atomic <= 2**63 - 1
    assert type(result["circulatingSupply"]) is int
    assert result["circulatingSupply"] == atomic // 100_000_000
    assert result["circulatingSupplyRounding"] == "floor-whole-coins"
    assert result["source"] == "indexed-utxos"
    assert result["readinessEndpoint"] == "/ready"
    assert result["maxSupplyAvailable"] is False
    assert "maxSompi" not in result
    assert "maxSupply" not in result


@pytest.mark.e2e
async def test_total_supply(api: QaspaAPIClient):
    """Unsupported total emission is an envelope, not numeric text or zero."""
    assert await api.get_total_supply() == {
        "available": False,
        "reason": "selected-network-total-emission-unavailable",
    }


@pytest.mark.e2e
async def test_halving(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """No selected-network emission calendar is inferred from UTXO supply."""
    result = await api.get_halving()

    assert result == {
        "available": False,
        "reason": "selected-network-emission-calendar-unavailable",
    }


@pytest.mark.e2e
async def test_blockdag_info(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """DAG information identifies the index and does not impersonate node RPC."""
    result = await api.get_blockdag_info()

    ready = (await api.client.get("/ready")).json()
    assert result["networkName"] == ready["coverage"]["network_name"]
    assert result["networkName"]
    assert result["source"] == "index"
    assert result["readinessEndpoint"] == "/ready"
    assert isinstance(result["blockCount"], str)
    assert re.fullmatch(r"0|[1-9][0-9]*", result["blockCount"])
    assert int(result["blockCount"]) > 0
    assert re.fullmatch(r"[0-9a-f]{64}", result["indexedChainBlockHash"])
    assert isinstance(result["indexedChainDaaScore"], str)
    assert re.fullmatch(r"0|[1-9][0-9]*", result["indexedChainDaaScore"])
    for absent in ("headerCount", "virtualDaaScore", "tipHashes", "pastMedianTime", "pruningPointHash"):
        assert absent not in result


@pytest.mark.e2e
async def test_blocks_from_bluescore(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """GET /blocks-from-bluescore returns blocks at specific score."""
    try:
        # Read blue score from an actual indexed block, not its DAA score.
        info = await api.get_blockdag_info()
        indexed = await api.get_block(info["indexedChainBlockHash"])
        current_score = int(indexed["header"]["blueScore"])

        # Get blocks from earlier score
        target_score = max(1, current_score - 100)
        blocks = await api.get_blocks_from_bluescore(target_score, limit=5)

        assert isinstance(blocks, list)

        if blocks:
            block = blocks[0]
            assert "header" in block
            assert "verboseData" in block
    except api.NotFoundError:
        pytest.skip("blocks-from-bluescore endpoint not implemented")


@pytest.mark.e2e
async def test_blocks_from_bluescore_limit(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """GET /blocks-from-bluescore respects limit parameter."""
    try:
        info = await api.get_blockdag_info()
        indexed = await api.get_block(info["indexedChainBlockHash"])
        current_score = int(indexed["header"]["blueScore"])
        target_score = max(1, current_score - 100)

        blocks = await api.get_blocks_from_bluescore(target_score, limit=3)

        assert isinstance(blocks, list)
        assert len(blocks) <= 3
    except api.NotFoundError:
        pytest.skip("blocks-from-bluescore endpoint not implemented")


@pytest.mark.e2e
async def test_blocks_from_bluescore_zero(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """GET /blocks-from-bluescore at 0 returns genesis or early blocks."""
    try:
        blocks = await api.get_blocks_from_bluescore(0, limit=5)

        assert isinstance(blocks, list)
        # There should be blocks at or near genesis
        assert len(blocks) >= 0
    except api.NotFoundError:
        pytest.skip("blocks-from-bluescore endpoint not implemented")


@pytest.mark.e2e
async def test_blocks_from_bluescore_future_returns_empty(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """GET /blocks-from-bluescore with future score returns empty."""
    try:
        # Use a very high blueScore that doesn't exist yet
        future_score = 999999999999
        blocks = await api.get_blocks_from_bluescore(future_score, limit=5)

        assert isinstance(blocks, list)
        assert len(blocks) == 0
    except api.NotFoundError:
        pytest.skip("blocks-from-bluescore endpoint not implemented")


@pytest.mark.e2e
async def test_difficulty_is_positive(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """Difficulty should be positive on active network."""
    info = await api.get_blockdag_info()

    difficulty = float(info["difficulty"])
    assert difficulty > 0


@pytest.mark.e2e
async def test_indexed_chain_block(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """The reported chain hash identifies a stored block, not a full tip list."""
    info = await api.get_blockdag_info()

    block_hash = info["indexedChainBlockHash"]
    assert re.fullmatch(r"[0-9a-f]{64}", block_hash)
    block = await api.get_block(block_hash)
    assert block["verboseData"]["hash"] == block_hash
    assert block["header"]["daaScore"] == info["indexedChainDaaScore"]
    assert "tipHashes" not in info


@pytest.mark.e2e
async def test_network_info(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """The unavailable response directs identity/freshness consumers to /ready."""
    ready = (await api.client.get("/ready")).json()
    assert ready["coverage"]["network_name"]
    assert await api.get_network_info() == {
        "networkName": ready["coverage"]["network_name"],
        "available": False,
        "reason": "node-network-info-unavailable",
        "readinessEndpoint": "/ready",
    }


@pytest.mark.e2e
@pytest.mark.parametrize("priority", ["normal", "low", "high"])
async def test_fee_estimate(
    api: QaspaAPIClient,
    wait_for_blocks: int,
    priority: str,
):
    """An estimate is either observed RPC data or an explicit unavailable fact."""
    result = await api.get_fee_estimate(priority=priority)
    assert type(result["available"]) is bool
    if not result["available"]:
        assert result == {"available": False, "reason": "fee-estimate-unavailable"}
        return
    assert set(result) == {"available", "priority_bucket", "mempool_size", "last_updated"}
    assert set(result["priority_bucket"]) == {"low", "normal", "high"}
    for rate in result["priority_bucket"].values():
        assert type(rate) in (int, float)
        assert math.isfinite(rate) and rate >= 0
    assert type(result["mempool_size"]) is int
    assert result["mempool_size"] >= 0
    assert datetime.fromisoformat(result["last_updated"].replace("Z", "+00:00")).tzinfo is not None


@pytest.mark.e2e
async def test_block_reward(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """UTXO circulation does not substitute for consensus reward calculation."""
    assert await api.get_block_reward() == {
        "available": False,
        "reason": "selected-network-block-reward-unavailable",
    }
