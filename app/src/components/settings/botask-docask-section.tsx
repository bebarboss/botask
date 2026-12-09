import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback, useEffect, useState } from "react";
import { PageRows, PageSection } from "@/components/layout/page-shell";
import { Button } from "@/components/ui/button";
import {
  Item,
  ItemActions,
  ItemContent,
  ItemDescription,
  ItemTitle,
} from "@/components/ui/item";
import { addServerByUrlMutationOptions } from "@/lib/apps/mutations";
import { appsQueryOptions } from "@/lib/apps/queries";
import { useOpenAppPage } from "@/lib/connections/open-app-page";
import {
  DOCASK_APP_TITLE,
  DOCASK_MCP_DEFAULT_URL,
  DOCASK_MCP_DOCKER_URL,
  type DocaskHealth,
  type DocaskMcpReach,
  docaskMcpUrlForReach,
  docaskStatusLabel,
  fetchDocaskHealth,
  findDocaskApp,
  getDocaskMcpReach,
  setDocaskMcpReach,
} from "@/lib/botask-docask";
import { failureSaid } from "@/lib/load-failure";

/**
 * Settings → Computer → discover DocAsk on this PC and Connect as a knowledge MCP.
 * Probes localhost health; Connect uses loopback or host.docker.internal for Bot containers.
 */
