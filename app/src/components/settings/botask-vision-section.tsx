import { useEffect, useState } from "react";
import { IconAlertTriangle, IconCircleCheck, IconFile } from "@/components/icons";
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
  Item,
  ItemActions,
  ItemContent,
  ItemDescription,
  ItemMedia,
  ItemTitle,
} from "@/components/ui/item";
import { Separator } from "@/components/ui/separator";
import {
  getPrimaryReadsImages,
  getVisionReader,
  ollamaHasModel,
  ollamaPullModel,
  setPrimaryReadsImages,
  setVisionReader,
  VISION_READER_MODELS,
  type VisionReaderId,
} from "@/lib/botask-vision";

/**
 * Settings → Model capability rows + “can't read images” dialog (SettingsVision.dc.html).
 * Wired under a ready connection when BotAsk is on.
 */
export function BotaskVisionSection({
  modelName,
}: {
  /** Primary model id if known (e.g. connection's Bots-use model). */
  modelName?: string;
}) {
  const [readsImages, setReadsImages] = useState<boolean | null>(
    getPrimaryReadsImages,
  );
  const [reader, setReader] = useState<VisionReaderId | null>(getVisionReader);
  const [open, setOpen] = useState(false);
  const [picked, setPicked] = useState<VisionReaderId>("gemma3:4b");
  const [step, setStep] = useState<"choose" | "downloading" | "done">("choose");
  const [progress, setProgress] = useState({ completed: 0, total: 0 });
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    // Heuristic: Ollama models with "vl" / "vision" / gemma3 vision tags; else assume no until probed.
    if (readsImages !== null) return;
    const name = (modelName ?? "").toLowerCase();
    if (!name) return;
    if (
      name.includes("vl") ||
      name.includes("vision") ||
      name.includes("gpt-4o") ||
      name.includes("claude-3") ||
      name.includes("gemini")
    ) {
      setReadsImages(true);
      setPrimaryReadsImages(true);
      return;
    }
    if (name.includes("qwen3") || name.includes("llama") || name.includes("botask-qwen")) {
      setReadsImages(false);
      setPrimaryReadsImages(false);
    }
  }, [modelName, readsImages]);

  async function startDownload() {
    setError(null);
    setStep("downloading");
    try {
      const already = await ollamaHasModel(picked);
      if (!already) {
        await ollamaPullModel(picked, (p) =>
          setProgress({ completed: p.completed, total: p.total }),
        );
      }
      setVisionReader(picked);
      setReader(picked);
      setStep("done");
    } catch (e) {
      setError(
        e instanceof Error
          ? e.message
          : "Couldn't download. Is Ollama running on this PC?",
      );
      setStep("choose");
    }
  }

  const pct =
    progress.total > 0
      ? Math.min(100, Math.round((100 * progress.completed) / progress.total))
      : 0;

  return (
    <>
      <Separator />
      <Item size="sm">
        <ItemMedia variant="icon">
          {readsImages === false ? (
            <IconAlertTriangle className="text-warning" />
          ) : (
            <IconCircleCheck className="text-success" />
          )}
        </ItemMedia>
        <ItemContent>
          <ItemTitle>Reading images</ItemTitle>
          <ItemDescription>
            {readsImages === true
              ? "Supported"
              : readsImages === false
                ? "This model can’t read images. Screenshots and photos you send would be ignored."
                : "Not checked yet"}
          </ItemDescription>
        </ItemContent>
        <ItemActions>
          <span className="text-sm text-muted-foreground">
            {readsImages === true ? "Yes" : readsImages === false ? "No" : "—"}
          </span>
          {readsImages === false ? (
            <Button
              onClick={() => {
                setStep("choose");
                setOpen(true);
              }}
              size="sm"
              type="button"
              variant="outline"
            >
              Fix this
            </Button>
          ) : null}
        </ItemActions>
      </Item>
      <Separator />
      <Item size="sm">
        <ItemMedia variant="icon">
          <IconFile />
        </ItemMedia>
        <ItemContent>
          <ItemTitle>Image reader</ItemTitle>
          <ItemDescription>
            {reader ? reader : "None yet"}
          </ItemDescription>
        </ItemContent>
        <ItemActions>
          <Button
            onClick={() => {
              setStep("choose");
              setOpen(true);
            }}
            size="sm"
            type="button"
            variant="outline"
          >
            Choose
          </Button>
        </ItemActions>
      </Item>

      <Dialog
        onOpenChange={(next) => {
          if (!next && step === "downloading") return;
          setOpen(next);
        }}
        open={open}
      >
        <DialogContent className="max-w-lg">
          <DialogHeader>
            <DialogTitle>This model can’t read images</DialogTitle>
            <DialogDescription>
              Add a small free image reader that runs on this PC with Ollama.
              When a message has a picture, it describes the picture for your
              Bots. Pictures never leave this PC.
            </DialogDescription>
          </DialogHeader>
          <DialogBody className="flex flex-col gap-3">
            {step === "choose" ? (
              <>
                {VISION_READER_MODELS.map((m) => (
                  <button
                    aria-pressed={picked === m.id}
                    className={`rounded-lg border p-3 text-left ${
                      picked === m.id
                        ? "border-primary"
                        : "border-border"
                    }`}
                    key={m.id}
                    onClick={() => setPicked(m.id)}
                    type="button"
                  >
                    <div className="flex justify-between gap-2 font-medium font-mono text-sm">
                      <span>{m.id}</span>
                      <span className="font-sans text-muted-foreground text-xs">
                        {m.size}
                      </span>
                    </div>
                    <p className="mt-1 text-muted-foreground text-sm">
                      {m.blurb}
                    </p>
                  </button>
                ))}
                {error ? (
                  <p className="text-destructive text-sm" role="alert">
                    {error}
                  </p>
                ) : null}
              </>
            ) : null}
            {step === "downloading" ? (
              <div className="flex flex-col gap-2">
                <div className="flex justify-between text-sm">
                  <span>Downloading {picked}</span>
                  <span className="text-muted-foreground">{pct}%</span>
                </div>
                <div className="h-2 overflow-hidden rounded bg-muted">
                  <div
                    className="h-full bg-primary transition-[width]"
                    style={{ width: `${pct}%` }}
                  />
                </div>
                <p className="text-muted-foreground text-xs">
                  You can leave this open. The download keeps going.
                </p>
              </div>
            ) : null}
            {step === "done" ? (
              <p className="text-sm text-success" role="status">
                Ready. {picked} will read pictures for your Bots. Set
                BOTASK_VISION_FALLBACK=1 on the agent so descriptions are used.
              </p>
            ) : null}
          </DialogBody>
          <DialogFooter>
            {step === "choose" ? (
              <>
                <Button
                  onClick={() => setOpen(false)}
                  type="button"
                  variant="outline"
                >
                  Not now
                </Button>
                <Button onClick={() => void startDownload()} type="button">
                  Download and use
                </Button>
              </>
            ) : null}
            {step === "downloading" ? (
              <Button
                onClick={() => setOpen(false)}
                type="button"
                variant="outline"
              >
                Run in background
              </Button>
            ) : null}
            {step === "done" ? (
              <Button onClick={() => setOpen(false)} type="button">
                Done
              </Button>
            ) : null}
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  );
}
