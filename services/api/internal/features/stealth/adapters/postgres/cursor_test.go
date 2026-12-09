package postgres

import (
	"encoding/base64"
	"testing"

	"github.com/stretchr/testify/require"

	"github.com/qaspa-org/qaspa/services/api/internal/features/stealth/domain"
)

func TestOutputCursorRoundTripIncludesOutputIndex(t *testing.T) {
	want := domain.StealthOutput{BlockDAAScore: 42, TransactionID: "abcd1234", OutputIndex: 3}
	cursor := encodeOutputCursor(want)
	score, txID, outputIndex, err := decodeOutputCursor(cursor)
	require.NoError(t, err)
	require.Equal(t, want.BlockDAAScore, score)
	require.Equal(t, want.TransactionID, txID)
	require.Equal(t, int32(want.OutputIndex), outputIndex)
}

func TestOutputCursorLegacyFormatPreservesOldBoundary(t *testing.T) {
	cursor := base64.StdEncoding.EncodeToString([]byte("42:abcd1234"))
	score, txID, outputIndex, err := decodeOutputCursor(cursor)
	require.NoError(t, err)
	require.Equal(t, uint64(42), score)
	require.Equal(t, "abcd1234", txID)
	require.Equal(t, int32(1<<31-1), outputIndex)
}

func TestOutputCursorRejectsMalformedValues(t *testing.T) {
	_, _, _, err := decodeOutputCursor("bad-base64!")
	require.Error(t, err)

	for _, raw := range []string{
		"not-a-score:tx:0",
		"9223372036854775808:tx:0",
		"42::0",
		"42:tx:-1",
		"42:tx:2147483648",
		"42:tx:0:extra",
	} {
		t.Run(raw, func(t *testing.T) {
			cursor := base64.StdEncoding.EncodeToString([]byte(raw))
			_, _, _, err := decodeOutputCursor(cursor)
			require.Error(t, err)
		})
	}
}

func TestPaginateOutputsOnlyReturnsCursorWhenMoreRowsExist(t *testing.T) {
	outputs := []domain.StealthOutput{
		{BlockDAAScore: 7, TransactionID: "tx-a", OutputIndex: 0},
		{BlockDAAScore: 7, TransactionID: "tx-a", OutputIndex: 1},
		{BlockDAAScore: 7, TransactionID: "tx-b", OutputIndex: 0},
	}

	fullPage, cursor := paginateOutputs(outputs[:2], 2)
	require.Len(t, fullPage, 2)
	require.Empty(t, cursor, "exactly limit rows means there is no next page")

	page, cursor := paginateOutputs(outputs, 2)
	require.Len(t, page, 2)
	require.NotEmpty(t, cursor)
	score, txID, outputIndex, err := decodeOutputCursor(cursor)
	require.NoError(t, err)
	require.Equal(t, uint64(7), score)
	require.Equal(t, "tx-a", txID)
	require.Equal(t, int32(1), outputIndex)
}

func TestScanCursorRequiresOutputIndexAndRoundTripsSameScoreBoundary(t *testing.T) {
	want := domain.StealthOutput{BlockDAAScore: 42, TransactionID: "abcd1234", OutputIndex: 7}
	cursor := encodeOutputCursor(want)
	score, txID, outputIndex, err := decodeScanCursor(cursor)
	require.NoError(t, err)
	require.Equal(t, want.BlockDAAScore, score)
	require.Equal(t, want.TransactionID, txID)
	require.Equal(t, int32(want.OutputIndex), outputIndex)

	legacy := base64.StdEncoding.EncodeToString([]byte("42:abcd1234"))
	_, _, _, err = decodeScanCursor(legacy)
	require.Error(t, err, "a DAA-only legacy cursor cannot safely split outputs sharing one score")
}
