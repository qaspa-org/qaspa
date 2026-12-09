package http_test

import (
	"context"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	"github.com/go-chi/chi/v5"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"

	"github.com/qaspa-org/qaspa/services/api/internal/features/addresses/app"
	"github.com/qaspa-org/qaspa/services/api/internal/features/addresses/domain"
	addrHttp "github.com/qaspa-org/qaspa/services/api/internal/features/addresses/transport/http"
)

type balanceRepo struct {
	app.AddressRepository
	balance uint64
}

func (m *balanceRepo) GetBalance(ctx context.Context, address string) (*domain.Balance, error) {
	return &domain.Balance{Address: address, Balance: m.balance}, nil
}

func (m *balanceRepo) GetBalances(ctx context.Context, addresses []string) ([]*domain.Balance, error) {
	out := make([]*domain.Balance, len(addresses))
	for i, a := range addresses {
		out[i] = &domain.Balance{Address: a, Balance: m.balance}
	}
	return out, nil
}

func (m *balanceRepo) GetUTXOs(ctx context.Context, address string, limit, offset int) ([]domain.UTXO, int, error) {
	return []domain.UTXO{{TransactionID: strings.Repeat("c", 64), Amount: m.balance}}, 1, nil
}

func TestGetBalance_ExactDecimalString(t *testing.T) {
	const maxSompi uint64 = 29_000_000_000 * 100_000_000
	repo := &balanceRepo{balance: maxSompi}
	handler := addrHttp.NewHandler(
		app.NewGetBalanceUseCase(repo),
		app.NewSearchBalancesUseCase(repo),
		app.NewGetUtxosUseCase(repo),
		nil, nil, nil,
	)
	router := chi.NewRouter()
	handler.RegisterRoutes(router)

	address := "kaspa:q" + strings.Repeat("q", 60)

	req := httptest.NewRequest(http.MethodGet, "/addresses/"+address+"/balance", nil)
	rec := httptest.NewRecorder()
	router.ServeHTTP(rec, req)
	require.Equal(t, http.StatusOK, rec.Code)
	assert.Contains(t, rec.Body.String(), `"balance":"2900000000000000000"`)

	req = httptest.NewRequest(http.MethodGet, "/addresses/"+address+"/utxos", nil)
	rec = httptest.NewRecorder()
	router.ServeHTTP(rec, req)
	require.Equal(t, http.StatusOK, rec.Code)
	assert.Contains(t, rec.Body.String(), `"amount":"2900000000000000000"`)
}
