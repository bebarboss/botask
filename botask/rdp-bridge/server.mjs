/**
 * BotAsk rdp-bridge scaffold — health + MCP tool catalogue stub.
 * FreeRDP / guacd and real tool handlers land in a later pass (SPEC phase 6).
 */
import http from "node:http";

const PORT = Number(process.env.RDP_BRIDGE_PORT || 8787);

const TOOLS = [
  { name: "rdp.connect", effect: "write", description: "Open an RDP session to a named computer." },
  { name: "rdp.disconnect", effect: "write", description: "End the current RDP session." },
  { name: "rdp.screenshot", effect: "read", description: "Capture the remote screen." },
  { name: "rdp.click", effect: "write", description: "Click at x,y." },
  { name: "rdp.double_click", effect: "write", description: "Double-click at x,y." },
  { name: "rdp.drag", effect: "write", description: "Drag from one point to another." },
  { name: "rdp.scroll", effect: "write", description: "Scroll the remote screen." },
  { name: "rdp.type", effect: "write", description: "Type text." },
  { name: "rdp.key", effect: "write", description: "Press a key combo." },
];

const server = http.createServer(async (req, res) => {
  const url = new URL(req.url || "/", `http://${req.headers.host || "localhost"}`);

  if (url.pathname === "/health") {
    res.writeHead(200, { "content-type": "application/json" });
    res.end(JSON.stringify({ ok: true, service: "rdp-bridge", ready: false }));
    return;
  }

  if (url.pathname === "/mcp" || url.pathname === "/v1/tools") {
    res.writeHead(200, { "content-type": "application/json" });
    res.end(
      JSON.stringify({
        ok: true,
        ready: false,
        message:
          "Scaffold only. Wire FreeRDP/guacd before enabling for Bots. Passwords must come from Vault by secret name.",
        tools: TOOLS,
      }),
    );
    return;
  }

  res.writeHead(404, { "content-type": "application/json" });
  res.end(JSON.stringify({ error: "not_found" }));
});

server.listen(PORT, "0.0.0.0", () => {
  console.log(`[rdp-bridge] listening on :${PORT} (scaffold)`);
});