export function BotaskDocaskSection() {
  const queryClient = useQueryClient();
  const apps = useQuery(appsQueryOptions());
  const connected = findDocaskApp(apps.data);
  const openApp = useOpenAppPage();
  const add = useMutation(addServerByUrlMutationOptions(queryClient));

  const [health, setHealth] = useState<DocaskHealth | null>(null);
  const [reach, setReach] = useState<DocaskMcpReach>(() => getDocaskMcpReach());
  const [copied, setCopied] = useState(false);
  const [connectError, setConnectError] = useState<{
    readonly message: string;
  } | null>(null);

  const connectUrl = docaskMcpUrlForReach(reach);

  const probe = useCallback(async (signal?: AbortSignal) => {
    const h = await fetchDocaskHealth(signal);
    if (!signal?.aborted) setHealth(h);
  }, []);

  useEffect(() => {
    const ac = new AbortController();
    void probe(ac.signal);
    const id = window.setInterval(() => void probe(ac.signal), 4000);
    return () => {
      ac.abort();
      window.clearInterval(id);
    };
  }, [probe]);

  function selectReach(next: DocaskMcpReach) {
    setDocaskMcpReach(next);
    setReach(next);
  }

  async function copyMcpUrl() {
    try {
      await navigator.clipboard.writeText(connectUrl);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 2000);
    } catch {
      setCopied(false);
    }
  }

  async function connect() {
    setConnectError(null);
    const outcome = await add.mutateAsync({
      title: DOCASK_APP_TITLE,
      url: connectUrl,
    });
    if (!outcome.added) {
      if (outcome.serverId) {
        await openApp.open(outcome.serverId, false);
        return;
      }
      setConnectError(outcome.error);
      return;
    }
    await openApp.open(outcome.server.id, false);
  }

  const status = docaskStatusLabel(health);
  const canConnect = Boolean(health?.ready) && !connected;
  const connecting = add.isPending || openApp.opening != null;

  return (
    <PageSection
      description="BotAsk ค้นหา DocAsk บนเครื่องนี้ให้อัตโนมัติ แล้วกดเชื่อมต่อเป็นคลังความรู้ของ Bot — DocAsk เก็บเอกสารและ Virtual Key; ถ้า Bot รันใน Docker ให้เลือก host gateway"
      id="docask-knowledge"
      title="DocAsk knowledge"
    >
      <PageRows>
        <Item
          className={
            connected || health?.ready ? "ring-2 ring-primary/40" : undefined
          }
        >
          <ItemContent>
            <ItemTitle>
              {connected
                ? "เชื่อมต่อ DocAsk แล้ว"
                : health?.ready
                  ? "พบ DocAsk บนเครื่องนี้"
                  : "ค้นหา DocAsk"}
            </ItemTitle>
            <ItemDescription>
              {connected
                ? "Bot สามารถใช้เครื่องมือความรู้ของ DocAsk ได้แล้ว (ให้สิทธิ์แอปนี้กับ Bot ที่ต้องการใต้ Connections)"
                : "เปิด DocAsk → ตั้งค่า › โปรแกรมอื่น แล้วเปิดสิทธิ์เข้าถึงความรู้ — BotAsk จะพบและให้กดเชื่อมต่อ"}
            </ItemDescription>
            <div className="mt-3 space-y-3 rounded-lg border border-border bg-muted/40 p-3 text-sm">
              <p className="text-muted-foreground text-xs">
                สถานะ: {status}
                {health?.error && !health.ok ? ` · ${health.error}` : ""}
              </p>

              <div className="space-y-2">
                <p className="text-xs font-medium">MCP URL สำหรับ Bot</p>
                <div className="flex flex-wrap gap-2">
                  <Button
                    onClick={() => selectReach("loopback")}
                    size="sm"
                    type="button"
                    variant={reach === "loopback" ? "default" : "outline"}
                  >
                    This PC (127.0.0.1)
                  </Button>
                  <Button
                    onClick={() => selectReach("docker")}
                    size="sm"
                    type="button"
                    variant={reach === "docker" ? "default" : "outline"}
                  >
                    Bot in Docker (host gateway)
                  </Button>
                </div>
                <p className="font-mono text-xs break-all text-muted-foreground">
                  {connectUrl}
                </p>
                {reach === "docker" ? (
                  <p className="text-muted-foreground text-xs">
                    ใช้เมื่อ Bot รันใน container — เทียบเท่า host-desktop-bridge (
                    {DOCASK_MCP_DOCKER_URL})
                  </p>
                ) : (
                  <p className="text-muted-foreground text-xs">
                    Health check ใช้ {DOCASK_MCP_DEFAULT_URL.replace("/mcp", "/health")}{" "}
                    บนเครื่องนี้เสมอ
                  </p>
                )}
              </div>

              {!health?.ok && !connected ? (
                <ol className="text-muted-foreground list-decimal space-y-1 pl-4 text-xs">
                  <li>เปิดโปรแกรม DocAsk บนเครื่องนี้</li>
                  <li>
                    ไปที่ ตั้งค่า › โปรแกรมอื่น → เปิด “อนุญาตให้โปรแกรมอื่นเข้าถึงความรู้”
                    (MCP ขึ้นเอง ไม่ต้องรัน docask-cli serve)
                  </li>
                  <li>กลับมาที่นี่แล้วกด Refresh — เมื่อพบแล้วกด เชื่อมต่อ</li>
                </ol>
              ) : null}
              {health?.ok && !health.ready && !connected ? (
                <p className="text-muted-foreground text-xs">
                  DocAsk ทำงานอยู่ แต่ยังปิดสิทธิ์โปรแกรมอื่น — เปิดใน DocAsk ›
                  ตั้งค่า › โปรแกรมอื่น แล้วกด Refresh
                </p>
              ) : null}
              {connectError ? (
                <p className="text-destructive text-xs">
                  {failureSaid(connectError)}
                </p>
              ) : null}
              {connected || health?.ready ? (
                <div className="space-y-1 border-t border-border pt-2">
                  <p className="text-xs font-medium">ลองถาม Bot หลังเชื่อม</p>
                  <ul className="text-muted-foreground list-disc space-y-1 pl-4 text-xs">
                    <li>มี DocAsk service อะไรบ้าง — ควรเรียก list_services</li>
                    <li>ค้น SOP / นโยบายเรื่อง … จาก DocAsk แล้วสรุปพร้อมอ้างอิง</li>
                    <li>
                      skill แนะนำ:{" "}
                      <code className="font-mono">botask/skills/docask-knowledge.md</code>
                    </li>
                  </ul>
                </div>
              ) : null}
            </div>
          </ItemContent>
          <ItemActions className="flex flex-col gap-2 sm:flex-row">
            {connected ? (
              <Button
                disabled={openApp.opening === connected.id}
                onClick={() => void openApp.open(connected.id, false)}
                size="sm"
                type="button"
                variant="default"
              >
                {openApp.opening === connected.id
                  ? "Opening…"
                  : "Open DocAsk app"}
              </Button>
            ) : (
              <Button
                disabled={!canConnect || connecting}
                onClick={() => void connect()}
                size="sm"
                type="button"
                variant="default"
              >
                {connecting ? "Connecting…" : "เชื่อมต่อ"}
              </Button>
            )}
            <Button
              onClick={() => void copyMcpUrl()}
              size="sm"
              type="button"
              variant="outline"
            >
              {copied ? "Copied" : "Copy MCP URL"}
            </Button>
            <Button
              disabled={health === null && !connected}
              onClick={() => void probe()}
              size="sm"
              type="button"
              variant="outline"
            >
              Refresh
            </Button>
          </ItemActions>
        </Item>
      </PageRows>
    </PageSection>
  );
}
