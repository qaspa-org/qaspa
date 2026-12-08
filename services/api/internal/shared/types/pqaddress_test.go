package types

import (
	"encoding/hex"
	"encoding/json"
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
