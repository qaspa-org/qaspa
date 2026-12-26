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

# Validate all TTLs before writing anything. Stage the checked records so the
# restore reads exactly what was validated, and pipefail catches gzip errors.
RECORDS_FILE=$(mktemp)
trap 'rm -f "${RECORDS_FILE}"' EXIT
if ! gunzip -c -- "${BACKUP_FILE}" | jq -cs '
    # Accept Redis TTL sentinels and decimal integers within the exact integer range of jq.
    # The upper bound also leaves room for Redis to convert to milliseconds
    # and add the current timestamp without overflowing a signed 64-bit value.
    def valid_ttl:
        type == "number"
        and (tostring | test("^(0|-[12]|[1-9][0-9]*)\\z"))
        and . <= 9007199254740991;

    if length != 1 or (.[0] | type) != "array" then
        error("expected one JSON array")
    elif any(.[0][]; type != "object" or (.ttl | valid_ttl | not)) then
        error("invalid Redis TTL")
    else
        .[0][]
    end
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
    KEY=$(jq -r '.key' <<< "${item}")
    KEY_ENCODING=$(jq -r '.key_encoding // "plain"' <<< "${item}")
    TYPE=$(jq -r '.type' <<< "${item}")
    TTL=$(jq -r '.ttl' <<< "${item}")
    ENCODING=$(jq -r '.encoding // "plain"' <<< "${item}")
    VALUE=$(jq -r '.value // empty' <<< "${item}")

    case ${TYPE} in
        string)
            # String values are stored as plain text (escaped JSON)
            redis_write SET "${VALUE}" 2>/dev/null
            ;;
        hash)
            # Hash values are base64 encoded newline-separated field/value pairs
            redis_write DEL 2>/dev/null
            if [[ "${ENCODING}" == "base64" ]]; then
                DECODED=$(echo "${VALUE}" | base64 -d)
                # Read pairs: field\nvalue\nfield\nvalue...
                FIELD=""
                while IFS= read -r line || [[ -n "$line" ]]; do
                    if [[ -z "${FIELD}" ]]; then
                        FIELD="${line}"
                    else
                        redis_write HSET "${FIELD}" "${line}" 2>/dev/null
                        FIELD=""
                    fi
                done <<< "${DECODED}"
            fi
            ;;
        set)
            # Set values are base64 encoded newline-separated members
            redis_write DEL 2>/dev/null
            if [[ "${ENCODING}" == "base64" ]]; then
                DECODED=$(echo "${VALUE}" | base64 -d)
                while IFS= read -r member || [[ -n "$member" ]]; do
                    if [[ -n "${member}" ]]; then
                        redis_write SADD "${member}" 2>/dev/null
                    fi
                done <<< "${DECODED}"
            fi
            ;;
        list)
            # List values are base64 encoded newline-separated elements
            redis_write DEL 2>/dev/null
            if [[ "${ENCODING}" == "base64" ]]; then
                DECODED=$(echo "${VALUE}" | base64 -d)
                while IFS= read -r elem || [[ -n "$elem" ]]; do
                    if [[ -n "${elem}" ]]; then
                        redis_write RPUSH "${elem}" 2>/dev/null
                    fi
                done <<< "${DECODED}"
            fi
            ;;
        zset)
            # Zset values are base64 encoded: member\nscore\nmember\nscore...
            redis_write DEL 2>/dev/null
            if [[ "${ENCODING}" == "base64" ]]; then
                DECODED=$(echo "${VALUE}" | base64 -d)
                MEMBER=""
                while IFS= read -r line || [[ -n "$line" ]]; do
                    if [[ -z "${MEMBER}" ]]; then
                        MEMBER="${line}"
                    else
                        SCORE="${line}"
                        redis_write ZADD "${SCORE}" "${MEMBER}" 2>/dev/null
                        MEMBER=""
                    fi
                done <<< "${DECODED}"
            fi
            ;;
        *)
            log "Skipping unknown type ${TYPE} for key: ${KEY}"
            continue
            ;;
    esac

    # Restore TTL if set
    if [[ "${TTL}" != -* && "${TTL}" != 0 ]]; then
        redis_write EXPIRE "${TTL}" 2>/dev/null
    fi

    RESTORED=$((RESTORED + 1))
done < "${RECORDS_FILE}"

log "Restored ${RESTORED} keys"
log "Redis restore complete"
