/**
 * BotAsk Desktop names itself in the installer: publisher and copyright come from
 * `tauri.conf.json` (SPEC phase 5). Signing overlays must keep the same identity.
 *
 * Plain file reads only, so it runs on any runner.
 */
import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

const tauri = join(import.meta.dir, "..", "src-tauri");
const readJson = (file: string) =>
  JSON.parse(readFileSync(join(tauri, file), "utf8"));

type Json = Record<string, unknown>;
type Config = {
  identifier: string;
  productName?: string;
  bundle: { publisher?: string; copyright?: string };
};

/** RFC 7396 merge, as `tauri build --config` lays an overlay on tauri.conf.json. */
function merge(base: unknown, patch: unknown): unknown {
  if (typeof patch !== "object" || patch === null || Array.isArray(patch))
    return patch;
  const out: Json =
    typeof base === "object" && base !== null && !Array.isArray(base)
      ? { ...(base as Json) }
      : {};
  for (const [key, value] of Object.entries(patch as Json)) {
    if (value === null) delete out[key];
    else out[key] = merge(out[key], value);
  }
  return out;
}

/** What Tauri writes as the publisher: `bundle.publisher`, else the identifier's second segment. */
const publisherOf = (config: Config) =>
  config.bundle.publisher ??
  config.identifier.split(".")[1] ??
  config.identifier;

const base = readJson("tauri.conf.json");
const builds: Record<string, Config> = {
  "desktop CI": base,
  "Windows signing": merge(
    base,
    readJson("tauri.windows-signing.conf.json"),
  ) as Config,
  "Mac signing": merge(
    base,
    readJson("tauri.macos-signing.conf.json"),
  ) as Config,
};

for (const [build, config] of Object.entries(builds)) {
  test(`the ${build} build names BotAsk as the publisher`, () => {
    expect(publisherOf(config)).toBe("BotAsk");
  });

  test(`the ${build} build's copyright reads BotAsk`, () => {
    expect(config.bundle.copyright).toBe("BotAsk (fork of OpenBot)");
  });

  test(`the ${build} build keeps the BotAsk identifier`, () => {
    expect(config.identifier).toBe("app.botask.desktop");
    expect(config.productName ?? base.productName).toBe("BotAsk");
  });
}
