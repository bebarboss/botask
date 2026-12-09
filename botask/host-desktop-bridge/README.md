# host-desktop-bridge (BotAsk)

Localhost MCP so a Bot can drive **this** Windows desktop (screenshot, click,
type) without RDP loopback. Passwords are never stored here — the bridge only
injects input the Bot (or you) already sent.

Runs on the host Windows session only. Do **not** put this service in Docker;
it must see the interactive desktop.

## Security

- Opt-in: set `BOTASK_HOST_DESKTOP=1` and `VITE_BOTASK_HOST_DESKTOP=1` (see `.env.example`).
- Bind is `127.0.0.1` only — not reachable from the LAN.
- The Bot can see anything on screen and type into focused windows. Stop the
  process when finished. Prefer the isolated Bot computer unless you need this.

## Start

```bash
cd botask/host-desktop-bridge
bun run start
# or: node server.mjs
```

Default URL: `http://127.0.0.1:8788`

| Path | Role |
|---|---|
| `GET /health` | `{ ok, ready, mode: "host-desktop", mcpUrl }` |
| `GET /mcp` | Tool catalogue |
| `POST /mcp` | JSON-RPC `tools/list` / `tools/call` |
| `POST /tools/<name>` | Direct tool invoke with JSON body |
| `GET /screenshot` | PNG of the virtual screen (for the Settings session UI) |

Port override: `HOST_DESKTOP_BRIDGE_PORT=8788`.

## Wire into BotAsk

1. Enable the flags and restart the web app.
2. Settings → Computer → **This Windows PC** → Copy MCP URL.
3. Connections → **Your own MCP servers** → add `http://127.0.0.1:8788/mcp`.
4. Keep the bridge process running while the Bot uses host tools.

From other containers on the same machine, `127.0.0.1` is the container’s
loopback, not the Windows host. Prefer adding the MCP from the Desktop/web app
on the host, or use the host gateway address your engine provides.

## Tools

| Tool | Effect | Body |
|---|---|---|
| `host.screenshot` | Read-only | — |
| `host.click` | Changes things | `{ "x", "y", "button?": "left\|right" }` |
| `host.double_click` | Changes things | `{ "x", "y" }` |
| `host.drag` | Changes things | `{ "fromX", "fromY", "toX", "toY" }` |
| `host.scroll` | Changes things | `{ "x", "y", "deltaY" }` |
| `host.type` | Changes things | `{ "text" }` |
| `host.key` | Changes things | `{ "key": "ctrl+c" }` |

`ready` is `true` only on `win32`. Automation uses PowerShell + Win32 (no
native npm modules).
