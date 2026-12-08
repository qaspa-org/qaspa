"""
Unit tests for stealth_enricher module.
"""
import pytest
from stealth_enricher import (
    StealthEnricher,
    is_stealth_output,
    get_script_type,
    SCRIPT_VERSION_STEALTH,
    COINBASE_SUBNETWORK,
)


class TestStealthScriptParsing:
    """Tests for stealth script parsing logic."""

    def test_script_version_constant(self):
        """Verify stealth script version is 16."""
        assert SCRIPT_VERSION_STEALTH == 16

    def test_coinbase_subnetwork_constant(self):
        """Verify coinbase subnetwork ID."""
        assert COINBASE_SUBNETWORK == "0000000000000000000000000000000000000001"

    def test_parse_valid_stealth_script(self):
        """Test parsing a valid 66-byte stealth script."""
        # Create a mock client (not used for parsing)
        class MockClient:
            pass

        enricher = StealthEnricher(MockClient())

        # 66-byte stealth script format:
        # - ephemeral_pubkey: 33 bytes (66 hex chars)
        # - view_tag: 1 byte (2 hex chars)
        # - destination_pubkey: 32 bytes (64 hex chars)
        ephemeral = "02" + "a" * 64  # 33 bytes compressed pubkey
        view_tag = "ff"  # 255
        destination = "b" * 64  # 32 bytes x-only pubkey

        script_hex = ephemeral + view_tag + destination

        result = enricher._parse_stealth_script(script_hex)

        assert result is not None
        assert result["ephemeral_pubkey"] == ephemeral
        assert result["view_tag"] == 255
        assert result["destination_pubkey"] == destination
        assert result["anchor_hint"] is None

    def test_parse_stealth_script_with_anchor_hint(self):
        """Test parsing stealth script with anchor hint."""
        class MockClient:
            pass

        enricher = StealthEnricher(MockClient())

        ephemeral = "03" + "c" * 64
        view_tag = "42"  # 66
        destination = "d" * 64
        anchor_hint = "e" * 64  # 32 bytes

        script_hex = ephemeral + view_tag + destination + anchor_hint

        result = enricher._parse_stealth_script(script_hex)

        assert result is not None
        assert result["view_tag"] == 66
        assert result["anchor_hint"] == anchor_hint

    def test_parse_short_script_returns_none(self):
        """Test that short scripts return None."""
        class MockClient:
            pass

        enricher = StealthEnricher(MockClient())

        # Too short (less than 66 bytes = 132 hex chars)
        result = enricher._parse_stealth_script("aabbccdd")
        assert result is None

    def test_parse_empty_script_returns_none(self):
        """Test that empty scripts return None."""
        class MockClient:
            pass

        enricher = StealthEnricher(MockClient())
        result = enricher._parse_stealth_script("")
        assert result is None


class TestIsStealthOutput:
    """Tests for is_stealth_output function."""

    def test_stealth_output_detected(self):
        """Test that stealth outputs are correctly detected."""
        output = {
            "scriptPublicKey": {
                "version": 16,
                "scriptPublicKey": "aabbcc"
            }
        }
        assert is_stealth_output(output) is True

    def test_regular_output_not_stealth(self):
        """Test that regular outputs are not marked as stealth."""
        output = {
            "scriptPublicKey": {
                "version": 0,
                "scriptPublicKey": "aabbcc"
            }
        }
        assert is_stealth_output(output) is False

    def test_missing_version_defaults_to_zero(self):
        """Test that missing version defaults to 0 (not stealth)."""
        output = {
            "scriptPublicKey": {
                "scriptPublicKey": "aabbcc"
            }
        }
        assert is_stealth_output(output) is False


class TestGetScriptType:
    """Tests for get_script_type function."""

    def test_stealth_type(self):
        """Test stealth script type detection."""
        output = {
            "scriptPublicKey": {"version": 16, "scriptPublicKey": ""},
            "verboseData": {"scriptPublicKeyType": "pubkey"}
        }
        assert get_script_type(output) == "stealth"

    def test_pubkey_type(self):
        """Test pubkey script type detection."""
        output = {
            "scriptPublicKey": {"version": 0, "scriptPublicKey": ""},
            "verboseData": {"scriptPublicKeyType": "pubkey"}
        }
        assert get_script_type(output) == "pubkey"

    def test_pubkey_ecdsa_type(self):
        """Test pubkeyecdsa script type detection."""
        output = {
            "scriptPublicKey": {"version": 0, "scriptPublicKey": ""},
            "verboseData": {"scriptPublicKeyType": "pubkeyecdsa"}
        }
        assert get_script_type(output) == "pubkey_ecdsa"

    def test_script_hash_type(self):
        """Test scripthash script type detection."""
        output = {
            "scriptPublicKey": {"version": 0, "scriptPublicKey": ""},
            "verboseData": {"scriptPublicKeyType": "scripthash"}
        }
        assert get_script_type(output) == "script_hash"

    def test_unknown_type_returns_non_standard(self):
        """Test unknown script types return non_standard."""
        output = {
            "scriptPublicKey": {"version": 0, "scriptPublicKey": ""},
            "verboseData": {"scriptPublicKeyType": "unknowntype"}
        }
        assert get_script_type(output) == "non_standard"


class TestViewTagRange:
    """Tests for view_tag value range."""

    def test_view_tag_values(self):
        """Test view_tag can be 0-255."""
        class MockClient:
            pass

        enricher = StealthEnricher(MockClient())

        for view_tag_value in [0, 1, 127, 128, 254, 255]:
            ephemeral = "02" + "a" * 64
            view_tag_hex = format(view_tag_value, '02x')
            destination = "b" * 64
            script_hex = ephemeral + view_tag_hex + destination

            result = enricher._parse_stealth_script(script_hex)
            assert result is not None
            assert result["view_tag"] == view_tag_value


if __name__ == "__main__":
    pytest.main([__file__, "-v"])
