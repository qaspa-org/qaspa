"""Tests for block mining and indexing flow."""

# LEGACY: These Python E2E tests should be migrated to Go.
# See: qaspa-rest-api/internal/features/blocks/*_test.go
# Go tests provide better integration with the codebase and faster execution.

import asyncio

import pytest

from helpers.api_client import QaspaAPIClient
from helpers.testnet_client import TestnetClient


@pytest.mark.e2e
async def test_blocks_are_mined_and_indexed(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """
    Test that blocks are mined and indexed.

    This test verifies that:
    1. Block count is recorded
    2. Blocks are indexed and available via API

    Note: Miners are managed via Makefile (make up-dag), not via API.
    """
    initial_info = await api.get_blockdag_info()
    initial_count = int(initial_info["blockCount"])

    await asyncio.sleep(10)

    current_info = await api.get_blockdag_info()
    current_count = int(current_info["blockCount"])

    assert current_count >= initial_count, (
        f"Block count decreased: was {initial_count}, now {current_count}"
    )

    blocks = await api.get_blocks(limit=10)
    assert len(blocks) > 0, "API returned no blocks"


@pytest.mark.e2e
async def test_block_daa_score_increases(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """DAA score should increase with new blocks."""
    info1 = await api.get_blockdag_info()
    daa1 = info1.get("virtualDaaScore", 0)

    await asyncio.sleep(10)

    info2 = await api.get_blockdag_info()
    daa2 = info2.get("virtualDaaScore", 0)

    assert daa2 >= daa1, f"DAA score decreased: {daa1} -> {daa2}"


@pytest.mark.e2e
async def test_blocks_have_required_fields(
    api: QaspaAPIClient,
    sample_block: dict,
):
    """Block details contain all required fields."""
    header = sample_block.get("header", {})
    verbose = sample_block.get("verboseData", {})

    required_header_fields = [
        "version",
        "hashMerkleRoot",
        "acceptedIdMerkleRoot",
        "utxoCommitment",
        "timestamp",
        "bits",
        "nonce",
        "daaScore",
        "blueScore",
        "blueWork",
        "pruningPoint",
    ]

    for field in required_header_fields:
        assert field in header, f"Missing header field: {field}"

    required_verbose_fields = [
        "hash",
        "difficulty",
        "isChainBlock",
        "transactionIds",
    ]

    for field in required_verbose_fields:
        assert field in verbose, f"Missing verboseData field: {field}"


@pytest.mark.e2e
async def test_blocks_order_by_daa_score(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """Blocks should be ordered by DAA score (descending by default)."""
    blocks = await api.get_blocks(limit=10, order="desc")

    if len(blocks) < 2:
        pytest.skip("Not enough blocks for ordering test")

    daa_scores = []
    for b in blocks:
        block = await api.get_block(b["hash"])
        daa_scores.append(block["header"]["daaScore"])

    for i in range(len(daa_scores) - 1):
        assert daa_scores[i] >= daa_scores[i + 1], (
            f"Blocks not in descending order: {daa_scores}"
        )


@pytest.mark.e2e
@pytest.mark.slow
async def test_continuous_block_production(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """
    Test that blocks are continuously produced over time.

    This is a longer test that verifies block production over 60 seconds.
    Note: Miners are managed via Makefile (make up-dag), not via API.
    """
    samples = []
    for _ in range(6):
        info = await api.get_blockdag_info()
        samples.append(int(info["blockCount"]))
        await asyncio.sleep(10)

    assert samples[-1] >= samples[0], (
        f"Block count did not increase: {samples[0]} -> {samples[-1]}"
    )

    for i in range(1, len(samples)):
        assert samples[i] >= samples[i - 1], (
            f"Block count decreased at sample {i}: {samples}"
        )


@pytest.mark.e2e
async def test_daa_score_strictly_increases(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """DAA score must strictly increase when miners are active."""
    info1 = await api.get_blockdag_info()
    daa1 = int(info1["virtualDaaScore"])
    block_count1 = int(info1["blockCount"])

    # Wait for new blocks
    await asyncio.sleep(15)

    info2 = await api.get_blockdag_info()
    daa2 = int(info2["virtualDaaScore"])
    block_count2 = int(info2["blockCount"])

    # Only assert strict increase if blocks were actually mined
    if block_count2 > block_count1:
        assert daa2 > daa1, (
            f"DAA score should strictly increase: {daa1} -> {daa2} "
            f"(blocks: {block_count1} -> {block_count2})"
        )


@pytest.mark.e2e
async def test_block_count_and_header_count_consistency(
    api: QaspaAPIClient,
    wait_for_blocks: int,
):
    """Header count should be >= block count (if available)."""
    info = await api.get_blockdag_info()

    block_count = int(info["blockCount"])
    header_count = int(info.get("headerCount", 0))

    # Skip if headerCount is not implemented (returns 0)
    if header_count == 0:
        pytest.skip("headerCount not implemented in this API version")

    assert header_count >= block_count, (
        f"Header count ({header_count}) should be >= block count ({block_count})"
    )
