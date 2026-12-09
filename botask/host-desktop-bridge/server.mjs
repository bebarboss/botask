/**
 * BotAsk host-desktop-bridge — localhost-only MCP for this Windows desktop.
 * Bind 127.0.0.1 only. Ready on win32 when PowerShell automation loads.
 */
import http from "node:http";
import {
  clickAt,
  drag,
  isHostDesktopSupported,
  pressKey,
  scroll,
  takeScreenshot,
  typeText,
} from "./desktop.mjs";

const PORT = Number(process.env.HOST_DESKTOP_BRIDGE_PORT || 8788);
const HOST = "127.0.0.1";
const READY = isHostDesktopSupported();

const TOOLS = [
  {
    name: "host.screenshot",
    effect: "read",
    description: "Capture this Windows desktop (primary virtual screen).",
  },
  {
    name: "host.click",
    effect: "write",
    description: "Click at screen coordinates x,y (optional button: left|right).",
  },
  {
    name: "host.double_click",
    effect: "write",
    description: "Double-click at x,y.",
  },
  {
    name: "host.drag",
    effect: "write",
    description: "Drag from fromX,fromY to toX,toY.",
  },
  {
    name: "host.scroll",
    effect: "write",
    description: "Scroll at x,y by deltaY (positive = down).",
  },
  {
    name: "host.type",
    effect: "write",
    description: "Type text into the focused window.",
  },
  {
    name: "host.key",
    effect: "write",
    description: 'Press a key combo, e.g. "enter", "ctrl+c", "win+r".',
  },
];

function json(res, status, body) {
  const data = JSON.stringify(body);
  res.writeHead(status, {
    "content-type": "application/json; charset=utf-8",
    "access-control-allow-origin": "*",
    "access-control-allow-methods": "GET, POST, OPTIONS",
    "access-control-allow-headers": "content-type",
  });
  res.end(data);
}

function readBody(req) {
  return new Promise((resolve, reject) => {
    const chunks = [];
    req.on("data", (c) => chunks.push(c));
    req.on("end", () => {
      const raw = Buffer.concat(chunks).toString("utf8");
      if (!raw) {
        resolve({});
        return;
      }
      try {
        resolve(JSON.parse(raw));
      } catch (err) {
        reject(err);
      }
    });
    req.on("error", reject);
  });
}

async function invokeTool(name, input = {}) {
  if (!READY) {
    throw new Error("host-desktop-bridge only runs on Windows");
  }
  switch (name) {
    case "host.screenshot": {
      const { png, mimeType } = await takeScreenshot();
      return {
        ok: true,
        mimeType,
        base64: png.toString("base64"),
        bytes: png.length,
      };
    }
    case "host.click":
      return clickAt(input.x, input.y, {
        button: input.button === "right" ? "right" : "left",
        double: false,
      });
    case "host.double_click":
      return clickAt(input.x, input.y, {
        button: input.button === "right" ? "right" : "left",
        double: true,
      });
    case "host.drag":
      return drag(input.fromX, input.fromY, input.toX, input.toY);
    case "host.scroll":
      return scroll(input.x, input.y, input.deltaY);
    case "host.type":
      return typeText(input.text ?? input.value ?? "");
    case "host.key":
      return pressKey(input.key ?? input.combo ?? "");
    default:
      throw new Error(`Unknown tool: ${name}`);
  }
}

const server = http.createServer(async (req, res) => {
  const url = new URL(req.url || "/", `http://${req.headers.host || "127.0.0.1"}`);

  if (req.method === "OPTIONS") {
    res.writeHead(204, {
      "access-control-allow-origin": "*",
      "access-control-allow-methods": "GET, POST, OPTIONS",
      "access-control-allow-headers": "content-type",
    });
    res.end();
    return;
  }

  if (url.pathname === "/health") {
    json(res, 200, {
      ok: true,
      service: "host-desktop-bridge",
      mode: "host-desktop",
      ready: READY,
      platform: process.platform,
      mcpUrl: `http://${HOST}:${PORT}/mcp`,
    });
    return;
  }

  if (
    (url.pathname === "/mcp" || url.pathname === "/v1/tools") &&
    (req.method === "GET" || req.method === "HEAD")
  ) {
    json(res, 200, {
      ok: true,
      ready: READY,
      message: READY
        ? "Host desktop tools available. Call POST /tools/<name> with JSON body. Wire this URL under Connections → Your own MCP servers."
        : "Not ready: host-desktop-bridge requires Windows (win32).",
      tools: TOOLS,
    });
    return;
  }

  if (url.pathname === "/screenshot" && req.method === "GET") {
    if (!READY) {
      json(res, 503, { error: "not_ready", message: "Windows only" });
      return;
    }
    try {
      const { png, mimeType } = await takeScreenshot();
      res.writeHead(200, {
        "content-type": mimeType,
        "cache-control": "no-store",
        "access-control-allow-origin": "*",
      });
      res.end(png);
    } catch (err) {
      json(res, 500, {
        error: "screenshot_failed",
        message: err instanceof Error ? err.message : String(err),
      });
    }
    return;
  }

  const toolMatch = url.pathname.match(/^\/tools\/([^/]+)$/);
  if (toolMatch && req.method === "POST") {
    const name = decodeURIComponent(toolMatch[1]);
    try {
      const input = await readBody(req);
      const result = await invokeTool(name, input);
      json(res, 200, { ok: true, tool: name, result });
    } catch (err) {
      json(res, 400, {
        ok: false,
        tool: name,
        error: err instanceof Error ? err.message : String(err),
      });
    }
    return;
  }

  // Simple MCP-ish JSON-RPC tools/call for servers that POST to /mcp
  if (url.pathname === "/mcp" && req.method === "POST") {
    try {
      const body = await readBody(req);
      if (body?.method === "tools/list") {
        json(res, 200, {
          jsonrpc: "2.0",
          id: body.id ?? null,
          result: { tools: TOOLS.map((t) => ({ name: t.name, description: t.description })) },
        });
        return;
      }
      if (body?.method === "tools/call") {
        const name = body.params?.name;
        const args = body.params?.arguments ?? {};
        const result = await invokeTool(name, args);
        json(res, 200, {
          jsonrpc: "2.0",
          id: body.id ?? null,
          result: {
            content: [
              {
                type: "text",
                text: JSON.stringify(result),
              },
            ],
          },
        });
        return;
      }
      json(res, 200, {
        jsonrpc: "2.0",
        id: body?.id ?? null,
        error: { code: -32601, message: "Method not found" },
      });
    } catch (err) {
      json(res, 500, {
        jsonrpc: "2.0",
        id: null,
        error: {
          code: -32000,
          message: err instanceof Error ? err.message : String(err),
        },
      });
    }
    return;
  }

  json(res, 404, { error: "not_found" });
});

server.listen(PORT, HOST, () => {
  console.log(
    `[host-desktop-bridge] listening on http://${HOST}:${PORT} ready=${READY}`,
  );
});
