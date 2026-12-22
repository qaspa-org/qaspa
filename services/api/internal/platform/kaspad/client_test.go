package kaspad

import (
	"testing"

	"github.com/qaspa-org/qaspa/services/api/internal/platform/kaspad/protowire"
)

func TestVerifiedNodeDAA(t *testing.T) {
	const network = "test-network"
	const genesis = "aa11"
	str := func(v string) *string { return &v }
	ver := func(v uint32) *uint32 { return &v }
	type dag = protowire.GetBlockDagInfoResponseMessage
	type srv = protowire.GetServerInfoResponseMessage
	cases := []struct {
		name   string
		mutate func(*dag, *srv)
		ok     bool
	}{
		{"matching chain", func(*dag, *srv) {}, true},
		{"Genesis reported in another case", func(_ *dag, s *srv) { s.GenesisHash = str("AA11") }, true},
		{"different network at the same score", func(i *dag, _ *srv) { i.NetworkName = "other" }, false},
		{"different genesis", func(_ *dag, s *srv) { s.GenesisHash = str("bb22") }, false},
		{"the old empty-payload contract", func(_ *dag, s *srv) { s.PqPaymentVersion = ver(1) }, false},
		{"a newer contract", func(_ *dag, s *srv) { s.PqPaymentVersion = ver(3) }, false},
		{"no chain id", func(_ *dag, s *srv) { s.PqChainId = nil }, false},
		{"empty chain id", func(_ *dag, s *srv) { s.PqChainId = str("") }, false},
		{"legacy node without PQ identity", func(_ *dag, s *srv) { *s = srv{} }, false},
		{"no server info", nil, false},
		{"server info RPC error", func(_ *dag, s *srv) { s.Error = &protowire.RPCError{} }, false},
		{"DAG info RPC error", func(i *dag, _ *srv) { i.Error = &protowire.RPCError{} }, false},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			info := &dag{NetworkName: network, VirtualDaaScore: 100}
			server := &srv{PqChainId: str("cc33"), GenesisHash: str(genesis), PqPaymentVersion: ver(PqAdmissionContract)}
			if tc.mutate == nil {
				server = nil
			} else {
				tc.mutate(info, server)
			}
			score, err := verifiedNodeDAA(info, server, network, genesis)
			if (err == nil) != tc.ok || (tc.ok && score != 100) {
				t.Fatalf("score=%d err=%v, want verified=%v", score, err, tc.ok)
			}
		})
	}
}
