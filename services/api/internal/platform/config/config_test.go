package config

import (
	"encoding/json"
	"os"
	"strings"
	"testing"
)

func TestValidateAddressProfile(t *testing.T) {
	raw, err := os.ReadFile("../../../../../testing/fixtures/pq_address_profiles_v1.json")
	if err != nil {
		t.Fatal(err)
	}
	var vectors struct {
		Profiles []struct {
			Name        string `json:"profile"`
			GenesisHash string `json:"genesis_hash"`
		} `json:"profiles"`
	}
	if err := json.Unmarshal(raw, &vectors); err != nil || len(vectors.Profiles) != 2 {
		t.Fatalf("profile vectors: %v", err)
	}
	vectors.Profiles = append(vectors.Profiles, struct {
		Name        string `json:"profile"`
		GenesisHash string `json:"genesis_hash"`
	}{"pq-testnet-3", "af0a478802aa948613d3037749d34f143d0304bd5143fac4be950469de1007c5"})
	for _, profile := range vectors.Profiles {
		for _, expected := range vectors.Profiles {
			cfg := ReadinessConfig{AddressProfile: profile.Name, ExpectedGenesisHash: expected.GenesisHash}
			err := cfg.ValidateAddressProfile()
			if (err == nil) != (profile.Name == expected.Name) {
				t.Fatalf("profile=%q genesis=%q: %v", profile.Name, expected.GenesisHash, err)
			}
		}
		for _, genesis := range []string{"", strings.Repeat("0", 64)} {
			if err := (ReadinessConfig{AddressProfile: profile.Name, ExpectedGenesisHash: genesis}).ValidateAddressProfile(); err == nil {
				t.Fatalf("profile=%q accepted absent/unknown genesis %q", profile.Name, genesis)
			}
		}
		// Environment handling has always canonicalized hexadecimal genesis case.
		t.Setenv("ADDRESS_PROFILE", profile.Name)
		t.Setenv("EXPECTED_GENESIS_HASH", strings.ToUpper(profile.GenesisHash))
		if err := Load().Readiness.ValidateAddressProfile(); err != nil {
			t.Fatalf("valid configured tuple rejected: %v", err)
		}
	}
	if err := (ReadinessConfig{AddressProfile: "pq-testnet-4"}).ValidateAddressProfile(); err == nil {
		t.Fatal("unknown profile accepted")
	}
	// Unconfigured generic deployments still use the existing /ready chain checks.
	for _, genesis := range []string{"", strings.Repeat("0", 64)} {
		if err := (ReadinessConfig{ExpectedGenesisHash: genesis}).ValidateAddressProfile(); err != nil {
			t.Fatalf("generic startup behavior changed: %v", err)
		}
	}
}
