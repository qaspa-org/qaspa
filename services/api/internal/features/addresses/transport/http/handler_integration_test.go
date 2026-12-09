package http_test

import (
	"context"
	"fmt"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"

	"github.com/go-chi/chi/v5"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"

	sqlcdb "github.com/qaspa-org/qaspa/services/api/internal/db/sqlc"
	"github.com/qaspa-org/qaspa/services/api/internal/features/addresses/adapters/postgres"
	"github.com/qaspa-org/qaspa/services/api/internal/features/addresses/app"
	addrHttp "github.com/qaspa-org/qaspa/services/api/internal/features/addresses/transport/http"
	"github.com/qaspa-org/qaspa/services/api/internal/testutil"
)

func insertUTXO(t *testing.T, db *testutil.TestDB, txID, address string, amount int64) {
	t.Helper()
	_, err := db.Pool.Exec(context.Background(), `
		INSERT INTO utxos (transaction_id, output_index, address, amount, script_public_key, script_type, block_daa_score)
		VALUES ($1, 0, $2, $3, '\x00', 'pubkey', 1)`, txID, address, amount)
	require.NoError(t, err)
}

// Full stack HTTP -> use case -> sqlc -> PostgreSQL with amounts above 2^53 and
// near the bigint limit: values must be exact and overflow must be an error.
func TestHandler_SompiAmounts_E2E(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping E2E test in short mode")
	}

	db := testutil.NewTestDB(t)
	defer db.Close(t)

	repo := postgres.NewRepository(sqlcdb.New(db.Pool))
	handler := addrHttp.NewHandler(
		app.NewGetBalanceUseCase(repo),
		app.NewSearchBalancesUseCase(repo),
		app.NewGetUtxosUseCase(repo),
		nil, nil, repo,
	)
	router := chi.NewRouter()
	handler.RegisterRoutes(router)

	const maxSompi int64 = 29_000_000_000 * 100_000_000
	address := "kaspa:q" + strings.Repeat("q", 60)

	get := func(path string) *httptest.ResponseRecorder {
		rec := httptest.NewRecorder()
		router.ServeHTTP(rec, httptest.NewRequest(http.MethodGet, path, nil))
		return rec
	}

	t.Run("balance above 2^53 is an exact string", func(t *testing.T) {
		db.Truncate(t, "utxos")
		insertUTXO(t, db, "tx1", address, 1<<53) // 9007199254740992
		insertUTXO(t, db, "tx2", address, 1)     // sum 9007199254740993 = 2^53+1

		rec := get("/addresses/" + address + "/balance")
		require.Equal(t, http.StatusOK, rec.Code)
		assert.Contains(t, rec.Body.String(), `"balance":"9007199254740993"`)
	})

	t.Run("MAX_SOMPI in balance, top and distribution", func(t *testing.T) {
		db.Truncate(t, "utxos")
		insertUTXO(t, db, "tx1", address, maxSompi)

		rec := get("/addresses/" + address + "/balance")
		require.Equal(t, http.StatusOK, rec.Code)
		assert.Contains(t, rec.Body.String(), fmt.Sprintf(`"balance":"%d"`, maxSompi))

		rec = get("/addresses/distribution")
		require.Equal(t, http.StatusOK, rec.Code)
		assert.Contains(t, rec.Body.String(), fmt.Sprintf(`"amount":"%d"`, maxSompi))
	})

	t.Run("sum beyond bigint fails loudly instead of wrapping", func(t *testing.T) {
		db.Truncate(t, "utxos")
		for i := 0; i < 4; i++ { // 4 * 2.9e18 = 1.16e19 > 9.22e18
			insertUTXO(t, db, fmt.Sprintf("tx%d", i), address, maxSompi)
		}

		rec := get("/addresses/" + address + "/balance")
		assert.Equal(t, http.StatusInternalServerError, rec.Code)
		assert.NotContains(t, rec.Body.String(), `"balance"`)
	})
}
