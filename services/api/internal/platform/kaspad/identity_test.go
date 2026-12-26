package kaspad

import (
	"net"
	"testing"
	"time"

	"go.uber.org/zap"
	"google.golang.org/grpc"

	"github.com/qaspa-org/qaspa/services/api/internal/platform/kaspad/protowire"
)

// prunedNode is a non-archival node past its pruning depth (#131): getBlock for Genesis fails with missing data, while
// getServerInfo still reports the configured PQ identity.
type prunedNode struct {
	protowire.UnimplementedRPCServer
	genesis string
}

func (n *prunedNode) MessageStream(stream grpc.BidiStreamingServer[protowire.KaspadMessage, protowire.KaspadMessage]) error {
	chain, version := "3962d65b2902aa871b0bafee60a579b2e9bc1b2c1736d93ecb46fd72cf494f9d", uint32(2)
	for {
		req, err := stream.Recv()
		if err != nil {
			return err
		}
		var resp protowire.KaspadMessage
		switch req.Payload.(type) {
		case *protowire.KaspadMessage_GetServerInfoRequest:
			resp.Payload = &protowire.KaspadMessage_GetServerInfoResponse{GetServerInfoResponse: &protowire.GetServerInfoResponseMessage{
				NetworkId: "devnet", PqChainId: &chain, GenesisHash: &n.genesis, PqPaymentVersion: &version,
			}}
		case *protowire.KaspadMessage_GetBlockDagInfoRequest:
			resp.Payload = &protowire.KaspadMessage_GetBlockDagInfoResponse{
				GetBlockDagInfoResponse: &protowire.GetBlockDagInfoResponseMessage{NetworkName: "kaspa-devnet", VirtualDaaScore: 1_550_000},
			}
		case *protowire.KaspadMessage_GetBlockRequest:
			resp.Payload = &protowire.KaspadMessage_GetBlockResponse{GetBlockResponse: &protowire.GetBlockResponseMessage{
				Error: &protowire.RPCError{Message: "some data is missing for block"},
			}}
		case *protowire.KaspadMessage_EstimateNetworkHashesPerSecondRequest:
			resp.Payload = &protowire.KaspadMessage_EstimateNetworkHashesPerSecondResponse{
				EstimateNetworkHashesPerSecondResponse: &protowire.EstimateNetworkHashesPerSecondResponseMessage{NetworkHashesPerSecond: 7},
			}
		default:
			resp.Payload = &protowire.KaspadMessage_GetBlockResponse{GetBlockResponse: &protowire.GetBlockResponseMessage{
				Error: &protowire.RPCError{Message: "unexpected request"},
			}}
		}
		if err := stream.Send(&resp); err != nil {
			return err
		}
	}
}

// Over the wire: a node whose Genesis block is pruned is still verified by its reported identity, for readiness and
// for the hash-rate sample; a node configured for another Genesis is refused on both paths.
func TestVerifiedCallsSurviveAPrunedGenesis(t *testing.T) {
	const genesis = "1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8"
	for _, tc := range []struct {
		name, nodeGenesis string
		ok                bool
	}{{"same chain, Genesis pruned", genesis, true}, {"another chain", "ab" + genesis[2:], false}} {
		t.Run(tc.name, func(t *testing.T) {
			lis, err := net.Listen("tcp", "127.0.0.1:0")
			if err != nil {
				t.Fatal(err)
			}
			s := grpc.NewServer()
			protowire.RegisterRPCServer(s, &prunedNode{genesis: tc.nodeGenesis})
			go func() { _ = s.Serve(lis) }()
			defer s.Stop()
			c, err := NewClient(lis.Addr().String(), zap.NewNop())
			if err != nil {
				t.Fatal(err)
			}
			defer c.Close()
			waitFor(t, "connection", 5*time.Second, func() bool { return c.ConnectionEpoch() > 0 })

			daa, err := c.GetVerifiedVirtualDAAScore(t.Context(), "kaspa-devnet", genesis, c.ConnectionEpoch())
			if tc.ok && (err != nil || daa != 1_550_000) {
				t.Fatalf("readiness: %d %v", daa, err)
			}
			if !tc.ok && err == nil {
				t.Fatal("readiness accepted another chain")
			}
			rate, err := c.GetVerifiedNetworkHashRate(t.Context(), "kaspa-devnet", genesis, 10)
			if tc.ok && (err != nil || rate != 7) {
				t.Fatalf("hash rate: %d %v", rate, err)
			}
			if !tc.ok && err == nil {
				t.Fatal("hash rate accepted another chain")
			}
		})
	}
}
