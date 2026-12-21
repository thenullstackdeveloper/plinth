import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, within } from "storybook/test";

import tokenFile from "../../../design/tokens.json";

type ThemeFixture = { vars: Record<string, string> };

/** Every theme of the catalogue, by name, from the fixtures Rust generates. */
const themes: Record<string, ThemeFixture> = Object.fromEntries(
  Object.entries(
    import.meta.glob<ThemeFixture>("../testing/fixtures/themes/*.json", { eager: true, import: "default" }),
  ).map(([path, fixture]) => [path.replace(/^.*\/(.+)\.json$/, "$1"), fixture]),
);
const themeNames = Object.keys(themes).sort();

/** What Plinth adds to a token, under `$extensions["dev.plinth"]`. */
type PlinthExtension = { themeable?: boolean; fixed?: boolean; min?: number; max?: number };

/** One token of `design/tokens.json`, as the reference lists it. */
type TokenRow = {
  path: string;
  description: string;
  cssVar: string;
  themeable: boolean;
  fixed: boolean;
  /** `min`–`max`, in the unit of its value; empty when it has none. */
  range: string;
};

type TokenNode = {
  $value?: unknown;
  $description?: string;
  $extensions?: { "dev.plinth"?: PlinthExtension };
  [key: string]: unknown;
};

/** The unit of a token's value, or of its role's when it is an alias like `{size.panel.padding}`; empty when it has none. */
function unitOf(value: unknown): string {
  const alias = typeof value === "string" ? /^\{(.+)\}$/.exec(value) : null;
  if (alias) {
    const role = alias[1].split(".").reduce<TokenNode | undefined>((node, key) => node?.[key] as TokenNode | undefined, tokenFile as unknown as TokenNode);
    return unitOf(role?.$value);
  }
  return typeof value === "object" && value !== null && "unit" in value ? String(value.unit) : "";
}

/** The tokens of `node` and its groups, in the file's order; keys starting with `$` are not groups. */
function tokensOf(node: TokenNode, path: string[] = []): TokenRow[] {
  if ("$value" in node) {
    const plinth = node.$extensions?.["dev.plinth"] ?? {};
    const unit = unitOf(node.$value);
    return [
      {
        path: path.join("."),
        description: node.$description ?? "",
        cssVar: `--plinth-${path.join("-")}`,
        themeable: plinth.themeable === true,
        fixed: plinth.fixed === true,
        range: plinth.min === undefined || plinth.max === undefined ? "" : `${plinth.min}–${plinth.max}${unit}`,
      },
    ];
  }
  return Object.entries(node)
    .filter(([key]) => !key.startsWith("$"))
    .flatMap(([key, child]) => tokensOf(child as TokenNode, [...path, key]));
}

const tokens = tokensOf(tokenFile as unknown as TokenNode);

/** A colour as a small square next to its value; any other value has none. */
function Swatch({ value }: { value: string | undefined }) {
  if (value === undefined || !/^#[0-9a-f]{6}$/i.test(value)) return null;
  return (
    <span
      aria-hidden="true"
      style={{
        display: "inline-block",
        width: 12,
        height: 12,
        marginRight: 6,
        verticalAlign: "middle",
        backgroundColor: value,
        border: "1px solid var(--plinth-color-button-text-rest)",
      }}
    />
  );
}

/**
 * Every token of `design/tokens.json`: its path, what it is for, the CSS
 * variable Rust sets on `.panel`, whether a template may change it, whether
 * a theme may, its range, and the value each theme of the catalogue gives it.
 */
function TokenReference() {
  return (
    <div
      data-testid="token-reference"
      // Its own background, as it grows past the window's height.
      style={{
        alignSelf: "flex-start",
        flexShrink: 0,
        minHeight: "100%",
        // Wider than the window when it needs to: names and values stay on one line.
        width: "max-content",
        minWidth: "100%",
        padding: 8,
        boxSizing: "border-box",
        backgroundColor: "var(--plinth-color-panel-background)",
        fontFamily: "var(--plinth-font-label-family)",
        fontSize: 13,
      }}
    >
      <table style={{ borderSpacing: "12px 4px", textAlign: "left" }}>
        <caption>The design tokens</caption>
        <thead>
          <tr>
            <th scope="col">Token</th>
            <th scope="col">Description</th>
            <th scope="col">CSS variable</th>
            <th scope="col">Template may change</th>
            <th scope="col">Fixed</th>
            <th scope="col">Range</th>
            {themeNames.map((name) => (
              <th key={name} scope="col">
                {name}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {tokens.map((token) => (
            <tr key={token.path} data-token={token.path}>
              <th scope="row">
                <code>{token.path}</code>
              </th>
              <td style={{ minWidth: 240, maxWidth: 360 }}>{token.description}</td>
              <td style={{ whiteSpace: "nowrap" }}>
                <code>{token.cssVar}</code>
              </td>
              <td>{token.themeable ? "yes" : "no"}</td>
              <td>{token.fixed ? "yes" : "no"}</td>
              <td style={{ whiteSpace: "nowrap" }}>{token.range}</td>
              {themeNames.map((name) => {
                const value = themes[name].vars[token.cssVar];
                return (
                  <td key={name} data-theme={name} style={{ whiteSpace: "nowrap" }}>
                    <Swatch value={value} />
                    <code>{value ?? "—"}</code>
                  </td>
                );
              })}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

const meta = {
  title: "Foundations/Token reference",
  // The table outgrows the window: let the canvas scroll.
  parameters: { layout: "fullscreen" },
} satisfies Meta;

export default meta;
type Story = StoryObj<typeof meta>;

export const TokenTable: Story = {
  name: "Token table",
  render: () => <TokenReference />,
  play: async ({ canvasElement }) => {
    const reference = within(canvasElement).getByTestId("token-reference");
    const rows = [...reference.querySelectorAll<HTMLElement>("tbody tr")];
    // One row per token of the file, and every token reaches every theme as its variable.
    await expect(rows.map((row) => row.dataset.token)).toEqual(tokens.map((token) => token.path));
    await expect(tokens.length).toBeGreaterThan(0);
    for (const name of themeNames) {
      await expect(Object.keys(themes[name].vars).sort()).toEqual(tokens.map((token) => token.cssVar).sort());
    }
    // A colour of the default theme, through its alias: `color.panel.background` is `{color.surface.base}`.
    const panel = reference.querySelector('[data-token="color.panel.background"] [data-theme="default"]');
    await expect(panel?.textContent).toBe("#11121a");
    // A size alias's range is in its role's unit: `size.page.padding` is `{size.panel.padding}`, in px.
    const range = (token: string) => reference.querySelector<HTMLElement>(`[data-token="${token}"]`)?.children[5]?.textContent;
    await expect(range("size.page.padding")).toBe("0–24px");
    await expect(range("size.sidebar.padding")).toBe("0–24px");
    // Quit's colours are fixed, and a template may not change them.
    const quit = within(reference.querySelector<HTMLElement>('[data-token="color.quit.background"]')!);
    await expect(quit.getAllByRole("cell").map((cell) => cell.textContent).slice(2, 4)).toEqual(["no", "yes"]);
    // The table is taller than the canvas, and the canvas lets the user
    // scroll to its end: the root scrolls, and the body clips nothing.
    const root = document.documentElement;
    await expect(root.scrollHeight).toBeGreaterThan(root.clientHeight);
    await expect(getComputedStyle(root).overflowY).toBe("auto");
    await expect(getComputedStyle(document.body).overflowY).toBe("visible");
  },
};
