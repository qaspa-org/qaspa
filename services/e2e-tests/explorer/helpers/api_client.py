"""HTTP client for Qaspa REST API."""

from typing import Any

import httpx


class NotFoundError(Exception):
    """Resource not found (404)."""

    pass


class APIError(Exception):
    """Generic API error."""

    def __init__(self, status_code: int, message: str):
        self.status_code = status_code
        self.message = message
        super().__init__(f"API error {status_code}: {message}")


class QaspaAPIClient:
    """Async HTTP client for Qaspa REST API."""

    NotFoundError = NotFoundError
    APIError = APIError

    def __init__(self, base_url: str, timeout: float = 30.0):
        self.base_url = base_url.rstrip("/")
        self.timeout = timeout
        self._client: httpx.AsyncClient | None = None

    async def __aenter__(self) -> "QaspaAPIClient":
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

    async def _request(
        self,
        method: str,
        path: str,
        **kwargs: Any,
    ) -> Any:
        """Make HTTP request and handle errors."""
        response = await self.client.request(method, path, **kwargs)

        if response.status_code == 404:
            raise NotFoundError(f"Not found: {path}")
        if response.status_code >= 400:
            raise APIError(response.status_code, response.text)

        if response.headers.get("content-type", "").startswith("application/json"):
            return response.json()
        return response.text

    async def _get(self, path: str, **kwargs: Any) -> Any:
        return await self._request("GET", path, **kwargs)

    async def _post(self, path: str, **kwargs: Any) -> Any:
        return await self._request("POST", path, **kwargs)

    # Health endpoints
    async def ping(self) -> str:
        """GET /ping"""
        return await self._get("/ping")

    async def health(self) -> dict[str, Any]:
        """GET /health"""
        return await self._get("/health")

    # Info endpoints
    async def get_blockdag_info(self) -> dict[str, Any]:
        """GET /info/blockdag"""
        return await self._get("/info/blockdag")

    async def get_coin_supply(self) -> dict[str, Any]:
        """GET /info/coinsupply"""
        return await self._get("/info/coinsupply")

    async def get_halving(self) -> dict[str, Any]:
        """GET /info/halving"""
        return await self._get("/info/halving")

    async def get_hashrate(self, stringOnly: bool = False) -> dict[str, Any]:
        """GET /info/hashrate"""
        params = {"stringOnly": str(stringOnly).lower()}
        return await self._get("/info/hashrate", params=params)

    async def get_circulating_supply(self) -> str:
        """GET /info/coinsupply/circulating (exact atomic decimal text)."""
        return await self._get("/info/coinsupply/circulating")

    async def get_total_supply(self) -> dict[str, Any]:
        """GET /info/coinsupply/total"""
        return await self._get("/info/coinsupply/total")

    # Blocks endpoints
    async def get_blocks(
        self,
        limit: int = 20,
        offset: int = 0,
        order: str = "desc",
    ) -> list[dict[str, Any]]:
        """GET /blocks"""
        params = {"limit": limit, "offset": offset, "order": order}
        return await self._get("/blocks", params=params)

    async def get_block(self, hash_or_id: str) -> dict[str, Any]:
        """GET /blocks/{hash}"""
        return await self._get(f"/blocks/{hash_or_id}")

    async def get_blocks_from_bluescore(
        self,
        blueScore: int,
        limit: int = 20,
    ) -> list[dict[str, Any]]:
        """GET /blocks-from-bluescore"""
        params = {"blueScore": blueScore, "limit": limit}
        return await self._get("/blocks-from-bluescore", params=params)

    # Transactions endpoints
    async def get_transactions(
        self,
        limit: int = 50,
        offset: int = 0,
    ) -> list[dict[str, Any]]:
        """GET /transactions"""
        params = {"limit": limit, "offset": offset}
        return await self._get("/transactions", params=params)

    async def get_transaction(self, tx_id: str) -> dict[str, Any]:
        """GET /transactions/{tx_id}"""
        return await self._get(f"/transactions/{tx_id}")

    async def search_transactions(
        self,
        transaction_ids: list[str],
    ) -> list[dict[str, Any]]:
        """POST /transactions/search"""
        return await self._post(
            "/transactions/search",
            json={"transactionIds": transaction_ids},
        )

    # Addresses endpoints
    async def get_address_balance(self, address: str) -> dict[str, Any]:
        """GET /addresses/{address}/balance"""
        return await self._get(f"/addresses/{address}/balance")

    async def get_address_utxos(self, address: str) -> list[dict[str, Any]]:
        """GET /addresses/{address}/utxos"""
        return await self._get(f"/addresses/{address}/utxos")

    async def get_address_transactions(
        self,
        address: str,
        limit: int = 50,
        offset: int = 0,
    ) -> dict[str, Any]:
        """GET /addresses/{address}/full-transactions"""
        params = {"limit": limit, "offset": offset}
        return await self._get(f"/addresses/{address}/full-transactions", params=params)

    async def get_address_tx_count(self, address: str) -> dict[str, Any]:
        """GET /addresses/{address}/transactions-count"""
        return await self._get(f"/addresses/{address}/transactions-count")

    # Balances bulk lookup
    async def get_balances(self, addresses: list[str]) -> list[dict[str, Any]]:
        """POST /addresses/balances"""
        return await self._post("/addresses/balances", json={"addresses": addresses})

    # Search endpoint
    async def search(self, query: str) -> dict[str, Any]:
        """GET /search?q={query}"""
        return await self._get("/search", params={"q": query})

    # Stats endpoints
    async def get_network_stats(
        self,
        from_date: str | None = None,
        to_date: str | None = None,
        period: str | None = None,
    ) -> dict[str, Any]:
        """GET /stats/network"""
        params = {}
        if period:
            params["period"] = period
        else:
            if from_date:
                params["from"] = from_date
            if to_date:
                params["to"] = to_date
        return await self._get("/stats/network", params=params)

    async def get_stats_history(
        self,
        metric: str,
        from_date: str | None = None,
        to_date: str | None = None,
        period: str | None = None,
    ) -> dict[str, Any]:
        """GET /stats/history"""
        params = {"metric": metric}
        if period:
            params["period"] = period
        else:
            if from_date:
                params["from"] = from_date
            if to_date:
                params["to"] = to_date
        return await self._get("/stats/history", params=params)

    # Mempool endpoints
    async def get_mempool_transactions(
        self,
        limit: int = 50,
        offset: int = 0,
    ) -> list[dict[str, Any]]:
        """GET /mempool/transactions"""
        params = {"limit": limit, "offset": offset}
        return await self._get("/mempool/transactions", params=params)

    async def get_mempool_size(self) -> dict[str, Any]:
        """GET /mempool/size"""
        return await self._get("/mempool/size")

    # Info endpoints (additional)
    async def get_network_info(self) -> dict[str, Any]:
        """GET /info/network"""
        return await self._get("/info/network")

    async def get_fee_estimate(self, priority: str = "normal") -> dict[str, Any]:
        """GET /info/fee-estimate"""
        return await self._get("/info/fee-estimate", params={"priority": priority})

    async def get_block_reward(self) -> dict[str, Any]:
        """GET /info/blockreward"""
        return await self._get("/info/blockreward")

    # Transactions count endpoints
    async def get_transactions_count(self) -> dict[str, Any]:
        """GET /transactions/count"""
        return await self._get("/transactions/count")

    async def get_transactions_count_by_date(self, date: str) -> dict[str, Any]:
        """GET /transactions/count/{date}"""
        return await self._get(f"/transactions/count/{date}")

    # Addresses analytics endpoints
    async def get_top_addresses(
        self,
        limit: int = 50,
        offset: int = 0,
    ) -> list[dict[str, Any]]:
        """GET /addresses/top"""
        params = {"limit": limit, "offset": offset}
        return await self._get("/addresses/top", params=params)

    async def get_address_distribution(self) -> dict[str, Any]:
        """GET /addresses/distribution"""
        return await self._get("/addresses/distribution")

    async def get_address_names(self) -> dict[str, Any]:
        """GET /addresses/names"""
        return await self._get("/addresses/names")

    # Stealth endpoints
    async def get_block_view_tags(self, block_hash: str) -> dict[str, Any]:
        """GET /blocks/{hash}/view-tags"""
        return await self._get(f"/blocks/{block_hash}/view-tags")

    async def get_stealth_outputs(
        self,
        limit: int = 50,
        offset: int = 0,
    ) -> dict[str, Any]:
        """GET /stealth/outputs"""
        params = {"limit": limit, "offset": offset}
        return await self._get("/stealth/outputs", params=params)

    async def scan_stealth_outputs(
        self,
        view_tag: int,
        from_daa: int | None = None,
        limit: int | None = None,
    ) -> dict[str, Any]:
        """GET /stealth/scan

        Args:
            view_tag: View tag to scan for (0-255)
            from_daa: Starting DAA score to scan from
            limit: Maximum number of outputs to return
        """
        params = {"view_tag": view_tag}
        if from_daa is not None:
            params["from_daa"] = from_daa
        if limit is not None:
            params["limit"] = limit
        return await self._get("/stealth/scan", params=params)

    async def get_stealth_stats(self) -> dict[str, Any]:
        """GET /stealth/stats"""
        return await self._get("/stealth/stats")
