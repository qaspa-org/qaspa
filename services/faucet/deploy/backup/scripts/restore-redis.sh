#!/bin/bash
# Redis Restore Script for Qaspa Faucet
# Restores Redis data from JSON backup

set -euo pipefail

BACKUP_DIR="${BACKUP_DIR:-/backups/redis}"
S3_BUCKET="${S3_BUCKET:-}"

log() { echo "[$(date +'%Y-%m-%d %H:%M:%S')] $1"; }
error() { echo "[$(date +'%Y-%m-%d %H:%M:%S')] ERROR: $1" >&2; }

usage() {
    echo "Usage: $0 <backup_file> [--dry-run] [--from-s3]"
    echo ""
    echo "Arguments:"
    echo "  backup_file    Backup file to restore (e.g., redis_20240101_120000.json.gz)"
    echo ""
    echo "Options:"
    echo "  --dry-run      Show what would be done without actually restoring"
    echo "  --from-s3      Download backup from S3 first"
    exit 1
}

# Parse arguments
BACKUP_FILE=""
DRY_RUN=false
FROM_S3=false

while [[ $# -gt 0 ]]; do
    case $1 in
        --dry-run)
            DRY_RUN=true
            shift
            ;;
        --from-s3)
            FROM_S3=true
            shift
            ;;
        -h|--help)
            usage
            ;;
        *)
            BACKUP_FILE="$1"
            shift
            ;;
    esac
done

if [[ -z "${BACKUP_FILE}" ]]; then
    error "Backup file is required"
    usage
fi

# Validate environment
if [[ -z "${REDIS_URL:-}" ]]; then
    error "REDIS_URL is not set"
    exit 1
fi

