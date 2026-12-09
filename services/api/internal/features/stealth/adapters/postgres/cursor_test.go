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
