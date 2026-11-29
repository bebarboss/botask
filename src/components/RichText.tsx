import { Fragment, ReactNode } from "react";
import { Bot } from "../lib/api";

/** Tiny, safe text renderer: ``` blocks, `code`, **bold**, # headings, - lists, | tables |,
 *  backslash escapes, @mentions in bot colours.
 *  No HTML is ever injected. */
export function RichText({ text, bots = [] }: { text: string; bots?: Bot[] }) {
  const parts = text.split(/```/);
  return (
    <div className="msg-text">
      {parts.map((p, i) =>
        i % 2 === 1 ? (
          <pre key={i} className="tree" style={{ minHeight: 0, margin: "6px 0", whiteSpace: "pre", overflowX: "auto" }}>
            {p.replace(/^[a-zA-Z0-9_-]*\n/, "")}
          </pre>
        ) : (
          <Fragment key={i}>{renderLines(p, bots)}</Fragment>
        ),
      )}
    </div>
  );
}

/** Markdown backslash escapes (`\<` → `<`, `\|` → `|` …) shown as the plain character. */
function unescape(s: string): string {
  return s.replace(/\\([\\`*_{}[\]()#+\-.!<>|~])/g, "$1");
}

const isRow = (l: string) => /^\s*\|.*\|\s*$/.test(l);
const isSep = (l: string) => /^\s*\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?\s*$/.test(l);

/** Split a table row on unescaped pipes. */
function cells(l: string): string[] {
  const t = l.trim().replace(/^\|/, "").replace(/\|$/, "");
  return t.split(/(?<!\\)\|/).map((c) => unescape(c.trim()));
}

function renderLines(s: string, bots: Bot[]): ReactNode[] {
  const lines = s.split("\n");
  const out: ReactNode[] = [];
  let i = 0;
  while (i < lines.length) {
    const line = lines[i];
    // markdown table: header row + separator row + body rows
    if (isRow(line) && i + 1 < lines.length && isSep(lines[i + 1])) {
      const head = cells(line);
      const body: string[][] = [];
      i += 2;
      while (i < lines.length && isRow(lines[i])) body.push(cells(lines[i++]));
      out.push(
        <div key={`t${i}`} className="md-table-wrap">
          <table className="md-table">
            <thead>
              <tr>
                {head.map((c, k) => (
                  <th key={k}>{inline(c, bots)}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {body.map((r, ri) => (
                <tr key={ri}>
                  {r.map((c, k) => (
                    <td key={k}>{inline(c, bots)}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>,
      );
      continue;
    }
    if (/^\s*(-{3,}|\*{3,}|_{3,})\s*$/.test(line)) {
      out.push(<hr key={`h${i}`} className="md-hr" />);
      i++;
      continue;
    }
    const text = unescape(line);
    const h = text.match(/^#{1,4}\s+(.*)$/);
    const bullet = text.match(/^(\s*)[-*+]\s+(.*)$/);
    const content = h ? <strong>{inline(h[1], bots)}</strong> : bullet ? <>{bullet[1]}• {inline(bullet[2], bots)}</> : inline(text, bots);
    out.push(
      <Fragment key={i}>
        {content}
        {i < lines.length - 1 && "\n"}
      </Fragment>,
    );
    i++;
  }
  return out;
}

function inline(s: string, bots: Bot[]): ReactNode[] {
  const out: ReactNode[] = [];
  const names = bots.map((b) => b.name).sort((a, b) => b.length - a.length);
  const esc = (x: string) => x.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const mention = names.length ? `|@(?:${names.map(esc).join("|")})` : "";
  const re = new RegExp("(`[^`]+`|\\*\\*[^*]+\\*\\*" + mention + ")", "g");
  let last = 0;
  let m: RegExpExecArray | null;
  let k = 0;
  while ((m = re.exec(s))) {
    if (m.index > last) out.push(s.slice(last, m.index));
    const tok = m[0];
    if (tok.startsWith("`")) out.push(<code key={k++}>{tok.slice(1, -1)}</code>);
    else if (tok.startsWith("**")) out.push(<strong key={k++}>{tok.slice(2, -2)}</strong>);
    else {
      const b = bots.find((x) => "@" + x.name === tok);
      out.push(
        <span key={k++} className={b ? `t-${b.color}` : undefined}>
          {tok}
        </span>,
      );
    }
    last = m.index + tok.length;
  }
  if (last < s.length) out.push(s.slice(last));
  return out;
}

/** "แบบที่ 1 …", "แบบที่ 2 …" → separate variants (for the 3-column grid). */
export function splitVariants(text: string): { head: string; variants: { title: string; body: string }[] } | null {
  const re = /^\s*(?:#+\s*)?\**\s*(แบบที่\s*\d+[^\n]*)$/gm;
  const marks: { i: number; title: string; len: number }[] = [];
  let m: RegExpExecArray | null;
  while ((m = re.exec(text))) marks.push({ i: m.index, title: m[1].replace(/\*+/g, "").trim(), len: m[0].length });
  if (marks.length < 2) return null;
  const head = text.slice(0, marks[0].i).trim();
  const variants = marks.map((mk, j) => ({
    title: mk.title,
    body: text.slice(mk.i + mk.len, j + 1 < marks.length ? marks[j + 1].i : undefined).trim(),
  }));
  return { head, variants };
}
