# Sourced by run.sh and integrated.sh. Trust the local independently produced fixtures, never RPC.
LIVE_PROFILE=${LIVE_PROFILE-pq-devnet-1}
case "$LIVE_PROFILE" in
    pq-devnet-1)
        PROFILE_FIXTURE=$repo/testing/fixtures/pq_address_profiles_v1.json
        PAYMENT_CORPUS=$repo/testing/fixtures/pq_payment_v1.json
        MINER_BPS=1 ;;
    pq-testnet-3)
        PROFILE_FIXTURE=$repo/testing/fixtures/pq_testnet3.json
        PAYMENT_CORPUS=$repo/testing/fixtures/pq_payment_87.json
        MINER_BPS=10 ;;
    *) echo "unsupported live-chain profile: $LIVE_PROFILE" >&2; exit 2 ;;
esac
export LIVE_PROFILE
read -r EXPECTED_GENESIS_HASH EXPECTED_CHAIN_ID EXPECTED_NETWORK_NAME ADDRESS_HRP NODE_FLAG EXPECTED_ADMISSION COINBASE_MATURITY < <(
    python3 -B "$repo/services/indexer/tests/live_profile.py"
)
export EXPECTED_GENESIS_HASH EXPECTED_CHAIN_ID EXPECTED_NETWORK_NAME EXPECTED_ADMISSION COINBASE_MATURITY ADDRESS_HRP
