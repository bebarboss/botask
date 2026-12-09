import { useQuery } from "@tanstack/react-query";
import { buttonVariants } from "@/components/ui/button";
import { PROVIDERS_ADDRESS } from "@/lib/ai-connection/paths";
import { currentUserQueryOptions } from "@/lib/auth/queries";
import { isOrganizationAdmin } from "@/lib/auth/roles";
import { IS_BOTASK } from "@/lib/botask";
import { cn } from "@/lib/utils";
import { queryClient } from "@/query-client";

/**
 * What the server says when a Bot has no model key to answer with, word for word (the server's
 * `NO_AI_CONNECTION`). An organization that brings its own key, as every one on OpenBot Cloud does,
 * reads it on its first message.
 */
/** Exact server wording — used to match run failures. Do not rebrand this string. */
export const NO_AI_CONNECTION =
  "This organization doesn't have an AI connection yet. An admin can add a model key in Admin, under Vault.";

/** What BotAsk shows instead of the vault/admin sentence. */
export const NO_AI_CONNECTION_SHOWN = IS_BOTASK
  ? "BotAsk doesn't have an AI connected yet. Connect Claude or another provider in Settings → AI providers."
  : NO_AI_CONNECTION;

/**
 * What the server says on OpenBot Cloud when a run has no AI, word for word: the person has none of
 * their own and their organization has none for everyone. Anybody can fix it, by connecting theirs.
 */
export const NO_PERSONAL_AI_CONNECTION =
  "Connect your AI to use Bots. An admin can also set one up for everyone in your organization.";

/** Where a person connects their own AI: onboarding's Connect your AI step. */
export const CONNECT_YOUR_AI_PATH = "/onboarding?step=ai";

/** Where an admin adds the key: a new credential in Admin, under Vault. */
export const ADD_MODEL_KEY_PATH = "/admin/credentials/new";

/**
 * Add a model key, beside the sentence that says there is none: where the admin already is when
 * they find out. Only for an admin of the organization; a member reads the sentence, which tells
 * them who to ask. Named query client, as everything drawn inside a conversation.
 *
 * On OpenBot Cloud the sentence is the person's own to fix, so everybody gets Connect your AI,
 * which opens the step onboarding has for it. A whole page load, so the step reads the person's AI
 * connection afresh.
 */
export function AddModelKeyLink({ reason }: { reason: string }) {
  const me = useQuery(
    { ...currentUserQueryOptions(), enabled: reason === NO_AI_CONNECTION },
    queryClient,
  ).data;
  if (reason === NO_PERSONAL_AI_CONNECTION)
    return (
      <a
        className={cn(buttonVariants({ size: "sm", variant: "outline" }))}
        href={CONNECT_YOUR_AI_PATH}
      >
        Connect your AI
      </a>
    );
  if (reason !== NO_AI_CONNECTION || !isOrganizationAdmin(me?.role))
    return null;
  if (IS_BOTASK)
    return (
      <a
        className={cn(buttonVariants({ size: "sm", variant: "outline" }))}
        href={PROVIDERS_ADDRESS}
      >
        Connect AI
      </a>
    );
  return (
    <a
      className={cn(buttonVariants({ size: "sm", variant: "outline" }))}
      href={ADD_MODEL_KEY_PATH}
    >
      Add a model key
    </a>
  );
}
