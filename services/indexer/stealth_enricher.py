"""
Stealth Enricher - fetches stealth output data from qaspad via RPC.
"""
import logging
from typing import Optional

_logger = logging.getLogger(__name__)

# Script version for stealth outputs
SCRIPT_VERSION_STEALTH = 16

# Coinbase subnetwork ID
COINBASE_SUBNETWORK = "0100000000000000000000000000000000000000"


class StealthEnricher:
    """
    Enriches block data with stealth output information.
    Calls RPC get_block_view_tags to get ephemeral pubkeys, destination pubkeys, etc.
    """

    def __init__(self, client):
        """
        Args:
            client: Kaspad RPC client instance
        """
        self.client = client

    async def get_block_view_tags(self, block_hash: str) -> dict:
        """
        Get stealth outputs (view tags) from a specific block.

        Args:
            block_hash: The block hash to query

        Returns:
            Dict with stealth_outputs list containing:
                - transaction_id
                - output_index
                - view_tag (0-255)
                - ephemeral_pubkey (33 bytes hex)
                - destination_pubkey (33 bytes hex)
                - amount
                - is_coinbase
                - anchor_hint (optional)
        """
        try:
            resp = await self.client.request(
                "getBlockViewTagsRequest",
                params={"hash": block_hash},
                timeout=30
            )

            response_data = resp.get("getBlockViewTagsResponse", {})

            if response_data.get("error"):
                _logger.warning(f"Error getting view tags for block {block_hash}: {response_data['error']}")
                return {"stealth_outputs": []}

            # GetBlockViewTagsResponseMessage / RpcStealthOutputInfo in rpc/grpc/core/proto/rpc.proto (uint64 fields
            # arrive as JSON strings). Pass through the node's header DAA score (fixed in #85).
            return {
                "block_hash": response_data.get("blockHash") or block_hash,
                "daa_score": int(response_data.get("daaScore") or 0),
                "stealth_outputs": [
                    {
                        "transaction_id": o.get("transactionId"),
                        "output_index": int(o.get("outputIndex") or 0),
                        "view_tag": int(o.get("viewTag") or 0),
                        "ephemeral_pubkey": o.get("ephemeralPubkey"),
                        "destination_pubkey": o.get("destinationPubkey"),
                        "amount": int(o.get("amount") or 0),
                        "is_coinbase": bool(o.get("isCoinbase")),
                        "anchor_hint": o.get("anchorHint") or None,
                    }
                    for o in response_data.get("stealthOutputs", [])
                ],
            }

        except Exception as e:
            _logger.error(f"Failed to get view tags for block {block_hash}: {e}")
            return {"stealth_outputs": []}

    def extract_stealth_from_transaction(self, transaction: dict, block_hash: str,
                                         block_daa_score: int, block_time: int) -> list:
        """
        Extract stealth outputs from a transaction by checking script version.

        Args:
            transaction: Transaction data from RPC
            block_hash: Hash of the containing block
            block_daa_score: DAA score of the block
            block_time: Timestamp of the block

        Returns:
            List of stealth output dicts ready for database insertion
        """
        stealth_outputs = []
        tx_id = transaction["verboseData"]["transactionId"]
        is_coinbase = transaction.get("subnetworkId") == COINBASE_SUBNETWORK

        for index, output in enumerate(transaction.get("outputs", [])):
            script_public_key = output.get("scriptPublicKey", {})
            version = script_public_key.get("version", 0)

            if version == SCRIPT_VERSION_STEALTH:
                # This is a stealth output
                stealth_data = self._parse_stealth_script(
                    script_public_key.get("scriptPublicKey", "")
                )

                if stealth_data:
                    stealth_outputs.append({
                        "transaction_id": tx_id,
                        "output_index": index,
                        "view_tag": stealth_data["view_tag"],
                        "ephemeral_pubkey": stealth_data["ephemeral_pubkey"],
                        "destination_pubkey": stealth_data["destination_pubkey"],
                        "amount": int(output.get("amount", 0)),
                        "block_hash": block_hash,
                        "block_daa_score": block_daa_score,
                        "block_time": block_time,
                        "is_coinbase": is_coinbase,
                        "anchor_hint": stealth_data.get("anchor_hint"),
                        "is_spent": False
                    })

        return stealth_outputs

    def _parse_stealth_script(self, script_hex: str) -> Optional[dict]:
        """
        Parse stealth script public key to extract components.

        Stealth script format (66 bytes):
        - ephemeral_pubkey: 33 bytes (compressed secp256k1)
        - view_tag: 1 byte
        - destination_pubkey: 32 bytes (x-only)

        Args:
            script_hex: Hex-encoded script public key

        Returns:
            Dict with parsed stealth components or None if invalid
        """
        try:
            if len(script_hex) < 132:  # 66 bytes * 2 hex chars
                _logger.debug(f"Stealth script too short: {len(script_hex)}")
                return None

            # Parse components
            ephemeral_pubkey = script_hex[:66]  # 33 bytes
            view_tag = int(script_hex[66:68], 16)  # 1 byte
            destination_pubkey = script_hex[68:132]  # 32 bytes

            # Check for anchor hint (if script is longer)
            anchor_hint = None
            if len(script_hex) > 132:
                anchor_hint = script_hex[132:196] if len(script_hex) >= 196 else None

            return {
                "ephemeral_pubkey": ephemeral_pubkey,
                "view_tag": view_tag,
                "destination_pubkey": destination_pubkey,
                "anchor_hint": anchor_hint
            }

        except Exception as e:
            _logger.debug(f"Failed to parse stealth script: {e}")
            return None


def is_stealth_output(output: dict) -> bool:
    """
    Check if an output is a stealth output based on script version.

    Args:
        output: Transaction output from RPC

    Returns:
        True if this is a stealth output
    """
    script_public_key = output.get("scriptPublicKey", {})
    version = script_public_key.get("version", 0)
    return version == SCRIPT_VERSION_STEALTH


def build_stealth_lookup(stealth_outputs: list) -> dict:
    """
    Build a lookup dict: (tx_id, output_index) -> stealth_info.

    Args:
        stealth_outputs: List of stealth output dicts

    Returns:
        Dict mapping (transaction_id, output_index) to stealth info
    """
    lookup = {}
    for output in stealth_outputs:
        key = (output.get('transaction_id'), output.get('output_index'))
        lookup[key] = output
    return lookup


def get_script_type(output: dict) -> str:
    """
    Determine the script type for an output.

    Args:
        output: Transaction output from RPC

    Returns:
        Script type string (pubkey, pubkey_ecdsa, pubkey_mldsa, script_hash, stealth, non_standard)
    """
    verbose_data = output.get("verboseData", {})
    script_public_key = output.get("scriptPublicKey", {})
    return normalize_script_type(verbose_data.get("scriptPublicKeyType", "non_standard"),
                                 script_public_key.get("version", 0))


def normalize_script_type(script_type, version) -> str:
    """Map a node script class label and script version to the stored script_type enum."""
    if version == SCRIPT_VERSION_STEALTH:
        return "stealth"

    # Map kaspad types to our enum
    type_map = {
        "pubkey": "pubkey",
        "pubkeyecdsa": "pubkey_ecdsa",
        "pubkeymldsa": "pubkey_mldsa",
        "pubkeymldsahash": "pubkey_mldsa_hash",
        "scripthash": "script_hash",
    }

    return type_map.get((script_type or "").lower(), "non_standard")
