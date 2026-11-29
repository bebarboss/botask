import { Bot } from "../lib/api";

// Thai combining marks and leading vowels are skipped so "ผู้ช่วยหลัก" → "ผช".
const SKIP = /[ัิ-ฺ็-๎เ-ไะาำ\s\-_.]/;
const LATIN_VOWEL = /[aeiouyAEIOUY]/;

/** Two-letter initials: first letter + the next consonant ("Researcher" → "RS", "Dev" → "DV"). */
export function initials(name: string): string {
  const chars = Array.from(name.trim()).filter((c) => !SKIP.test(c));
  if (!chars.length) return "?";
  const first = chars[0];
  const rest = chars.slice(1);
  const second = rest.find((c) => !LATIN_VOWEL.test(c)) ?? rest[0] ?? "";
  return (first + second).toUpperCase();
}

export function Avatar({ bot, size = 28 }: { bot?: Pick<Bot, "name" | "color"> | null; size?: number }) {
  const color = bot?.color ?? "blue";
  return (
    <span className={`avatar ${color}`} style={{ width: size, height: size, fontSize: Math.max(10, Math.round(size * 0.42)) }} aria-hidden="true">
      {initials(bot?.name ?? "?")}
    </span>
  );
}

export function AvatarStack({ bots, size = 26 }: { bots: Bot[]; size?: number }) {
  return (
    <div className="row" style={{ gap: 0 }} aria-label={`สมาชิก ${bots.length} บอท`} role="img">
      {bots.map((b, i) => (
        <span key={b.id} style={{ marginLeft: i ? -8 : 0, borderRadius: "50%", border: "2px solid var(--bg)", display: "inline-flex" }}>
          <Avatar bot={b} size={size} />
        </span>
      ))}
    </div>
  );
}
