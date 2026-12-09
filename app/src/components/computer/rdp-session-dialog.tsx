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
import type { BotaskRdpTarget } from "@/lib/botask-rdp";

/**
 * RdpSession.dc.html shell — live Guacamole view lands when `rdp-bridge` is up.
 * Until then, show target metadata and how to enable the bridge.
 */
export function RdpSessionDialog({
  open,
  onOpenChange,
  target,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  target: BotaskRdpTarget | null;
}) {
  return (
    <Dialog onOpenChange={onOpenChange} open={open}>
      <DialogContent className="max-w-2xl">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <IconDeviceDesktop className="size-5" />
            {target?.name ?? "Remote Desktop"}
          </DialogTitle>
          <DialogDescription>
            {target
              ? `${target.username} · ${target.address} · ${target.screenSize}`
              : "No computer selected."}
          </DialogDescription>
        </DialogHeader>
        <DialogBody>
          <div className="flex min-h-48 flex-col items-center justify-center gap-3 rounded-xl border border-dashed border-border bg-muted/40 p-6 text-center">
            <p className="text-sm text-muted-foreground">
              Live screen needs the <code className="font-mono text-xs">rdp-bridge</code>{" "}
              MCP container (Guacamole). Add it under Connections → Your own MCP
              servers after starting the bridge.
            </p>
            {target ? (
              <p className="text-muted-foreground text-xs">
                Password stays in Vault as “{target.vaultSecretName}”. Never sent
                to the model.
              </p>
            ) : null}
          </div>
        </DialogBody>
        <DialogFooter>
          <Button onClick={() => onOpenChange(false)} type="button" variant="outline">
            Close
          </Button>
          <Button disabled type="button">
            Take over
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
