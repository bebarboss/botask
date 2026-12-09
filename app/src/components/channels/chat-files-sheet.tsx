import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import {
  IconCopy,
  IconDownload,
  IconFile,
  IconFolder,
} from "@/components/icons";
import { Button } from "@/components/ui/button";
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet";
import {
  listComputerFiles,
  readComputerFile,
} from "@/lib/api/generated/computers/computers";
import type { ComputerFileEntry } from "@/lib/api/generated/model";
import { idempotencyKey, organizationId } from "@/lib/api/request";
import { cn } from "@/lib/utils";

/**
 * BotAsk ChatFiles.dc.html — right sheet over chat with workspace file list,
 * preview path, download / copy. Uses listComputerFiles (no new API).
 */
export function ChatFilesSheet({
  open,
  onOpenChange,
  botId,
  botName,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  botId: string | undefined;
  botName?: string;
}) {
  const [selected, setSelected] = useState<ComputerFileEntry | null>(null);
  const [path, setPath] = useState<string | undefined>(undefined);
  const [copied, setCopied] = useState(false);

  const files = useQuery({
    queryKey: ["botask-chat-files", botId, path],
    enabled: open && Boolean(botId),
    queryFn: async ({ signal }) => {
      if (!botId) return { entries: [] as ComputerFileEntry[] };
      return listComputerFiles(
        organizationId(),
        botId,
        path ? { path } : {},
        { "Idempotency-Key": idempotencyKey() },
        { signal, fallback: "Couldn't list workspace files." },
      );
    },
  });

  const workspacePath = path
    ? `/workspace/${path.replace(/^\//, "")}`
    : botName
      ? `/workspace/${slugify(botName)}`
      : "/workspace";

  async function copyPath() {
    const full = selected
      ? `${workspacePath.replace(/\/$/, "")}/${selected.path.split("/").pop()}`
      : workspacePath;
    try {
      await navigator.clipboard.writeText(full);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      /* ignore */
    }
  }

  async function downloadSelected() {
    if (!botId || !selected || selected.kind === "folder") return;
    try {
      const result = await readComputerFile(
        organizationId(),
        botId,
        { path: selected.path },
        { "Idempotency-Key": idempotencyKey() },
        { fallback: "Couldn't read that file." },
      );
      const text = result.text ?? "";
      const blob = new Blob([text], { type: "application/octet-stream" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = selected.path.split("/").pop() ?? "file";
      a.click();
      URL.revokeObjectURL(url);
    } catch {
      /* ignore */
    }
  }

  return (
    <Sheet onOpenChange={onOpenChange} open={open}>
      <SheetContent
        className="flex w-full flex-col gap-0 sm:max-w-md"
        side="right"
        variant="inset"
      >
        <SheetHeader className="border-b border-border px-4 py-3 text-left">
          <SheetTitle>Files</SheetTitle>
          <SheetDescription>
            Files in this conversation’s Bot workspace.
          </SheetDescription>
        </SheetHeader>

        <div className="min-h-0 flex-1 overflow-y-auto px-2 py-2">
          {!botId ? (
            <p className="px-2 py-4 text-muted-foreground text-sm">
              No Bot in this conversation yet.
            </p>
          ) : files.isPending ? (
            <p className="px-2 py-4 text-muted-foreground text-sm">
              Loading…
            </p>
          ) : files.isError ? (
            <p className="px-2 py-4 text-destructive text-sm" role="alert">
              Couldn’t load files. The Bot’s computer may be offline.
            </p>
          ) : (files.data?.entries.length ?? 0) === 0 ? (
            <p className="px-2 py-4 text-muted-foreground text-sm">
              No files in the workspace yet.
            </p>
          ) : (
            <ul className="flex flex-col gap-0.5">
              {path ? (
                <li>
                  <button
                    className="flex w-full items-center gap-2 rounded-lg px-2 py-2 text-left text-sm hover:bg-muted"
                    onClick={() => {
                      setPath(undefined);
                      setSelected(null);
                    }}
                    type="button"
                  >
                    <IconFolder className="size-4 text-muted-foreground" />
                    ..
                  </button>
                </li>
              ) : null}
              {files.data?.entries.map((entry) => (
                <li key={entry.path}>
                  <button
                    aria-pressed={selected?.path === entry.path}
                    className={cn(
                      "flex w-full items-center gap-2 rounded-lg px-2 py-2 text-left text-sm hover:bg-muted",
                      selected?.path === entry.path && "bg-muted",
                    )}
                    onClick={() => {
                      if (entry.kind === "folder") {
                        setPath(entry.path);
                        setSelected(null);
                      } else {
                        setSelected(entry);
                      }
                    }}
                    type="button"
                  >
                    {entry.kind === "folder" ? (
                      <IconFolder className="size-4 shrink-0 text-primary" />
                    ) : (
                      <IconFile className="size-4 shrink-0 text-muted-foreground" />
                    )}
                    <span className="min-w-0 flex-1 truncate font-medium">
                      {entry.path.split("/").pop() ?? entry.path}
                    </span>
                    {entry.bytes != null ? (
                      <span className="shrink-0 text-muted-foreground text-xs">
                        {formatBytes(entry.bytes)}
                      </span>
                    ) : null}
                  </button>
                </li>
              ))}
            </ul>
          )}
        </div>

        <div className="flex flex-col gap-2 border-t border-border px-4 py-3">
          {selected && selected.kind !== "folder" ? (
            <div className="flex gap-2">
              <Button
                className="flex-1"
                onClick={() => void downloadSelected()}
                size="sm"
                type="button"
                variant="outline"
              >
                <IconDownload />
                Download
              </Button>
              <Button
                onClick={() => void copyPath()}
                size="sm"
                type="button"
                variant="outline"
              >
                <IconCopy />
                {copied ? "Copied" : "Copy path"}
              </Button>
            </div>
          ) : (
            <Button
              onClick={() => void copyPath()}
              size="sm"
              type="button"
              variant="outline"
            >
              <IconCopy />
              {copied ? "Copied" : "Copy workspace path"}
            </Button>
          )}
          <p className="flex items-center gap-1.5 font-mono text-muted-foreground text-xs">
            <IconFolder className="size-3.5 shrink-0" />
            <span className="truncate">
              {selected && selected.kind !== "folder"
                ? `${workspacePath.replace(/\/$/, "")}/${selected.path.split("/").pop()}`
                : workspacePath}
            </span>
          </p>
        </div>
      </SheetContent>
    </Sheet>
  );
}

function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}

function slugify(name: string): string {
  return name
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-|-$/g, "");
}
