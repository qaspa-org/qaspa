package kaspad

import (
	"testing"

	"github.com/qaspa-org/qaspa/services/api/internal/platform/kaspad/protowire"
)

func TestVerifiedNodeDAA(t *testing.T) {
	const network = "kaspa-testnet-3"
	const genesis = "af0a478802aa948613d3037749d34f143d0304bd5143fac4be950469de1007c5"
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
		{"Genesis reported in another case", func(_ *dag, s *srv) {
			s.GenesisHash = str("AF0A478802AA948613D3037749D34F143D0304BD5143FAC4BE950469DE1007C5")
		}, true},
		{"different network at the same score", func(i *dag, _ *srv) { i.NetworkName = "other" }, false},
		{"different genesis", func(_ *dag, s *srv) { s.GenesisHash = str("bb22") }, false},
		{"the old empty-payload contract", func(_ *dag, s *srv) { s.PqPaymentVersion = ver(1) }, false},
		{"a newer contract", func(_ *dag, s *srv) { s.PqPaymentVersion = ver(4) }, false},
		{"pilot admission", func(_ *dag, s *srv) { s.PqPaymentVersion = ver(2) }, false},
		{"wrong chain id", func(_ *dag, s *srv) {
			s.PqChainId = str("3962d65b2902aa871b0bafee60a579b2e9bc1b2c1736d93ecb46fd72cf494f9d")
		}, false},
		{"wrong server network", func(_ *dag, s *srv) { s.NetworkId = "devnet" }, false},
		{"missing genesis", func(_ *dag, s *srv) { s.GenesisHash = nil }, false},
		{"missing admission", func(_ *dag, s *srv) { s.PqPaymentVersion = nil }, false},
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
			server := &srv{NetworkId: "testnet-3", PqChainId: str("cd2d91a713fa299331623da3b2c29eacc9437796339e91306ea30b189d2bebce"), GenesisHash: str(genesis), PqPaymentVersion: ver(3)}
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
