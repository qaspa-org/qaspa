package http_test

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"net/http/httptest"
	"os"
	"strings"
	"testing"

	"github.com/go-chi/chi/v5"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"

	"github.com/qaspa-org/qaspa/services/api/internal/features/addresses/app"
	"github.com/qaspa-org/qaspa/services/api/internal/features/addresses/domain"
	addrHttp "github.com/qaspa-org/qaspa/services/api/internal/features/addresses/transport/http"
)

var errDatabase = errors.New("database unavailable")

// brokenRepository fails every read, so an answer other than 500 shows the address was refused before any read.
type brokenRepository struct{}

func (brokenRepository) GetBalance(context.Context, string) (*domain.Balance, error) {
	return nil, errDatabase
}
func (brokenRepository) GetBalances(context.Context, []string) ([]*domain.Balance, error) {
	return nil, errDatabase
}
func (brokenRepository) GetUTXOs(context.Context, string, int, int) ([]domain.UTXO, int, error) {
	return nil, 0, errDatabase
}
func (brokenRepository) GetTransactions(context.Context, string, int, int) ([]domain.AddressTransaction, int, error) {
	return nil, 0, errDatabase
}
func (brokenRepository) GetTransactionCount(context.Context, string) (int, error) {
	return 0, errDatabase
}

func TestHandler_AddressErrors(t *testing.T) {
	raw, err := os.ReadFile("../../../../../../../testing/fixtures/pq_address_profiles_v1.json")
	require.NoError(t, err)
	var vectors struct {
		Profiles []struct {
			Name      string                     `json:"profile"`
			Addresses []struct{ Address string } `json:"addresses"`
		} `json:"profiles"`
	}
	require.NoError(t, json.Unmarshal(raw, &vectors))
	address := map[string]string{}
	for _, p := range vectors.Profiles {
		address[p.Name] = p.Addresses[0].Address
	}
	valid := address["pq-testnet-2"]
	require.NotEmpty(t, valid)
	require.NotEmpty(t, address["pq-devnet-1"])
	last := "q"
	if strings.HasSuffix(valid, last) {
		last = "p"
	}

	previous := app.PQProfile
	t.Cleanup(func() { app.PQProfile = previous })
	app.PQProfile = "pq-testnet-2"

	repo := brokenRepository{}
	router := chi.NewRouter()
	addrHttp.NewHandler(
		app.NewGetBalanceUseCase(repo),
		app.NewSearchBalancesUseCase(repo),
		app.NewGetUtxosUseCase(repo),
		app.NewGetTransactionsUseCase(repo),
		app.NewGetTransactionCountUseCase(repo),
		nil,
	).RegisterRoutes(router)

	for _, path := range []string{"balance", "utxos", "full-transactions", "transactions-count"} {
		for _, c := range []struct {
			name, address string
			status        int
		}{
			{"devnet address", address["pq-devnet-1"], http.StatusBadRequest},
			{"wrong checksum", valid[:len(valid)-1] + last, http.StatusBadRequest},
			{"stealth address", "qstest:" + strings.Repeat("q", 60), http.StatusForbidden},
			{"valid address, failing database", valid, http.StatusInternalServerError},
		} {
			t.Run(path+"/"+c.name, func(t *testing.T) {
				rec := httptest.NewRecorder()
				router.ServeHTTP(rec, httptest.NewRequest(http.MethodGet, "/addresses/"+c.address+"/"+path, nil))
				assert.Equal(t, c.status, rec.Code, rec.Body.String())
			})
		}
	}
}
