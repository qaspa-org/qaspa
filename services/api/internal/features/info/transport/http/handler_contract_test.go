package http_test

import (
	"context"
	"encoding/json"
	"math"
	"net/http"
	"net/http/httptest"
	"strconv"
	"testing"

	"github.com/go-chi/chi/v5"
	"github.com/stretchr/testify/require"
	"go.uber.org/zap"

	"github.com/qaspa-org/qaspa/services/api/internal/features/info/app"
	"github.com/qaspa-org/qaspa/services/api/internal/features/info/domain"
	infoHTTP "github.com/qaspa-org/qaspa/services/api/internal/features/info/transport/http"
)

type contractRepository struct {
	app.InfoRepository
	supply domain.CoinSupply
	block  domain.BlockDAGInfo
}

func (r *contractRepository) GetCoinSupply(context.Context) (*domain.CoinSupply, error) {
	return &r.supply, nil
}

func (r *contractRepository) GetBlockDAGInfo(context.Context) (*domain.BlockDAGInfo, error) {
	return &r.block, nil
}

func (r *contractRepository) GetNetworkInfo(context.Context) (*domain.NetworkInfo, error) {
	return &domain.NetworkInfo{NetworkName: r.block.NetworkName}, nil
}

func TestInfoPreservesBoundNetworkWithoutInventingLiveFacts(t *testing.T) {
	for _, network := range []string{"", "kaspa-devnet", "kaspa-testnet-2"} {
		repo := &contractRepository{block: domain.BlockDAGInfo{NetworkName: network}}
		handler := infoHTTP.NewHandler(app.NewGetBlockDAGUseCase(repo), nil, app.NewGetNetworkUseCase(repo), nil, nil, zap.NewNop())
		router := chi.NewRouter()
		handler.RegisterRoutes(router)
		for _, path := range []string{"/info/blockdag", "/info/network"} {
			rec := httptest.NewRecorder()
			router.ServeHTTP(rec, httptest.NewRequest(http.MethodGet, path, nil))
			require.Equal(t, http.StatusOK, rec.Code)
			var body map[string]json.RawMessage
			require.NoError(t, json.Unmarshal(rec.Body.Bytes(), &body))
			if network == "" {
				require.NotContains(t, body, "networkName")
			} else {
				require.JSONEq(t, strconv.Quote(network), string(body["networkName"]))
			}
			for _, field := range []string{"isSynced", "isUtxoIndexed", "serverVersion", "virtualDaaScore"} {
				require.NotContains(t, body, field)
			}
			if path == "/info/network" {
				require.JSONEq(t, "false", string(body["available"]))
				require.JSONEq(t, `"/ready"`, string(body["readinessEndpoint"]))
			}
		}
	}
}

func TestUnsupportedInfoNeverInventsValues(t *testing.T) {
	// No repository or RPC is required to report that a capability is unavailable.
	handler := infoHTTP.NewHandler(nil, nil, nil, nil, nil, zap.NewNop())
	router := chi.NewRouter()
	handler.RegisterRoutes(router)
	for _, path := range []string{"/info/halving", "/info/blockreward", "/info/coinsupply/total", "/info/network"} {
		t.Run(path, func(t *testing.T) {
			rec := httptest.NewRecorder()
			router.ServeHTTP(rec, httptest.NewRequest(http.MethodGet, path, nil))
			require.Equal(t, http.StatusOK, rec.Code)
			var body map[string]json.RawMessage
			require.NoError(t, json.Unmarshal(rec.Body.Bytes(), &body))
			require.JSONEq(t, "false", string(body["available"]))
			require.NotEmpty(t, body["reason"])
			if path == "/info/network" {
				require.JSONEq(t, `"/ready"`, string(body["readinessEndpoint"]))
				require.Len(t, body, 3)
			} else {
				require.Len(t, body, 2)
			}
		})
	}
}

func TestCoinSupplyKeepsAtomicPrecisionAndLabelsWholeCoinAlias(t *testing.T) {
	for _, amount := range []uint64{0, 1, 1<<53 - 1, 1<<53 + 1, math.MaxInt64} {
		t.Run(strconv.FormatUint(amount, 10), func(t *testing.T) {
			repo := &contractRepository{supply: domain.CoinSupply{CirculatingSompi: amount}}
			handler := infoHTTP.NewHandler(nil, app.NewGetCoinSupplyUseCase(repo), nil, nil, nil, zap.NewNop())
			rec := httptest.NewRecorder()
			handler.GetCoinSupply(rec, httptest.NewRequest(http.MethodGet, "/info/coinsupply", nil))
			require.Equal(t, http.StatusOK, rec.Code)
			var body map[string]json.RawMessage
			require.NoError(t, json.Unmarshal(rec.Body.Bytes(), &body))
			require.JSONEq(t, strconv.Quote(strconv.FormatUint(amount, 10)), string(body["circulatingSompi"]))
			require.JSONEq(t, strconv.FormatUint(amount/100_000_000, 10), string(body["circulatingSupply"]))
			require.JSONEq(t, `"floor-whole-coins"`, string(body["circulatingSupplyRounding"]))
			require.JSONEq(t, "false", string(body["maxSupplyAvailable"]))
			require.NotContains(t, body, "maxSompi")
			require.NotContains(t, body, "maxSupply")
			rec = httptest.NewRecorder()
			handler.GetCirculatingSupply(rec, httptest.NewRequest(http.MethodGet, "/info/coinsupply/circulating", nil))
			require.Equal(t, strconv.FormatUint(amount, 10), rec.Body.String())
		})
	}
}

func TestBlockDAGSeparatesIndexedFromVirtualFacts(t *testing.T) {
	for _, daa := range []*uint64{nil, new(uint64)} {
		repo := &contractRepository{block: domain.BlockDAGInfo{BlockCount: 1<<53 + 1, IndexedChainDAAScore: daa}}
		handler := infoHTTP.NewHandler(app.NewGetBlockDAGUseCase(repo), nil, nil, nil, nil, zap.NewNop())
		rec := httptest.NewRecorder()
		handler.GetBlockDAG(rec, httptest.NewRequest(http.MethodGet, "/info/blockdag", nil))
		require.Equal(t, http.StatusOK, rec.Code)
		var body map[string]json.RawMessage
		require.NoError(t, json.Unmarshal(rec.Body.Bytes(), &body))
		require.JSONEq(t, `"index"`, string(body["source"]))
		require.JSONEq(t, `"9007199254740993"`, string(body["blockCount"]))
		for _, field := range []string{"isSynced", "virtualDaaScore", "tipHashes", "headerCount", "pastMedianTime"} {
			require.NotContains(t, body, field)
		}
		if daa == nil {
			require.NotContains(t, body, "indexedChainDaaScore")
		} else {
			require.JSONEq(t, `"0"`, string(body["indexedChainDaaScore"]))
		}
	}
}
