"""Client for testnet controller API."""

from typing import Any

import httpx


class TestnetClient:
    """Async HTTP client for testnet controller."""

    def __init__(self, base_url: str, timeout: float = 30.0):
        self.base_url = base_url.rstrip("/")
        self.timeout = timeout
        self._client: httpx.AsyncClient | None = None

    async def __aenter__(self) -> "TestnetClient":
        self._client = httpx.AsyncClient(
            base_url=self.base_url,
            timeout=self.timeout,
        )
        return self

    async def __aexit__(self, *args: Any) -> None:
        if self._client:
            await self._client.aclose()
            self._client = None

    @property
    def client(self) -> httpx.AsyncClient:
        if self._client is None:
            raise RuntimeError("Client not initialized. Use 'async with' context.")
        return self._client

    async def get_miners(self) -> list[dict[str, Any]]:
        """GET /api/v1/miners - list all miners."""
        response = await self.client.get("/api/v1/miners")
        response.raise_for_status()
        return response.json()

    async def add_miner(
        self,
        threads: int = 1,
        node: str = "seed",
    ) -> dict[str, Any]:
        """POST /api/v1/miners - add a new miner."""
        response = await self.client.post(
            "/api/v1/miners",
            json={"threads": threads, "node": node},
        )
        response.raise_for_status()
        return response.json()

    async def delete_miner(self, miner_id: str) -> None:
        """DELETE /api/v1/miners/{id} - remove a miner."""
        response = await self.client.delete(f"/api/v1/miners/{miner_id}")
        response.raise_for_status()

    async def get_nodes(self) -> list[dict[str, Any]]:
        """GET /api/v1/nodes - list all kaspad nodes."""
        response = await self.client.get("/api/v1/nodes")
        response.raise_for_status()
        return response.json()

    async def get_node_info(self, node_id: str) -> dict[str, Any]:
        """GET /api/v1/nodes/{id} - get node info."""
        response = await self.client.get(f"/api/v1/nodes/{node_id}")
        response.raise_for_status()
        return response.json()

    async def get_block(self, block_hash: str, node: str = "seed") -> dict[str, Any]:
        """Get block from kaspad node via controller."""
        response = await self.client.get(
            f"/api/v1/nodes/{node}/blocks/{block_hash}",
        )
        response.raise_for_status()
        return response.json()

    async def health(self) -> dict[str, Any]:
        """GET /api/v1/health - controller health check."""
        response = await self.client.get("/api/v1/health")
        response.raise_for_status()
        return response.json()
