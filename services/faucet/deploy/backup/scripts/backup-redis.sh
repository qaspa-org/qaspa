#!/bin/bash
# Redis Backup Script for Qaspa Faucet
# Exports Redis data with optional S3 upload

set -euo pipefail

BACKUP_DIR="${BACKUP_DIR:-/backups/redis}"
RETENTION_DAYS="${RETENTION_DAYS:-7}"
S3_BUCKET="${S3_BUCKET:-}"
TIMESTAMP=$(date +%Y%m%d_%H%M%S)
BACKUP_FILE="redis_${TIMESTAMP}"

log() { echo "[$(date +'%Y-%m-%d %H:%M:%S')] $1"; }
error() { echo "[$(date +'%Y-%m-%d %H:%M:%S')] ERROR: $1" >&2; }

# Validate environment
if [[ -z "${REDIS_URL:-}" ]]; then
    error "REDIS_URL is not set"
    exit 1
fi

# Parse REDIS_URL: redis://[:password@]host:port[/db]
if [[ $REDIS_URL =~ redis://(:([^@]+)@)?([^:]+):([0-9]+)(/([0-9]+))? ]]; then
    REDIS_PASSWORD="${BASH_REMATCH[2]:-}"
    REDIS_HOST="${BASH_REMATCH[3]}"
    REDIS_PORT="${BASH_REMATCH[4]}"
    REDIS_DB="${BASH_REMATCH[6]:-0}"
else
    error "Invalid REDIS_URL format"
    exit 1
fi

mkdir -p "${BACKUP_DIR}"

log "Starting Redis backup..."
log "Redis: ${REDIS_HOST}:${REDIS_PORT}/${REDIS_DB}"

# Build redis-cli command
REDIS_CLI=(redis-cli -e -h "${REDIS_HOST}" -p "${REDIS_PORT}")
if [[ -n "${REDIS_PASSWORD}" ]]; then
    REDIS_CLI+=(-a "${REDIS_PASSWORD}")
fi

# Trigger BGSAVE
log "Triggering BGSAVE..."
# refused while another save runs, which the wait below covers; the export does not read the RDB file
"${REDIS_CLI[@]}" BGSAVE 2>/dev/null || log "BGSAVE not started"

# Wait for BGSAVE to complete (max 60 seconds)
log "Waiting for BGSAVE to complete..."
WAIT_COUNT=0
while [[ ${WAIT_COUNT} -lt 60 ]]; do
    BGSAVE_STATUS=$("${REDIS_CLI[@]}" INFO persistence 2>/dev/null | grep rdb_bgsave_in_progress | cut -d: -f2 | tr -d '\r')
    if [[ "${BGSAVE_STATUS}" == "0" ]]; then
        break
    fi
    sleep 1
    ((++WAIT_COUNT))
done

log "BGSAVE completed"

# Export keys as JSON (works for remote Redis)
log "Exporting keys to JSON..."
OUTPUT_FILE=$(mktemp "${BACKUP_DIR}/.redis-snapshot.XXXXXXXX")
trap 'rm -f -- "${OUTPUT_FILE}" "${OUTPUT_FILE}.gz"' EXIT

echo "[" > "${OUTPUT_FILE}"
FIRST=true

# In standard output mode SCAN emits one Redis-quoted key per line,
# including for empty keys or keys containing newlines and NUL bytes.
LC_ALL=C "${REDIS_CLI[@]}" -n "${REDIS_DB}" --no-raw --scan 2>/dev/null |
    while IFS= read -r key; do
    TYPE=$("${REDIS_CLI[@]}" -n "${REDIS_DB}" --quoted-input TYPE "${key}" 2>/dev/null)
    TTL=$("${REDIS_CLI[@]}" -n "${REDIS_DB}" --quoted-input TTL "${key}" 2>/dev/null)

    # NOTE: For hash/set/list/zset types, values are base64 encoded to handle
    # special characters (commas, newlines, quotes) safely
    case ${TYPE} in
        string)
            VALUE=$("${REDIS_CLI[@]}" -n "${REDIS_DB}" --quoted-input GET "${key}" 2>/dev/null)
            ENCODING="plain"
            ;;
        hash)
            # Store as JSON array of [field, value, field, value, ...]
            RAW_VALUE=$("${REDIS_CLI[@]}" -n "${REDIS_DB}" --quoted-input HGETALL "${key}" 2>/dev/null)
            VALUE=$(printf '%s' "${RAW_VALUE}" | base64 | tr -d '\n')
            ENCODING="base64"
            ;;
        set)
            # Store as base64-encoded newline-separated values
            RAW_VALUE=$("${REDIS_CLI[@]}" -n "${REDIS_DB}" --quoted-input SMEMBERS "${key}" 2>/dev/null)
            VALUE=$(printf '%s' "${RAW_VALUE}" | base64 | tr -d '\n')
            ENCODING="base64"
            ;;
        list)
            # Store as base64-encoded newline-separated values
            RAW_VALUE=$("${REDIS_CLI[@]}" -n "${REDIS_DB}" --quoted-input LRANGE "${key}" 0 -1 2>/dev/null)
            VALUE=$(printf '%s' "${RAW_VALUE}" | base64 | tr -d '\n')
            ENCODING="base64"
            ;;
        zset)
            # Store as base64-encoded: member1\nscore1\nmember2\nscore2...
            RAW_VALUE=$("${REDIS_CLI[@]}" -n "${REDIS_DB}" --quoted-input ZRANGE "${key}" 0 -1 WITHSCORES 2>/dev/null)
            VALUE=$(printf '%s' "${RAW_VALUE}" | base64 | tr -d '\n')
            ENCODING="base64"
            ;;
        *)
            continue
            ;;
    esac

    if [[ "${FIRST}" == "true" ]]; then
        FIRST=false
    else
        echo "," >> "${OUTPUT_FILE}"
    fi

    # Keep the legacy plain key for names that needed no Redis escaping.
    # Redis-quoted keys carry an explicit encoding so restore can decode bytes.
    jq -cn --arg key "${key}" --arg type "${TYPE}" --argjson ttl "${TTL}" \
        --arg encoding "${ENCODING}" --arg value "${VALUE}" '
        {$type, $ttl, $encoding, $value} +
        (if $key | test("^\"[A-Za-z0-9:._-]+\"$") then {key: $key[1:-1]}
         else {key: $key, key_encoding: "redis-quoted"} end)
    ' >> "${OUTPUT_FILE}"
