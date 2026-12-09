"""Pytest fixtures for E2E tests."""

import asyncio
import os

import asyncpg
import pytest

from helpers.api_client import QaspaAPIClient
from helpers.testnet_client import TestnetClient

# Configuration from environment or defaults
API_URL = os.getenv("API_URL", "http://localhost:8080")
TESTNET_API = os.getenv("TESTNET_API", "http://localhost:8081")
DB_URL = os.getenv("DB_URL", "postgresql://qaspa:qaspa_dev@localhost:5434/qaspa_testnet")


@pytest.fixture
def api_url() -> str:
    """Return the API base URL."""
    return API_URL


@pytest.fixture
async def api() -> QaspaAPIClient:
    """REST API client fixture."""
    async with QaspaAPIClient(API_URL) as client:
        yield client


@pytest.fixture
async def testnet() -> TestnetClient:
    """Testnet controller client fixture."""
    async with TestnetClient(TESTNET_API) as client:
        yield client


@pytest.fixture
async def db() -> asyncpg.Pool:
    """PostgreSQL connection pool fixture."""
    pool = await asyncpg.create_pool(DB_URL)
    yield pool
    await pool.close()


@pytest.fixture(autouse=True)
async def wait_for_services(api: QaspaAPIClient):
    """Wait for all services to be ready before running tests."""
    max_retries = 60
    for attempt in range(max_retries):
        try:
            result = await api.ping()
            if result == "pong":
                print(f"\nREST API ready after {attempt + 1} attempts")
                return
        except Exception as e:
            if attempt == max_retries - 1:
                pytest.fail(f"REST API not ready after {max_retries} seconds: {e}")
            await asyncio.sleep(1)


@pytest.fixture
async def wait_for_blocks(api: QaspaAPIClient, wait_for_services: None) -> int:
    """Wait for blocks to be mined and indexed."""
    max_retries = 120
    min_blocks = 10

    for attempt in range(max_retries):
        try:
            info = await api.get_blockdag_info()
            block_count = int(info.get("blockCount", 0))
            if block_count >= min_blocks:
                print(f"\n{block_count} blocks indexed after {attempt + 1} attempts")
                return block_count
        except Exception:
            pass
        await asyncio.sleep(1)

    pytest.fail(f"Not enough blocks indexed after {max_retries} seconds")


@pytest.fixture
async def miner(testnet: TestnetClient):
    """Create a temporary miner and clean it up after test."""
    miner_info = await testnet.add_miner(threads=2)
    miner_id = miner_info.get("id")
    yield miner_info
    if miner_id:
        try:
            await testnet.delete_miner(miner_id)
        except Exception:
            pass


@pytest.fixture
async def sample_block(api: QaspaAPIClient, wait_for_blocks: int) -> dict:
    """Get a sample block for testing."""
    blocks = await api.get_blocks(limit=1)
    if not blocks:
        pytest.fail("No blocks available")
    return await api.get_block(blocks[0]["hash"])


@pytest.fixture
async def sample_transaction(
    api: QaspaAPIClient,
    sample_block: dict,
) -> dict | None:
    """Get a sample transaction for testing."""
    tx_ids = sample_block.get("verboseData", {}).get("transactionIds", [])
    if not tx_ids:
        return None
    return await api.get_transaction(tx_ids[0])


@pytest.fixture
async def sample_address(db: asyncpg.Pool, wait_for_blocks: int) -> str | None:
    """Get a sample address from indexed outputs."""
    row = await db.fetchrow("""
        SELECT DISTINCT script_public_key_address
        FROM tx_outputs
        WHERE script_public_key_address IS NOT NULL
        LIMIT 1
    """)
    if row:
        return row["script_public_key_address"]
    return None
