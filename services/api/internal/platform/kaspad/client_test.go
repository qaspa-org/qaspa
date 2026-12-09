package kaspad

import (
	"testing"

	"github.com/qaspa-org/qaspa/services/api/internal/platform/kaspad/protowire"
)

func TestVerifiedNodeDAA(t *testing.T) {
	const network = "test-network"
	const genesis = "test-genesis"
	cases := []struct {
		name   string
		mutate func(*protowire.GetBlockDagInfoResponseMessage, *protowire.GetBlockResponseMessage)
		ok     bool
	}{
		{"matching chain", func(_ *protowire.GetBlockDagInfoResponseMessage, _ *protowire.GetBlockResponseMessage) {}, true},
		{"different network at the same score", func(i *protowire.GetBlockDagInfoResponseMessage, _ *protowire.GetBlockResponseMessage) { i.NetworkName = "other" }, false},
		{"missing genesis", func(_ *protowire.GetBlockDagInfoResponseMessage, b *protowire.GetBlockResponseMessage) { b.Block = nil }, false},
		{"different genesis", func(_ *protowire.GetBlockDagInfoResponseMessage, b *protowire.GetBlockResponseMessage) { b.Block.VerboseData.Hash = "other" }, false},
		{"not genesis", func(_ *protowire.GetBlockDagInfoResponseMessage, b *protowire.GetBlockResponseMessage) {
			b.Block.Header.Parents = []*protowire.RpcBlockLevelParents{{}}
		}, false},
		{"RPC error", func(_ *protowire.GetBlockDagInfoResponseMessage, b *protowire.GetBlockResponseMessage) { b.Error = &protowire.RPCError{} }, false},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			info := &protowire.GetBlockDagInfoResponseMessage{NetworkName: network, VirtualDaaScore: 100}
			block := &protowire.GetBlockResponseMessage{Block: &protowire.RpcBlock{
				Header: &protowire.RpcBlockHeader{}, VerboseData: &protowire.RpcBlockVerboseData{Hash: genesis},
			}}
			tc.mutate(info, block)
			score, err := verifiedNodeDAA(info, block, network, genesis)
			if (err == nil) != tc.ok || (tc.ok && score != 100) {
				t.Fatalf("score=%d err=%v, want verified=%v", score, err, tc.ok)
			}
		})
	}
}
