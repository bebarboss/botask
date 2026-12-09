import { Link } from "@tanstack/react-router";
import { useState } from "react";
import { RdpSessionDialog } from "@/components/computer/rdp-session-dialog";
import { IconDeviceDesktop } from "@/components/icons";
import {
  PageEmpty,
  PageRows,
  PageSection,
} from "@/components/layout/page-shell";
import { Button } from "@/components/ui/button";
import { Field, FieldDescription, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import {
  Item,
  ItemActions,
  ItemContent,
  ItemDescription,
  ItemTitle,
} from "@/components/ui/item";
import {
  type BotaskRdpTarget,
  listBotaskRdpTargets,
  saveBotaskRdpTargets,
} from "@/lib/botask-rdp";

const SCREEN_SIZES: BotaskRdpTarget["screenSize"][] = [
  "1280x800",
  "1440x900",
  "1920x1080",
];

/**
 * Settings → Computer → Windows computers (RDP). Shown only when `isBotaskRdpEnabled()`.
 * Saves host metadata locally; password stays a Vault secret name (never the secret itself).
 */
export function BotaskRdpSection() {
  const [targets, setTargets] = useState(listBotaskRdpTargets);
  const [name, setName] = useState("");
  const [address, setAddress] = useState("");
  const [username, setUsername] = useState("");
  const [vaultSecretName, setVaultSecretName] = useState("");
  const [screenSize, setScreenSize] =
    useState<BotaskRdpTarget["screenSize"]>("1280x800");
  const [session, setSession] = useState<BotaskRdpTarget | null>(null);

  function persist(next: BotaskRdpTarget[]) {
    saveBotaskRdpTargets(next);
    setTargets(next);
  }

  function add() {
    if (!name.trim() || !address.trim() || !username.trim()) return;
    const target: BotaskRdpTarget = {
      id: crypto.randomUUID(),
      name: name.trim(),
      address: address.trim(),
      username: username.trim(),
      vaultSecretName: vaultSecretName.trim() || `${name.trim()} login`,
      screenSize,
      askBeforeSession: true,
      endAfterMinutes: 30,
    };
    persist([...targets, target]);
    setName("");
    setAddress("");
    setUsername("");
    setVaultSecretName("");
  }

  function remove(id: string) {
    persist(targets.filter((t) => t.id !== id));
  }

  return (
    <PageSection
      description="Let a Bot sign in to a Windows PC over Remote Desktop. Nothing is installed on that PC. Passwords stay in Vault; the rdp-bridge MCP (when enabled) uses them."
      id="rdp"
      title="Windows computers (Remote Desktop)"
    >
      {targets.length === 0 ? (
        <PageEmpty icon={IconDeviceDesktop} title="No RDP computers yet">
          Add a PC or server below. Use a separate Windows account for the Bot.
          Windows Home cannot accept RDP — the PC needs Pro, Enterprise, or
          Server with Remote Desktop turned on.
        </PageEmpty>
      ) : (
        <PageRows>
          {targets.map((t) => (
            <Item key={t.id}>
              <ItemContent>
                <ItemTitle>{t.name}</ItemTitle>
                <ItemDescription>
                  {t.username} · {t.address} · {t.screenSize} · Vault:{" "}
                  {t.vaultSecretName}
                </ItemDescription>
              </ItemContent>
              <ItemActions>
                <Button
                  onClick={() => setSession(t)}
                  size="sm"
                  type="button"
                  variant="outline"
                >
                  Open session
                </Button>
                <Button
                  onClick={() => remove(t.id)}
                  size="sm"
                  type="button"
                  variant="outline"
                >
                  Remove
                </Button>
              </ItemActions>
            </Item>
          ))}
        </PageRows>
      )}

      <RdpSessionDialog
        onOpenChange={(open) => {
          if (!open) setSession(null);
        }}
        open={session !== null}
        target={session}
      />

      <PageRows className="mt-6">
        <Item>
          <ItemContent>
            <ItemTitle>Add a Windows computer (RDP)</ItemTitle>
            <ItemDescription>
              Smaller screens are faster for the model. Create the password in
              Vault first.
            </ItemDescription>
            <div className="mt-4 grid gap-4 sm:grid-cols-2">
              <Field>
                <FieldLabel htmlFor="botask-rdp-name">Name</FieldLabel>
                <Input
                  id="botask-rdp-name"
                  onChange={(e) => setName(e.target.value)}
                  value={name}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor="botask-rdp-host">Address</FieldLabel>
                <Input
                  className="font-mono text-sm"
                  id="botask-rdp-host"
                  onChange={(e) => setAddress(e.target.value)}
                  placeholder="192.168.1.40 or host:3389"
                  value={address}
                />
                <FieldDescription>
                  IP or host name. Port 3389 unless you add :port.
                </FieldDescription>
              </Field>
              <Field>
                <FieldLabel htmlFor="botask-rdp-user">
                  Windows user name
                </FieldLabel>
                <Input
                  id="botask-rdp-user"
                  onChange={(e) => setUsername(e.target.value)}
                  placeholder="office\bot-user"
                  value={username}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor="botask-rdp-vault">
                  Vault secret name
                </FieldLabel>
                <Input
                  id="botask-rdp-vault"
                  onChange={(e) => setVaultSecretName(e.target.value)}
                  placeholder="Office PC login"
                  value={vaultSecretName}
                />
                <FieldDescription>
                  Create the password in{" "}
                  <Link
                    className="text-primary underline"
                    to="/settings/vault"
                  >
                    Vault
                  </Link>
                  . Bots never see it in this form.
                </FieldDescription>
              </Field>
            </div>
            <Field className="mt-4">
              <FieldLabel>Screen size</FieldLabel>
              <div className="flex flex-wrap gap-2">
                {SCREEN_SIZES.map((size) => (
                  <Button
                    key={size}
                    onClick={() => setScreenSize(size)}
                    size="sm"
                    type="button"
                    variant={screenSize === size ? "default" : "outline"}
                  >
                    {size.replace("x", "×")}
                  </Button>
                ))}
              </div>
            </Field>
            <div className="mt-4 flex justify-end">
              <Button
                disabled={!name.trim() || !address.trim() || !username.trim()}
                onClick={add}
                type="button"
              >
                Add computer
              </Button>
            </div>
          </ItemContent>
        </Item>
      </PageRows>
    </PageSection>
  );
}