# Parse REDIS_URL
if [[ $REDIS_URL =~ redis://(:([^@]+)@)?([^:]+):([0-9]+)(/([0-9]+))? ]]; then
    REDIS_PASSWORD="${BASH_REMATCH[2]:-}"
    REDIS_HOST="${BASH_REMATCH[3]}"
    REDIS_PORT="${BASH_REMATCH[4]}"
    REDIS_DB="${BASH_REMATCH[6]:-0}"
else
    error "Invalid REDIS_URL format"
    exit 1
fi

# Build redis-cli command
REDIS_CLI=(redis-cli -e -h "${REDIS_HOST}" -p "${REDIS_PORT}" -n "${REDIS_DB}")
if [[ -n "${REDIS_PASSWORD}" ]]; then
    REDIS_CLI+=(-a "${REDIS_PASSWORD}")
fi

# Download from S3 if requested
if [[ "${FROM_S3}" == "true" ]]; then
    if [[ -z "${S3_BUCKET}" ]]; then
        error "S3_BUCKET is not set"
        exit 1
    fi

    log "Downloading from S3: s3://${S3_BUCKET}/redis/${BACKUP_FILE}"
    LOCAL_FILE="${BACKUP_DIR}/$(basename ${BACKUP_FILE})"

    if [[ "${DRY_RUN}" == "true" ]]; then
        log "[DRY RUN] Would download: s3://${S3_BUCKET}/redis/${BACKUP_FILE}"
    else
        mkdir -p "${BACKUP_DIR}"
        aws s3 cp "s3://${S3_BUCKET}/redis/${BACKUP_FILE}" "${LOCAL_FILE}"
        BACKUP_FILE="${LOCAL_FILE}"
    fi
else
    BACKUP_FILE="${BACKUP_DIR}/${BACKUP_FILE}"
fi

# Check if backup file exists
if [[ ! -f "${BACKUP_FILE}" ]] && [[ "${DRY_RUN}" == "false" ]]; then
    error "Backup file not found: ${BACKUP_FILE}"
    exit 1
fi

log "Restore configuration:"
log "  Source: ${BACKUP_FILE}"
log "  Target: ${REDIS_HOST}:${REDIS_PORT}/${REDIS_DB}"
log "  Dry run: ${DRY_RUN}"

if [[ "${DRY_RUN}" == "true" ]]; then
    log "[DRY RUN] Would restore Redis data from: ${BACKUP_FILE}"
    exit 0
fi

# Validate and decode the entire snapshot before issuing any Redis writes.
# Restore consumes only these staged records, including their decoded entries.
RECORDS_FILE=$(mktemp)
trap 'rm -f "${RECORDS_FILE}"' EXIT
if ! gunzip -c -- "${BACKUP_FILE}" | jq -cs '
    def text: type == "string" and (test("\\x00") | not);
    def valid_ttl:
        type == "number"
        and (tostring | test("^(0|-[12]|[1-9][0-9]*)\\z"))
        and . <= 9007199254740991;
    def quoted_key:
        test("^\"([^\"\\\\]|\\\\([\\\\\"abfnrtv]|x[0-9a-fA-F]{2}))*\"\\z");
    def decode:
        if (test("^([A-Za-z0-9+/]{4})*([A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?\\z") | not)
        then error("invalid base64") else . end
        | . as $encoded | @base64d
        | if (text | not) or (@base64 != $encoded) then error("invalid decoded text") else . end;
    def score:
        if test("^[+-]?inf\\z"; "i") then true
        elif test("^[+-]?([0-9]+(\\.[0-9]*)?|\\.[0-9]+)([eE][+-]?[0-9]+)?\\z") then
            try (tonumber | isinfinite | not) catch false
        else false end;
    def record:
        if type != "object" then error("expected record") else . end
        | if (.key | text | not) or (.value | text | not) or (.ttl | valid_ttl | not)
          then error("invalid key, value or TTL") else . end
        | if (has("key_encoding") and (.key_encoding | type != "string"))
             or (has("encoding") and (.encoding | type != "string"))
          then error("invalid encoding type") else . end
        | (.key_encoding // "plain") as $key_encoding
        | if ($key_encoding != "plain" and $key_encoding != "redis-quoted")
             or ($key_encoding == "redis-quoted" and (.key | quoted_key | not))
          then error("invalid key encoding") else . end
        | if .type == "string" then
            if (.encoding // "plain") != "plain" then error("invalid string encoding") else . end
          else . end
        | if .type == "string" then .
          elif .type == "hash" or .type == "set" or .type == "list" or .type == "zset" then
            if .encoding != "base64" then error("invalid collection encoding") else . end
            | .entries = (.value | decode | split("\n"))
            | if (.type == "hash" or .type == "zset") and (.entries | length % 2 != 0)
              then error("incomplete collection pair") else . end
            | if .type == "zset" and ([range(1; .entries | length; 2) as $i | .entries[$i] | score] | all | not)
              then error("invalid zset score") else . end
          else error("unsupported Redis type") end;
    if length != 1 or (.[0] | type) != "array" then error("expected one JSON array")
    # TTL -2: the key was gone when it was backed up. TTL 0: it had under half a second left. Restoring either would
    # make a rate limit counter permanent.
    else .[0] | map(record) | .[] | select(.ttl != -2 and .ttl != 0) end
' > "${RECORDS_FILE}"; then
    error "Invalid Redis backup: ${BACKUP_FILE}"
    exit 1
fi

log "Restoring Redis keys..."
redis_write() {
    local command="$1" arg
    shift
    if [[ "${KEY_ENCODING}" == "redis-quoted" ]]; then
        local quoted_args=()
        for arg in "$@"; do
            arg=${arg//\\/\\\\}
            arg=${arg//\"/\\\"}
            quoted_args+=("\"${arg}\"")
        done
        "${REDIS_CLI[@]}" --quoted-input "${command}" "${KEY}" "${quoted_args[@]}"
    else
        "${REDIS_CLI[@]}" "${command}" "${KEY}" "$@"
    fi
}

RESTORED=0
while IFS= read -r item; do
    # A sentinel preserves trailing newlines through shell command substitution.
    KEY=$(jq -j '.key' <<< "${item}"; printf '.')
    KEY=${KEY%.}
    KEY_ENCODING=$(jq -r '.key_encoding // "plain"' <<< "${item}")
    TYPE=$(jq -r '.type' <<< "${item}")
    TTL=$(jq -r '.ttl' <<< "${item}")

    if [[ "${TYPE}" == "string" ]]; then
        VALUE=$(jq -j '.value' <<< "${item}"; printf '.')
        VALUE=${VALUE%.}
        redis_write SET "${VALUE}" 2>/dev/null
    else
        redis_write DEL 2>/dev/null
        COUNT=$(jq '.entries | length' <<< "${item}")
        for ((INDEX=0; INDEX<COUNT; INDEX++)); do
            ENTRY=$(jq -j --argjson index "${INDEX}" '.entries[$index]' <<< "${item}"; printf '.')
            ENTRY=${ENTRY%.}
            case ${TYPE} in
                set) redis_write SADD "${ENTRY}" 2>/dev/null ;;
                list) redis_write RPUSH "${ENTRY}" 2>/dev/null ;;
                hash|zset)
                    INDEX=$((INDEX + 1))
                    NEXT=$(jq -j --argjson index "${INDEX}" '.entries[$index]' <<< "${item}"; printf '.')
                    NEXT=${NEXT%.}
                    if [[ "${TYPE}" == "hash" ]]; then
                        redis_write HSET "${ENTRY}" "${NEXT}" 2>/dev/null
                    else
                        redis_write ZADD "${NEXT}" "${ENTRY}" 2>/dev/null
                    fi
                    ;;
            esac
        done
    fi

    # Restore TTL if set
    if [[ "${TTL}" != -* ]]; then
        redis_write EXPIRE "${TTL}" 2>/dev/null
    fi

    RESTORED=$((RESTORED + 1))
done < "${RECORDS_FILE}"

log "Restored ${RESTORED} keys"
log "Redis restore complete"
