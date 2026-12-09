package app

import (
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

	for _, pqOnly := range []bool{false, true} {
		PQOnly = pqOnly
		for _, a := range valid {
			if got, err := canonicalAddress(strings.ToUpper(a)); err != nil || got != a {
				t.Fatalf("pqOnly=%v %s: %q %v", pqOnly, a, got, err)
			}
		}
		for _, a := range rejects {
			if _, err := canonicalAddress(a); !errors.Is(err, domain.ErrInvalidAddress) {
				t.Fatalf("pqOnly=%v accepted %q: %v", pqOnly, a, err)
			}
		}
		_, err := canonicalAddress(legacy)
		if pqOnly != errors.Is(err, domain.ErrInvalidAddress) {
			t.Fatalf("pqOnly=%v legacy address: %v", pqOnly, err)
		}
		if _, err := canonicalAddress("qs:" + strings.Repeat("q", 60)); !errors.Is(err, domain.ErrStealthAddress) {
			t.Fatalf("stealth: %v", err)
		}
	}
	PQOnly = false
}
