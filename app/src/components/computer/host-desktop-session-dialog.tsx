import { useEffect, useState } from "react";
import { IconDeviceDesktop } from "@/components/icons";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  HOST_DESKTOP_SCREENSHOT_URL,
  fetchHostDesktopHealth,
} from "@/lib/botask-host-desktop";

/**
 * Live view of this Windows PC via host-desktop-bridge screenshots.
 * Refresh pulls a new PNG from localhost; stream can land later if needed.
 */
export function HostDesktopSessionDialog({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const [src, setSrc] = useState<string | null>(null);
  const [status, setStatus] = useState<string>("Checking bridge…");
  const [busy, setBusy] = useState(false);

  async function refresh() {
    setBusy(true);
    try {
      const health = await fetchHostDesktopHealth();
      if (!health.ok || !health.ready) {
        setSrc(null);
        setStatus(
          health.error
            ? `Bridge not reachable (${health.error}). Start botask/host-desktop-bridge.`
            : "Bridge responded but is not ready (Windows only).",
        );
        return;
      }
      const res = await fetch(HOST_DESKTOP_SCREENSHOT_URL, {
        cache: "no-store",
      });
      if (!res.ok) {
        setSrc(null);
        setStatus(`Screenshot failed (HTTP ${res.status}).`);
        return;
      }
      const blob = await res.blob();
      setSrc((prev) => {
        if (prev) URL.revokeObjectURL(prev);
        return URL.createObjectURL(blob);
      });
      setStatus("Live from this PC · refresh for a new frame");
    } catch (err) {
      setSrc(null);
      setStatus(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }

  useEffect(() => {
    if (!open) return;
    void refresh();
    return () => {
      setSrc((prev) => {
        if (prev) URL.revokeObjectURL(prev);
        return null;
      });
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps -- refresh on open only
  }, [open]);

  return (
    <Dialog onOpenChange={onOpenChange} open={open}>
      <DialogContent className="max-w-3xl">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <IconDeviceDesktop className="size-5" />
            This Windows PC
          </DialogTitle>
          <DialogDescription>{status}</DialogDescription>
        </DialogHeader>
        <DialogBody>
          <div className="overflow-hidden rounded-xl border border-border bg-muted/40">
            {src ? (
              <img
                alt="This Windows desktop"
                className="max-h-[60vh] w-full object-contain"
                src={src}
              />
            ) : (
              <div className="flex min-h-48 flex-col items-center justify-center gap-3 p-6 text-center">
                <p className="text-sm text-muted-foreground">
                  Start{" "}
                  <code className="font-mono text-xs">
                    botask/host-desktop-bridge
                  </code>{" "}
                  on this PC, then refresh. The Bot uses the same bridge over
                  MCP after you add it under Connections.
                </p>
              </div>
            )}
          </div>
        </DialogBody>
        <DialogFooter>
          <Button
            disabled={busy}
            onClick={() => void refresh()}
            type="button"
            variant="outline"
          >
            {busy ? "Refreshing…" : "Refresh"}
          </Button>
          <Button onClick={() => onOpenChange(false)} type="button">
            Close
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
