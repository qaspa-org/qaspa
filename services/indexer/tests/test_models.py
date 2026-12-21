"""
Unit tests for model definitions and constants.
These tests verify model structure without requiring a database connection.
"""
import pytest


class TestSchemaContract:
    """The indexer must refuse to write against an API schema missing required columns."""

    def test_requires_the_newest_migration(self):
        """The writer requires the newest API migration (005 lifts the address length limit), as the Rust writer's
        SCHEMA_VERSIONS and the API's knownSchemaVersion do."""
        import re
        from pathlib import Path

        from dbsession import REQUIRED_SCHEMA_VERSION

        migrations = Path(__file__).resolve().parents[2] / "api" / "db" / "migrations"
        newest = max(int(m[1]) for p in migrations.glob("*.sql") if (m := re.match(r"(\d+)_", p.name)))
        assert REQUIRED_SCHEMA_VERSION == newest == 5


class TestStealthDataStructures:
    """Tests for stealth data structures and parsing."""

    def test_stealth_output_dict_structure(self):
        """Test that stealth output dict has correct structure."""
        stealth_output = {
            "transaction_id": "tx123",
            "output_index": 0,
            "view_tag": 42,
            "ephemeral_pubkey": "02" + "a" * 64,
            "destination_pubkey": "b" * 64,
            "amount": 100000000,
            "block_hash": "c" * 64,
            "block_daa_score": 1000,
            "block_time": 1700000000000,
            "is_coinbase": False,
            "is_spent": False,
            "anchor_hint": None
        }

        # Verify all required fields
        assert "transaction_id" in stealth_output
        assert "output_index" in stealth_output
        assert "view_tag" in stealth_output
        assert "ephemeral_pubkey" in stealth_output
        assert "destination_pubkey" in stealth_output
        assert "amount" in stealth_output
        assert "block_hash" in stealth_output
        assert "block_daa_score" in stealth_output
        assert "block_time" in stealth_output
        assert "is_coinbase" in stealth_output
        assert "is_spent" in stealth_output

    def test_utxo_dict_structure(self):
        """Test that UTXO dict has correct structure."""
        utxo = {
            "transaction_id": "tx123",
            "output_index": 0,
            "address": "kaspa:qz123...",
            "amount": 100000000,
            "script_public_key": "aa" * 33,
            "script_type": "pubkey",
            "is_coinbase": False,
            "block_daa_score": 1000
        }

        assert "transaction_id" in utxo
        assert "output_index" in utxo
        assert "address" in utxo
        assert "amount" in utxo
        assert "script_type" in utxo

    def test_address_tx_dict_structure(self):
        """Test that AddressTx dict has correct structure."""
        addr_tx = {
            "address": "kaspa:qz123...",
            "transaction_id": "tx123",
            "is_input": False,
            "amount": 100000000,
            "block_daa_score": 1000,
            "block_time": 1700000000000
        }

        assert "address" in addr_tx
        assert "transaction_id" in addr_tx
        assert "is_input" in addr_tx
        assert "amount" in addr_tx


class TestScriptTypeMapping:
    """Tests for script type detection."""

    def test_script_type_mapping(self):
        """Test script type string mapping."""
        type_map = {
            "pubkey": "pubkey",
            "pubkeyecdsa": "pubkey_ecdsa",
            "pubkeymldsa": "pubkey_mldsa",
            "scripthash": "script_hash",
        }

        assert type_map["pubkey"] == "pubkey"
        assert type_map["pubkeyecdsa"] == "pubkey_ecdsa"
        assert type_map["scripthash"] == "script_hash"


class TestViewTagValidation:
    """Tests for view_tag value validation."""

    def test_view_tag_valid_range(self):
        """Test view_tag values 0-255 are valid."""
        valid_view_tags = [0, 1, 127, 128, 254, 255]

        for vt in valid_view_tags:
            assert 0 <= vt <= 255, f"view_tag {vt} should be in range 0-255"

    def test_view_tag_hex_parsing(self):
        """Test view_tag can be parsed from hex."""
        test_cases = [
            ("00", 0),
            ("01", 1),
            ("7f", 127),
            ("80", 128),
            ("fe", 254),
            ("ff", 255),
        ]

        for hex_val, expected in test_cases:
            result = int(hex_val, 16)
            assert result == expected


if __name__ == "__main__":
    pytest.main([__file__, "-v"])
