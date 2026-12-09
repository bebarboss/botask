# rdp-bridge (BotAsk phase 6)

MCP + Guacamole bridge so a Bot can drive a Windows PC over Remote Desktop
without installing anything on that PC. Passwords stay in OpenBot Vault; this
service only receives the Vault secret *name* from Settings.

## Status

Scaffold only. Tools and Guacamole WebSocket are stubs until FreeRDP/`guacd`
are wired. Enable with:

```bash
# from repo root
docker compose -f docker-compose.yml -f botask/rdp-bridge/docker-compose.rdp.yml up -d rdp-bridge
```

Then add the MCP URL under **Connections → Your own MCP servers**:

`http://rdp-bridge:8787/mcp` (from other containers) or
`http://127.0.0.1:8787/mcp` (from the host).

## Planned tools

| Tool | Effect |
|---|---|
| `rdp.connect` | Changes things |
| `rdp.disconnect` | Changes things |
| `rdp.screenshot` | Read-only |
| `rdp.click` / `double_click` / `drag` / `scroll` | Changes things |
| `rdp.type` / `rdp.key` | Changes things |

## Flags

`BOTASK_RDP=1` and `VITE_BOTASK_RDP=1` show the Settings UI. They do not start
this container by themselves.
