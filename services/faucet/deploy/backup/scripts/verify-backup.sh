#!/bin/bash
# Backup Verification Script for Qaspa Faucet
# Checks backup age, integrity, and S3 sync status

set -euo pipefail

BACKUP_DIR="${BACKUP_DIR:-/backups}"
ALERT_WEBHOOK="${ALERT_WEBHOOK:-}"
MAX_PG_AGE_HOURS="${MAX_PG_AGE_HOURS:-25}"
MAX_REDIS_AGE_HOURS="${MAX_REDIS_AGE_HOURS:-25}"

log() { echo "[$(date +'%Y-%m-%d %H:%M:%S')] $1"; }
error() { echo "[$(date +'%Y-%m-%d %H:%M:%S')] ERROR: $1" >&2; }

send_alert() {
    local message="$1"
    local severity="${2:-warning}"

    if [[ -n "${ALERT_WEBHOOK}" ]]; then
        curl -s -X POST "${ALERT_WEBHOOK}" \
            -H "Content-Type: application/json" \
            -d "{\"text\": \"[${severity}] Faucet Backup: ${message}\"}" || true
    fi

    if [[ "${severity}" == "critical" ]]; then
        error "${message}"
    else
        log "ALERT: ${message}"
    fi
}

ERRORS=0
WARNINGS=0

# Check PostgreSQL backups
log "Checking PostgreSQL backups..."
PG_BACKUP_DIR="${BACKUP_DIR}/postgres"

if [[ -d "${PG_BACKUP_DIR}" ]]; then
    PG_LATEST=$(find "${PG_BACKUP_DIR}" -name "faucet_*.sql.gz" -type f 2>/dev/null | xargs ls -t 2>/dev/null | head -1 || echo "")

    if [[ -z "${PG_LATEST}" ]]; then
        send_alert "No PostgreSQL backup found!" "critical"
        ((++ERRORS))
    else
        # Get file age in hours (macOS compatible)
        if [[ "$(uname)" == "Darwin" ]]; then
            FILE_TIME=$(stat -f %m "${PG_LATEST}")
        else
            FILE_TIME=$(stat -c %Y "${PG_LATEST}")
        fi
        NOW=$(date +%s)
        PG_AGE_HOURS=$(( (NOW - FILE_TIME) / 3600 ))

        if [[ ${PG_AGE_HOURS} -gt ${MAX_PG_AGE_HOURS} ]]; then
            send_alert "PostgreSQL backup is ${PG_AGE_HOURS} hours old (threshold: ${MAX_PG_AGE_HOURS}h)" "critical"
            ((++ERRORS))
        else
            log "PostgreSQL backup OK (${PG_AGE_HOURS}h old): $(basename ${PG_LATEST})"
        fi

        # Verify integrity
        if ! gunzip -t "${PG_LATEST}" 2>/dev/null; then
            send_alert "PostgreSQL backup is corrupted: $(basename ${PG_LATEST})" "critical"
            ((++ERRORS))
        else
            log "PostgreSQL backup integrity: OK"
        fi

        # Check backup size (should be > 1KB for non-empty DB)
        if [[ "$(uname)" == "Darwin" ]]; then
            BACKUP_SIZE=$(stat -f %z "${PG_LATEST}")
        else
            BACKUP_SIZE=$(stat -c %s "${PG_LATEST}")
        fi

        if [[ ${BACKUP_SIZE} -lt 1024 ]]; then
            send_alert "PostgreSQL backup suspiciously small: ${BACKUP_SIZE} bytes" "warning"
            ((++WARNINGS))
        fi
    fi
else
    send_alert "PostgreSQL backup directory not found: ${PG_BACKUP_DIR}" "critical"
    ((++ERRORS))
fi

# Check Redis backups
log "Checking Redis backups..."
REDIS_BACKUP_DIR="${BACKUP_DIR}/redis"

if [[ -d "${REDIS_BACKUP_DIR}" ]]; then
    REDIS_LATEST=""
    for snapshot in "${REDIS_BACKUP_DIR}"/redis_*.json.gz; do
        if [[ -f "${snapshot}" && ( -z "${REDIS_LATEST}" || "${snapshot}" -nt "${REDIS_LATEST}" ) ]]; then
            REDIS_LATEST="${snapshot}"
        fi
    done

    if [[ -z "${REDIS_LATEST}" ]]; then
        send_alert "No Redis backup found!" "warning"
        ((++WARNINGS))
    else
        if [[ "$(uname)" == "Darwin" ]]; then
            FILE_TIME=$(stat -f %m "${REDIS_LATEST}")
        else
            FILE_TIME=$(stat -c %Y "${REDIS_LATEST}")
        fi
        NOW=$(date +%s)
        REDIS_AGE_HOURS=$(( (NOW - FILE_TIME) / 3600 ))

        if [[ ${REDIS_AGE_HOURS} -gt ${MAX_REDIS_AGE_HOURS} ]]; then
            send_alert "Redis backup is ${REDIS_AGE_HOURS} hours old (threshold: ${MAX_REDIS_AGE_HOURS}h)" "warning"
            ((++WARNINGS))
        else
            log "Redis backup OK (${REDIS_AGE_HOURS}h old): $(basename ${REDIS_LATEST})"
        fi
        if ! gunzip -c "${REDIS_LATEST}" | jq -es 'length == 1 and (.[0] | type == "array")' >/dev/null; then
            send_alert "Redis backup is invalid: $(basename "${REDIS_LATEST}")" "critical"
            ((++ERRORS))
        fi
    fi
else
    log "Redis backup directory not found (may be expected if not configured)"
fi

# Check S3 sync (if configured)
if [[ -n "${S3_BUCKET:-}" ]]; then
    log "Checking S3 backups..."

    S3_PG_COUNT=$(aws s3 ls "s3://${S3_BUCKET}/postgres/" --recursive 2>/dev/null | wc -l || echo "0")
    S3_REDIS_COUNT=$(aws s3 ls "s3://${S3_BUCKET}/redis/" --recursive 2>/dev/null | wc -l || echo "0")

    log "S3 PostgreSQL backups: ${S3_PG_COUNT}"
    log "S3 Redis backups: ${S3_REDIS_COUNT}"

    if [[ ${S3_PG_COUNT} -eq 0 ]]; then
        send_alert "No PostgreSQL backups in S3!" "critical"
        ((++ERRORS))
    fi
fi

# Summary
log "----------------------------------------"
log "Verification Summary:"
log "  Errors: ${ERRORS}"
log "  Warnings: ${WARNINGS}"
log "----------------------------------------"

if [[ ${ERRORS} -eq 0 ]]; then
    log "All backup checks passed"
    exit 0
else
    error "${ERRORS} backup check(s) failed"
    exit 1
fi
