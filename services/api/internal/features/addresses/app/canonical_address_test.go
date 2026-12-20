package app

import (
	"context"
	"encoding/json"
	"errors"
	"os"
	"strings"
	"testing"

	"github.com/qaspa-org/qaspa/services/api/internal/features/addresses/domain"
)

func corpusAddresses(t *testing.T) (valid []string, rejects []string) {
	t.Helper()
	raw, err := os.ReadFile("../../../../../../testing/fixtures/pq_payment_v1.json")
	if err != nil {
		t.Fatal(err)
	}
	var c struct {
		Keys   []struct{ Address string } `json:"keys"`
		Reject struct {
			Addresses []struct{ Text string } `json:"addresses"`
		} `json:"reject"`
	}
	if err := json.Unmarshal(raw, &c); err != nil {
		t.Fatal(err)
	}
	for _, k := range c.Keys {
		valid = append(valid, k.Address)
	}
	for _, r := range c.Reject.Addresses {
		rejects = append(rejects, r.Text)
	}
	return
}

func TestCanonicalAddress(t *testing.T) {
	valid, rejects := corpusAddresses(t)
	legacy := "kaspa:q" + strings.Repeat("q", 60)

	previous := PQProfile
	t.Cleanup(func() { PQProfile = previous })
	for _, profile := range []string{"", "pq-devnet-1"} {
		PQProfile = profile
		for _, a := range valid {
			if got, err := canonicalAddress(strings.ToUpper(a)); err != nil || got != a {
				t.Fatalf("profile=%q %s: %q %v", profile, a, got, err)
			}
		}
		for _, a := range rejects {
			if _, err := canonicalAddress(a); !errors.Is(err, domain.ErrInvalidAddress) {
				t.Fatalf("profile=%q accepted %q: %v", profile, a, err)
			}
		}
		_, err := canonicalAddress(legacy)
		if (profile != "") != errors.Is(err, domain.ErrInvalidAddress) {
			t.Fatalf("profile=%q legacy address: %v", profile, err)
		}
		if _, err := canonicalAddress("qs:" + strings.Repeat("q", 60)); !errors.Is(err, domain.ErrStealthAddress) {
			t.Fatalf("stealth: %v", err)
		}
	}
}

func TestCanonicalAddress_ConfiguredPQProfile(t *testing.T) {
	previous := PQProfile
	t.Cleanup(func() { PQProfile = previous })
	raw, err := os.ReadFile("../../../../../../testing/fixtures/pq_address_profiles_v1.json")
	if err != nil {
		t.Fatal(err)
	}
	var vectors struct {
		Profiles []struct {
			Name      string `json:"profile"`
			Addresses []struct{ Address string } `json:"addresses"`
		} `json:"profiles"`
	}
	if err := json.Unmarshal(raw, &vectors); err != nil || len(vectors.Profiles) != 2 {
		t.Fatalf("profile vectors: %v", err)
	}
	for _, expected := range vectors.Profiles {
		PQProfile = expected.Name
		for _, sample := range vectors.Profiles {
			if len(sample.Addresses) != 3 {
				t.Fatal("missing profile address vectors")
			}
			for _, address := range sample.Addresses {
				canonical, err := canonicalAddress(strings.ToUpper(address.Address))
				if sample.Name == expected.Name {
					if err != nil || canonical != address.Address {
						t.Fatalf("profile=%q address=%q: %q %v", expected.Name, address.Address, canonical, err)
					}
				} else {
					if !errors.Is(err, domain.ErrInvalidAddress) {
						t.Fatalf("profile=%q accepted foreign %q", expected.Name, address.Address)
					}
					// A nil repository proves rejection precedes any balance query.
					_, err = NewGetBalanceUseCase(nil).Execute(context.Background(), GetBalanceInput{Address: address.Address})
					if !errors.Is(err, domain.ErrInvalidAddress) {
						t.Fatalf("foreign profile reached balance use case: %v", err)
					}
				}
			}
		}
		_, err := NewGetBalanceUseCase(nil).Execute(context.Background(), GetBalanceInput{Address: "kaspa:q" + strings.Repeat("q", 62)})
		if !errors.Is(err, domain.ErrInvalidAddress) {
			t.Fatalf("configured profile accepted legacy address: %v", err)
		}
	}
}
