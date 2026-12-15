package http_test

import (
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"

	"github.com/qaspa-org/qaspa/services/api/internal/features/transactions/app"
	"github.com/qaspa-org/qaspa/services/api/internal/features/transactions/domain"
	txHttp "github.com/qaspa-org/qaspa/services/api/internal/features/transactions/transport/http"
)

// getByIDRepo returns a fixed transaction from GetByID.
type getByIDRepo struct {
	mockTransactionRepository
	tx *domain.Transaction
}

func (m *getByIDRepo) GetByID(ctx context.Context, txID string, resolveInputs bool) (*domain.Transaction, error) {
	return m.tx, nil
}

// 2^53+1 is the smallest positive integer a float64 (and therefore a JSON
// number in the browser) cannot represent.
const aboveJSSafeInteger uint64 = 1<<53 + 1

// maxSompi mirrors MAX_SOMPI = 29_000_000_000 * 100_000_000 (consensus/core/src/constants.rs).
const maxSompi uint64 = 29_000_000_000 * 100_000_000

func TestGetTransaction_AmountsAreExactDecimalStrings(t *testing.T) {
	prevAmount := maxSompi
	addr := "kaspa:qqexample"
	repo := &getByIDRepo{tx: &domain.Transaction{
		TransactionID: strings.Repeat("a", 64),
		BlockTime:     time.Unix(1700000000, 0),
		Inputs: []domain.TxInput{{
			PreviousOutpointHash:    strings.Repeat("b", 64),
			PreviousOutpointAmount:  &prevAmount,
			PreviousOutpointAddress: &addr,
		}},
		Outputs: []domain.TxOutput{
			{Index: 0, Amount: aboveJSSafeInteger},
			{Index: 1, Amount: maxSompi - aboveJSSafeInteger},
		},
	}}
	handler := txHttp.NewHandler(app.NewGetTransactionUseCase(repo), nil, nil)
	router := newTestRouter(handler)

	req := httptest.NewRequest(http.MethodGet, "/transactions/"+strings.Repeat("a", 64)+"?resolve_previous_outpoints=light", nil)
	rec := httptest.NewRecorder()
	router.ServeHTTP(rec, req)
	require.Equal(t, http.StatusOK, rec.Code)

	// Raw JSON: amounts must be quoted decimal strings, not numbers.
	var raw struct {
		Inputs []struct {
			PreviousOutpointAmount   json.RawMessage `json:"previous_outpoint_amount"`
			PreviousOutpointResolved struct {
				Amount json.RawMessage `json:"amount"`
			} `json:"previous_outpoint_resolved"`
		} `json:"inputs"`
		Outputs []struct {
			Amount json.RawMessage `json:"amount"`
		} `json:"outputs"`
	}
	require.NoError(t, json.Unmarshal(rec.Body.Bytes(), &raw))
	require.Len(t, raw.Inputs, 1)
	require.Len(t, raw.Outputs, 2)
	assert.Equal(t, `"2900000000000000000"`, string(raw.Inputs[0].PreviousOutpointAmount))
	assert.Equal(t, `"2900000000000000000"`, string(raw.Inputs[0].PreviousOutpointResolved.Amount))
	assert.Equal(t, `"9007199254740993"`, string(raw.Outputs[0].Amount))
	assert.Equal(t, `"2890992800745259007"`, string(raw.Outputs[1].Amount))

	// And decoding through the DTO type is exact.
	var dto txHttp.TransactionDTO
	require.NoError(t, json.Unmarshal(rec.Body.Bytes(), &dto))
	assert.Equal(t, aboveJSSafeInteger, uint64(dto.Outputs[0].Amount))
	assert.Equal(t, maxSompi-aboveJSSafeInteger, uint64(dto.Outputs[1].Amount))
	require.NotNil(t, dto.Inputs[0].PreviousOutpointAmount)
	assert.Equal(t, maxSompi, uint64(*dto.Inputs[0].PreviousOutpointAmount))
}

// The explorer's Spent/Unspent tag reads these fields: an unspent output says so explicitly (false, no spender), and a
// spent one names the transaction that spent it.
func TestGetTransaction_OutputsCarrySpentState(t *testing.T) {
	spender := strings.Repeat("c", 64)
	repo := &getByIDRepo{tx: &domain.Transaction{
		TransactionID: strings.Repeat("a", 64),
		BlockTime:     time.Unix(1700000000, 0),
		Outputs: []domain.TxOutput{
			{Index: 0, Amount: 1, IsSpent: true, SpendingTxID: &spender},
			{Index: 1, Amount: 2},
		},
	}}
	router := newTestRouter(txHttp.NewHandler(app.NewGetTransactionUseCase(repo), nil, nil))
	req := httptest.NewRequest(http.MethodGet, "/transactions/"+strings.Repeat("a", 64), nil)
	rec := httptest.NewRecorder()
	router.ServeHTTP(rec, req)
	require.Equal(t, http.StatusOK, rec.Code)

	var raw struct {
		Outputs []map[string]json.RawMessage `json:"outputs"`
	}
	require.NoError(t, json.Unmarshal(rec.Body.Bytes(), &raw))
	require.Len(t, raw.Outputs, 2)
	assert.Equal(t, "true", string(raw.Outputs[0]["is_spent"]))
	assert.Equal(t, `"`+spender+`"`, string(raw.Outputs[0]["spending_transaction_id"]))
	assert.Equal(t, "false", string(raw.Outputs[1]["is_spent"]))
	_, named := raw.Outputs[1]["spending_transaction_id"]
	assert.False(t, named)
}
