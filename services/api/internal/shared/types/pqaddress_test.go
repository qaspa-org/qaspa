package types

import (
	"encoding/hex"
	"encoding/json"
	"errors"
	"os"
	"strings"
	"testing"
)

// The shared Core corpus, not an S-owned copy.
const corpusPath = "../../../../../testing/fixtures/pq_payment_v1.json"

type corpus struct {
	Revision string `json:"revision"`
	Keys     []struct {
		Address       string `json:"address"`
		CommitmentHex string `json:"commitment_hex"`
	} `json:"keys"`
	Reject struct {
		Addresses []struct {
			Reason string `json:"reason"`
			Text   string `json:"text"`
		} `json:"addresses"`
	} `json:"reject"`
}

func loadCorpus(t *testing.T) corpus {
	t.Helper()
	raw, err := os.ReadFile(corpusPath)
	if err != nil {
		t.Fatalf("read corpus: %v", err)
	}
	var c corpus
	if err := json.Unmarshal(raw, &c); err != nil {
		t.Fatal(err)
	}
	if c.Revision != "pq-payment-v1-r1" || len(c.Keys) == 0 || len(c.Reject.Addresses) == 0 {
		t.Fatalf("unexpected corpus %q with %d keys, %d rejects", c.Revision, len(c.Keys), len(c.Reject.Addresses))
	}
	return c
}

func TestParsePQAddress_CorpusValid(t *testing.T) {
	for _, k := range loadCorpus(t).Keys {
		canonical, commitment, err := ParsePQAddress(k.Address)
		if err != nil || canonical != k.Address || hex.EncodeToString(commitment[:]) != k.CommitmentHex {
			t.Fatalf("%s: %v %s %x", k.Address, err, canonical, commitment)
		}
		// uniform uppercase normalizes
		if c, _, err := ParsePQAddress(strings.ToUpper(k.Address)); err != nil || c != k.Address {
			t.Fatalf("uppercase %s: %v", k.Address, err)
		}
	}
}

func TestParsePQAddress_CorpusRejects(t *testing.T) {
	for _, r := range loadCorpus(t).Reject.Addresses {
		if _, _, err := ParsePQAddress(r.Text); err == nil {
			t.Errorf("accepted %q (%s)", r.Text, r.Reason)
		}
	}
	for _, bad := range []string{"", "qaspa-dev1", "kaspa:qqqq", "qaspa:" + strings.Repeat("q", 61),
		strings.Repeat("q", 91)} {
		if _, _, err := ParsePQAddress(bad); err == nil {
			t.Errorf("accepted %q", bad)
		}
	}
}

