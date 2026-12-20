package postgres_test

import (
	"context"
	"testing"

	"github.com/stretchr/testify/require"

	"github.com/qaspa-org/qaspa/services/api/internal/features/info/adapters/postgres"
	"github.com/qaspa-org/qaspa/services/api/internal/testutil"
)

// The info endpoints name the network the index is bound to (vars.network_name), never a fixed name.
func TestRepository_NetworkName_Integration(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping integration test in short mode")
	}
	db := testutil.NewTestDB(t)
	defer db.Close(t)
	ctx := context.Background()
	repo := postgres.NewRepository(db.Pool)

	names := func() (string, string) {
		t.Helper()
		dag, err := repo.GetBlockDAGInfo(ctx)
		require.NoError(t, err)
		network, err := repo.GetNetworkInfo(ctx)
		require.NoError(t, err)
		return dag.NetworkName, network.NetworkName
	}

	_, err := db.Pool.Exec(ctx, `DELETE FROM vars WHERE key = 'network_name'`)
	require.NoError(t, err)
	dag, network := names()
	require.Empty(t, dag, "an unbound index has no network name")
	require.Empty(t, network, "an unbound index has no network name")

	_, err = db.Pool.Exec(ctx, `INSERT INTO vars (key, value) VALUES ('network_name', 'kaspa-devnet')`)
	require.NoError(t, err)
	dag, network = names()
	require.Equal(t, "kaspa-devnet", dag)
	require.Equal(t, "kaspa-devnet", network)

	_, err = db.Pool.Exec(ctx, `UPDATE vars SET value = 'kaspa-testnet-1' WHERE key = 'network_name'`)
	require.NoError(t, err)
	dag, network = names()
	require.Equal(t, "kaspa-testnet-1", dag)
	require.Equal(t, "kaspa-testnet-1", network)

	_, err = db.Pool.Exec(ctx, `DROP TABLE vars`)
	require.NoError(t, err)
	dag, network = names()
	require.Empty(t, dag, "before the indexer migration there is no vars table")
	require.Empty(t, network, "before the indexer migration there is no vars table")
}