done

echo "]" >> "${OUTPUT_FILE}"

jq -es 'length == 1 and (.[0] | type == "array")' "${OUTPUT_FILE}" >/dev/null
BACKUP_FILE="${BACKUP_FILE}.json.gz"
gzip -c "${OUTPUT_FILE}" > "${OUTPUT_FILE}.gz"
mv -- "${OUTPUT_FILE}.gz" "${BACKUP_DIR}/${BACKUP_FILE}"

BACKUP_SIZE=$(du -h "${BACKUP_DIR}/${BACKUP_FILE}" | cut -f1)
log "Backup created: ${BACKUP_FILE} (${BACKUP_SIZE})"

# Upload to S3 if configured
if [[ -n "${S3_BUCKET}" ]]; then
    log "Uploading to S3..."
    aws s3 cp \
        "${BACKUP_DIR}/${BACKUP_FILE}" \
        "s3://${S3_BUCKET}/redis/${BACKUP_FILE}" \
        --storage-class STANDARD_IA
    log "Uploaded to S3"
fi

# Cleanup old backups
find "${BACKUP_DIR}" -name "redis_*" -mtime +${RETENTION_DAYS} -delete

BACKUP_COUNT=$(find "${BACKUP_DIR}" -name "redis_*" | wc -l)
log "Redis backup complete. Total local backups: ${BACKUP_COUNT}"
