/**
 * OpenBot's color scheme: every color every app draws with, light and dark, in one place.
 *
 * This is the source. `bun run tokens:generate` writes it into each app's copy (the list is in
 * `targets.ts`), and `tokens/tests/generated.test.ts` fails when a copy differs. Change a color
 * here, never in a copy. A new color is a change to the scheme: agree it first, then add it here
 * with a light and a dark value (docs/app-guidelines.md).
 *
 * The names are shadcn's, so a stock shadcn theme drops in, plus `success`, `warning` and the
 * empty-state pattern's color.
 *
 * A color is never renamed or removed. A customer's theme (brand.yaml's `skin.stylesheet`) sets
 * these names, and a theme that sets one the scheme no longer has would quietly stop working. Change
 * a value; add a color; never take a name away.
 *
 * BotAsk fork: light surfaces and jade accent from SPEC phase 4.2 / `botask/design/`.
 */

/** What each color is for. A color that doesn't mean one of these is no color. */
export const MEANING = {
  background: "The panel a page sits in.",
  foreground: "Text on the background.",
  card: "A card on the panel: the lightest surface.",
  "card-foreground": "Text on a card.",
  popover: "Menus, pickers and popovers.",
  "popover-foreground": "Text in a popover.",
  primary: "The main action.",
  "primary-foreground": "Text on the main action.",
  secondary: "A quieter action, or a badge.",
  "secondary-foreground": "Text on a secondary fill.",
  muted: "A quiet fill.",
  "muted-foreground": "Quieter text: descriptions, hints, times.",
  accent: "The highlighted row in a menu or a list.",
  "accent-foreground": "Text on the highlighted row.",
  destructive: "What deletes, or what failed.",
  success: "What worked, or is working.",
  warning:
    "What needs the person: something waits on them, or may not go as they expect. Never decoration.",
  border: "Lines between things.",
  input: "A field's border.",
  ring: "Focus.",
  "chart-1": "A chart's first series.",
  "chart-2": "A chart's second series.",
  "chart-3": "A chart's third series.",
  "chart-4": "A chart's fourth series.",
  "chart-5": "A chart's fifth series.",
  "empty-pattern-color": "The pattern behind an empty state.",
  sidebar: "The frame: the sidebar, and the window edge it shares a tint with.",
  "sidebar-foreground": "Text in the sidebar.",
  "sidebar-primary": "The main action in the sidebar.",
  "sidebar-primary-foreground": "Text on the sidebar's main action.",
  "sidebar-accent": "The selected sidebar row.",
  "sidebar-accent-foreground": "Text on the selected sidebar row.",
  "sidebar-border": "Lines in the sidebar.",
  "sidebar-ring": "Focus in the sidebar.",
} as const;

export type Token = keyof typeof MEANING;

export type Palette = Record<Token, string>;

/*
 * BotAsk light: frame #E9ECE7, panel #F8F9F6, cards white, ink #15181A, jade #0F766E.
 * Borders are foreground at 10%. OKLCH converted from those hexes (tokens contrast tests hold them).
 */
