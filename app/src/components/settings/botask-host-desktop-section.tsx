import { useCallback, useEffect, useState } from "react";
import { HostDesktopSessionDialog } from "@/components/computer/host-desktop-session-dialog";
import { IconDeviceDesktop } from "@/components/icons";
import { PageRows, PageSection } from "@/components/layout/page-shell";
import { Button } from "@/components/ui/button";
import {
  Item,
  ItemActions,
  ItemContent,
  ItemDescription,
  ItemTitle,
} from "@/components/ui/item";
import {
  type BotaskComputerMode,
  HOST_DESKTOP_MCP_URL,
  type HostDesktopHealth,
  fetchHostDesktopHealth,
  getBotaskComputerMode,
  setBotaskComputerMode,
} from "@/lib/botask-host-desktop";

/**
 * Settings → Computer → choose isolated Bot computer vs this Windows PC.
 * Shown only when `isBotaskHostDesktopEnabled()`.
 */
export function BotaskHostDesktopSection() {
  const [mode, setMode] = useState<BotaskComputerMode>(() =>
    getBotaskComputerMode(),
  );
  const [health, setHealth] = useState<HostDesktopHealth | null>(null);
  const [copied, setCopied] = useState(false);
  const [sessionOpen, setSessionOpen] = useState(false);

  const selectMode = useCallback((next: BotaskComputerMode) => {
    setBotaskComputerMode(next);
    setMode(next);
  }, []);

  const probe = useCallback(async (signal?: AbortSignal) => {
    const h = await fetchHostDesktopHealth(signal);
    setHealth(h);
  }, []);

  useEffect(() => {
    if (mode !== "host") return;
    const ac = new AbortController();
    void probe(ac.signal);
    const id = window.setInterval(() => void probe(ac.signal), 5000);
    return () => {
      ac.abort();
      window.clearInterval(id);
    };
  }, [mode, probe]);

  async function copyMcpUrl() {
    try {
      await navigator.clipboard.writeText(HOST_DESKTOP_MCP_URL);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 2000);
    } catch {
      setCopied(false);
    }
  }

  const bridgeLabel = !health
    ? "Checking…"
    : health.ready
      ? "Bridge ready"
      : health.ok
        ? "Bridge up but not ready"
        : "Bridge not running";

  return (
    <PageSection
      description="Bots still run in their own Linux computer. This optional mode adds a localhost MCP so a Bot can see and control this Windows desktop."
      id="host-desktop"
      title="Where Bots control the screen"
    >
      <PageRows>
        <Item
          className={
            mode === "isolated" ? "ring-2 ring-primary/40" : undefined
          }
        >
          <ItemContent>
            <ItemTitle className="flex items-center gap-2">
              <IconDeviceDesktop className="size-4" />
              Isolated Bot computer (recommended)
            </ItemTitle>
            <ItemDescription>
              Bots work in a separate Linux computer (Podman). They never touch
              this PC’s desktop unless you share a folder.
            </ItemDescription>
          </ItemContent>
          <ItemActions>
            <Button
              onClick={() => selectMode("isolated")}
              size="sm"
              type="button"
              variant={mode === "isolated" ? "default" : "outline"}
            >
              {mode === "isolated" ? "Selected" : "Use this"}
            </Button>
          </ItemActions>
        </Item>

        <Item
          className={mode === "host" ? "ring-2 ring-primary/40" : undefined}
        >
          <ItemContent>
            <ItemTitle>This Windows PC</ItemTitle>
            <ItemDescription>
              The Bot can see your screen, click, and type — including into
              password fields if you allow the tool. Listen only on localhost.
              Keep the isolated computer as the default unless you need this.
            </ItemDescription>
            {mode === "host" ? (
              <div className="mt-3 space-y-3 rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 text-sm text-amber-950 dark:text-amber-100">
                <p>
                  Warning: anything visible on this desktop can be captured.
                  Stop the bridge when you are done. Do not use on a shared or
                  work PC without permission.
                </p>
                <p className="text-muted-foreground text-xs">
                  Status: {bridgeLabel}
                  {health?.error ? ` · ${health.error}` : ""}
                </p>
                <p className="font-mono text-xs break-all">
                  MCP URL: {HOST_DESKTOP_MCP_URL}
                </p>
                <p className="text-muted-foreground text-xs">
                  Add that URL under Connections → Your own MCP servers, then
                  start the bridge:{" "}
                  <code className="font-mono">
                    cd botask/host-desktop-bridge && bun run start
                  </code>
                </p>
              </div>
            ) : null}
          </ItemContent>
          <ItemActions className="flex flex-col gap-2 sm:flex-row">
            <Button
              onClick={() => selectMode("host")}
              size="sm"
              type="button"
              variant={mode === "host" ? "default" : "outline"}
            >
              {mode === "host" ? "Selected" : "Use this"}
            </Button>
            {mode === "host" ? (
              <>
                <Button
                  onClick={() => void copyMcpUrl()}
                  size="sm"
                  type="button"
                  variant="outline"
                >
                  {copied ? "Copied" : "Copy MCP URL"}
                </Button>
                <Button
                  onClick={() => setSessionOpen(true)}
                  size="sm"
                  type="button"
                  variant="outline"
                >
                  Open session
                </Button>
                <Button
                  onClick={() => void probe()}
                  size="sm"
                  type="button"
                  variant="outline"
                >
                  Check bridge
                </Button>
              </>
            ) : null}
          </ItemActions>
        </Item>
      </PageRows>

      <HostDesktopSessionDialog
        onOpenChange={setSessionOpen}
        open={sessionOpen}
      />
    </PageSection>
  );
}