func TestParsePQAddress_KnownProfileVectors(t *testing.T) {
	raw, err := os.ReadFile("../../../../../testing/fixtures/pq_address_profiles_v1.json")
	if err != nil {
		t.Fatal(err)
	}
	var vectors struct {
		Revision string `json:"revision"`
		Profiles []struct {
			Name        string `json:"profile"`
			GenesisHash string `json:"genesis_hash"`
			HRP         string `json:"hrp"`
			Addresses   []struct {
				Address       string `json:"address"`
				CommitmentHex string `json:"commitment_hex"`
			} `json:"addresses"`
		} `json:"profiles"`
		Reject []struct {
			Reason string `json:"reason"`
			Text   string `json:"text"`
		} `json:"reject"`
	}
	if err := json.Unmarshal(raw, &vectors); err != nil {
		t.Fatal(err)
	}
	if vectors.Revision != "pq-address-profiles-v1-r1" || len(vectors.Profiles) != 2 || len(vectors.Reject) != 9 {
		t.Fatal("unexpected known-profile vectors")
	}
	for _, profile := range vectors.Profiles {
		hrp, genesis, known := KnownPQProfile(profile.Name)
		if !known || hrp != profile.HRP || genesis != profile.GenesisHash {
			t.Fatalf("profile binding disagrees with Core vectors: %q", profile.Name)
		}
		if len(profile.Addresses) != 3 {
			t.Fatal("missing address vectors")
		}
		for _, sample := range profile.Addresses {
			if !IsPQAddressCandidate(sample.Address) || len(sample.Address) != len(profile.HRP)+60 {
				t.Fatalf("incorrect profile dispatch for %q", sample.Address)
			}
			canonical, commitment, err := ParsePQAddress(sample.Address)
			if err != nil || canonical != sample.Address || hex.EncodeToString(commitment[:]) != sample.CommitmentHex {
				t.Fatalf("%s: %v %s %x", sample.Address, err, canonical, commitment)
			}
			if canonical, _, err := ParsePQAddress(strings.ToUpper(sample.Address)); err != nil || canonical != sample.Address {
				t.Fatalf("uppercase %s: %v", sample.Address, err)
			}
			for _, expected := range vectors.Profiles {
				canonical, _, err := ParsePQAddressForProfile(strings.ToUpper(sample.Address), expected.Name)
				if expected.Name == profile.Name {
					if err != nil || canonical != sample.Address {
						t.Fatalf("matching profile %q rejected %s: %v", expected.Name, sample.Address, err)
					}
				} else if !errors.Is(err, ErrInvalidPQAddress) {
					t.Fatalf("profile %q accepted foreign %s", expected.Name, sample.Address)
				}
			}
			if canonical, _, err := ParsePQAddressForProfile(sample.Address, ""); err != nil || canonical != sample.Address {
				t.Fatalf("generic codec changed for %s: %v", sample.Address, err)
			}
			if _, _, err := ParsePQAddressForProfile(sample.Address, "pq-testnet-4"); !errors.Is(err, ErrInvalidPQAddress) {
				t.Fatalf("unsupported future profile accepted %s", sample.Address)
			}
		}
	}
	for _, sample := range vectors.Reject {
		if _, _, err := ParsePQAddress(sample.Text); err == nil {
			t.Errorf("accepted %q (%s)", sample.Text, sample.Reason)
		}
	}
}

func TestKnownPQProfile_RejectsUnknownNames(t *testing.T) {
	for _, name := range []string{"", "pq-testnet-4", "pq-devnet-2", "PQ-DEVNET-1"} {
		if _, _, known := KnownPQProfile(name); known {
			t.Fatalf("unexpected known profile %q", name)
		}
	}
}

func TestQualificationProfileAgainstIndependentVector(t *testing.T) {
	raw, err := os.ReadFile("../../../../../testing/fixtures/pq_testnet3.json")
	if err != nil {
		t.Fatal(err)
	}
	var v struct {
		Name      string `json:"profile"`
		Genesis   string `json:"genesis_hash"`
		Chain     string `json:"chain_id"`
		NetworkID string `json:"network_id"`
		Admission uint32 `json:"admission_version"`
		HRP       string `json:"hrp"`
		Addresses []struct {
			Address    string `json:"address"`
			Commitment string `json:"commitment_hex"`
		} `json:"addresses"`
		Reject []string `json:"reject"`
	}
	if err := json.Unmarshal(raw, &v); err != nil {
		t.Fatal(err)
	}
	identity, ok := PQProfileForGenesis(v.Genesis)
	if !ok || identity != (PQIdentity{v.Name, v.HRP, v.NetworkID, v.Chain, v.Genesis, v.Admission}) || len(v.Addresses) != 3 || len(v.Reject) == 0 {
		t.Fatal("qualification profile disagrees with Core")
	}
	for _, sample := range v.Addresses {
		got, commitment, err := ParsePQAddressForProfile(strings.ToUpper(sample.Address), v.Name)
		if err != nil || got != sample.Address || !IsPQAddressCandidate(got) || hex.EncodeToString(commitment[:]) != sample.Commitment {
			t.Fatalf("%q: %v", sample.Address, err)
		}
		for _, foreign := range []string{"pq-devnet-1", "pq-testnet-2"} {
			if _, _, err := ParsePQAddressForProfile(got, foreign); err == nil {
				t.Fatalf("foreign profile %q accepted %s", foreign, got)
			}
		}
	}
	for _, bad := range v.Reject {
		if _, _, err := ParsePQAddress(bad); err == nil {
			t.Fatalf("accepted invalid %q", bad)
		}
	}
}
