import { appConfig } from "@/lib/generated/application-config";
import { botask } from "./botask";
import { opendots } from "./opendots";
import { openduet } from "./openduet";
import { openfuse } from "./openfuse";
import { useSkinId } from "./store";
import type { Skin, SkinId } from "./types";

/*
 * Upstream OpenBot look (selectable in Settings). BotAsk is the product default (`botask` skin);
 * this entry stays named OpenBot so people can switch back.
 */
const openbot: Skin = {
  id: "openbot",
  name: "OpenBot",
  description: "OpenBot's standard look, with your conversations in a sidebar.",
  botLook: "orb",
};

/** Keyed by every id in `SKIN_IDS`, so a skin cannot be listed without being registered. */
export const SKINS: Record<SkinId, Skin> = {
  openbot,
  botask: {
    ...botask,
    name: appConfig.brand.productName,
  },
  openduet,
  opendots,
  openfuse,
};

export function useActiveSkin(): Skin {
  return SKINS[useSkinId()];
}
