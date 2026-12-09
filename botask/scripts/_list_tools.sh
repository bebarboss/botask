#!/usr/bin/env bash
set -euo pipefail
docker exec botask-postgres-1 psql -U openbot -d openbot -c '\dt' | head -80
echo '--- audit ---'
docker exec botask-postgres-1 psql -U openbot -d openbot -c "SELECT type, payload::text FROM audit_events WHERE type LIKE '%tool%' ORDER BY created_at DESC LIMIT 5;" 2>/dev/null || \
docker exec botask-postgres-1 psql -U openbot -d openbot -c "SELECT table_name FROM information_schema.tables WHERE table_schema='public' AND table_name ILIKE '%audit%' OR table_name ILIKE '%tool%' OR table_name ILIKE '%skill%';"
