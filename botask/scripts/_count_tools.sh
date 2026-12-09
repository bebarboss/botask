#!/usr/bin/env bash
set -euo pipefail
docker exec botask-postgres-1 psql -U openbot -d openbot <<'SQL'
SELECT COUNT(*) AS mcp_tools FROM mcp_tools;
SELECT COUNT(*) AS components FROM components;
SELECT COUNT(*) AS component_functions FROM component_functions;
SELECT COUNT(*) AS skill_tools FROM skill_tools;
SELECT type, left(payload::text, 300) AS payload
FROM audit_events
WHERE type ILIKE '%tool%'
ORDER BY created_at DESC
LIMIT 8;
SQL