const light: Palette = {
  background: "oklch(0.981 0.004 121.6)",
  foreground: "oklch(0.207 0.006 236.9)",
  card: "oklch(1 0 0)",
  "card-foreground": "oklch(0.207 0.006 236.9)",
  popover: "oklch(1 0 0)",
  "popover-foreground": "oklch(0.207 0.006 236.9)",
  primary: "oklch(0.511 0.086 186.4)",
  "primary-foreground": "oklch(1 0 0)",
  secondary: "oklch(0.948 0.008 132)",
  "secondary-foreground": "oklch(0.207 0.006 236.9)",
  muted: "oklch(0.948 0.008 132)",
  "muted-foreground": "oklch(0.492 0.011 171.4)",
  accent: "oklch(0.948 0.008 132)",
  "accent-foreground": "oklch(0.207 0.006 236.9)",
  destructive: "oklch(0.5 0.182 29.5)",
  success: "oklch(0.527 0.137 150.1)",
  warning: "oklch(0.555 0.146 49)",
  /*
   * Every line (`border`, `input`, `sidebar-border`) is the text color at one strength: 10% here,
   * 12% in dark. That is about 1.25:1 against a card in light and 1.38:1 in dark, as light as the
   * lines in ChatGPT, Claude and Grok. A line is never the only cue of a control: a checkbox's or a
   * radio's edge is `muted-foreground` (docs/design-system.md).
   */
  border: "oklch(0.207 0.006 236.9 / 10%)",
  input: "oklch(0.207 0.006 236.9 / 10%)",
  ring: "oklch(0.511 0.086 186.4)",
  /*
   * Chart series stay OpenBot's distinct hues (tokens/tests/chart.test.ts): brand separation for
   * protan / deutan / tritan, each ≥3:1 on the card. BotAsk only recolors the UI roles above.
   */
  "chart-1": "oklch(0.46 0.2 264)",
  "chart-2": "oklch(0.66 0.146 66)",
  "chart-3": "oklch(0.62 0.122 170)",
  "chart-4": "oklch(0.5 0.2 18)",
  "chart-5": "oklch(0.6 0.2 286)",
  "empty-pattern-color": "oklch(0.75 0.04 186)",
  sidebar: "oklch(0.939 0.007 132.4)",
  "sidebar-foreground": "oklch(0.207 0.006 236.9)",
  "sidebar-primary": "oklch(0.511 0.086 186.4)",
  "sidebar-primary-foreground": "oklch(1 0 0)",
  "sidebar-accent": "oklch(0.511 0.086 186.4 / 10%)",
  "sidebar-accent-foreground": "oklch(0.207 0.006 236.9)",
  "sidebar-border": "oklch(0.207 0.006 236.9 / 10%)",
  "sidebar-ring": "oklch(0.511 0.086 186.4)",
};

/*
 * Dark: near-ink frame and panel, soft paper text, teal primary (#2DD4BF) for actions.
 */
const dark: Palette = {
  background: "oklch(0.244 0.009 234.1)",
  foreground: "oklch(0.969 0.004 121.6)",
  card: "oklch(0.28 0.01 234)",
  "card-foreground": "oklch(0.969 0.004 121.6)",
  popover: "oklch(0.28 0.01 234)",
  "popover-foreground": "oklch(0.969 0.004 121.6)",
  primary: "oklch(0.785 0.133 181.9)",
  "primary-foreground": "oklch(0.207 0.006 236.9)",
  secondary: "oklch(0.32 0.01 234)",
  "secondary-foreground": "oklch(0.969 0.004 121.6)",
  muted: "oklch(0.32 0.01 234)",
  "muted-foreground": "oklch(0.72 0.015 170)",
  accent: "oklch(0.34 0.012 234)",
  "accent-foreground": "oklch(0.969 0.004 121.6)",
  destructive: "oklch(0.72 0.16 25)",
  success: "oklch(0.78 0.14 155)",
  warning: "oklch(0.8 0.14 70)",
  border: "oklch(0.969 0.004 121.6 / 12%)",
  input: "oklch(0.969 0.004 121.6 / 12%)",
  ring: "oklch(0.785 0.133 181.9)",
  "chart-1": "oklch(0.58 0.2 264)",
  "chart-2": "oklch(0.76 0.168 66)",
  "chart-3": "oklch(0.86 0.17 170)",
  "chart-4": "oklch(0.6 0.2 18)",
  "chart-5": "oklch(0.76 0.128 286)",
  "empty-pattern-color": "oklch(0.45 0.04 186)",
  sidebar: "oklch(0.207 0.006 236.9)",
  "sidebar-foreground": "oklch(0.969 0.004 121.6)",
  "sidebar-primary": "oklch(0.785 0.133 181.9)",
  "sidebar-primary-foreground": "oklch(0.207 0.006 236.9)",
  "sidebar-accent": "oklch(0.785 0.133 181.9 / 14%)",
  "sidebar-accent-foreground": "oklch(0.969 0.004 121.6)",
  "sidebar-border": "oklch(0.969 0.004 121.6 / 12%)",
  "sidebar-ring": "oklch(0.785 0.133 181.9)",
};

export const scheme = { light, dark } as const;

export type Mode = keyof typeof scheme;

export const TOKENS = Object.keys(MEANING) as Token[];
