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

/** A spacing token is the room between things: a padding or a gap. Every other size measures a thing. */
const SPACING = /-(padding|gap)$/;

/** One table of sizes, each drawn as a bar as long as its variable. */
function SizeTable({ caption, theme, names }: { caption: string; theme: ThemeFixture; names: string[] }) {
  return (
    <table style={{ borderSpacing: "12px 6px", textAlign: "left", marginBottom: 16 }}>
      <caption style={{ textAlign: "left" }}>{caption}</caption>
      <thead>
        <tr>
          <th scope="col">Token</th>
          <th scope="col">Value</th>
          <th scope="col">CSS variable</th>
          <th scope="col">To scale</th>
        </tr>
      </thead>
      <tbody>
        {names.map((cssVar) => (
          <tr key={cssVar} data-var={cssVar}>
            <th scope="row">
              <code>{cssVar.replace("--plinth-size-", "")}</code>
            </th>
            <td>
              <code>{theme.vars[cssVar]}</code>
            </td>
            <td>
              <code>{cssVar}</code>
            </td>
            <td style={{ width: 260 }}>
              <div
                aria-hidden="true"
                data-bar
                style={{ width: `var(${cssVar})`, height: 12, backgroundColor: "var(--plinth-color-surface-accent)" }}
              />
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/** Every size of a theme at its real length: what measures a thing, then the room between things. */
function SizeScale({ theme }: { theme: ThemeFixture }) {
  const sizes = Object.keys(theme.vars).filter((name) => name.startsWith("--plinth-size-"));
  return (
    <div
      data-testid="sizes"
      // Its own background, as it grows past the window's height.
      style={{
        alignSelf: "flex-start",
        flexShrink: 0,
        minHeight: "100%",
        width: "100%",
        padding: 8,
        boxSizing: "border-box",
        backgroundColor: "var(--plinth-color-panel-background)",
        fontFamily: "var(--plinth-font-label-family)",
        fontSize: 13,
      }}
    >
      <SizeTable caption="Sizes" theme={theme} names={sizes.filter((name) => !SPACING.test(name))} />
      <SizeTable caption="Spacing" theme={theme} names={sizes.filter((name) => SPACING.test(name))} />
    </div>
  );
}

const meta = {
  title: "Foundations/Sizes and spacing",
  // The tables outgrow the window: let the canvas scroll.
  parameters: { layout: "fullscreen" },
} satisfies Meta;

export default meta;
type Story = StoryObj<typeof meta>;

type TokenNode = { $value?: unknown; [key: string]: unknown };

/** The path of every token under `node`; keys starting with `$` are not groups. */
function tokenPaths(node: TokenNode, path: string[]): string[][] {
  if ("$value" in node) return [path];
  return Object.entries(node)
    .filter(([key]) => !key.startsWith("$"))
    .flatMap(([key, child]) => tokenPaths(child as TokenNode, [...path, key]));
}

export const Scale: Story = {
  name: "Scale",
  render: (_args, { globals }) => <SizeScale theme={themes[globals.theme as string] ?? themes.default} />,
  play: async ({ canvasElement }) => {
    const sizes = within(canvasElement).getByTestId("sizes");
    const panel = canvasElement.querySelector<HTMLElement>(".panel");
    if (!panel) throw new Error("no panel");
    // Every size of design/tokens.json has its bar, as long as its variable on the panel.
    const names = tokenPaths((tokenFile as unknown as { size: TokenNode }).size, ["size"]).map(
      (path) => `--plinth-${path.join("-")}`,
    );
    await expect(names.length).toBeGreaterThan(0);
    const rows = [...sizes.querySelectorAll<HTMLElement>("tbody tr")];
    await expect(rows.map((row) => row.dataset.var).sort()).toEqual([...names].sort());
    for (const cssVar of names) {
      const bar = sizes.querySelector(`[data-var="${cssVar}"] [data-bar]`);
      if (!bar) throw new Error(`no bar for ${cssVar}`);
      const value = getComputedStyle(panel).getPropertyValue(cssVar).trim();
      await expect(value).toMatch(/^\d+px$/);
      await expect(getComputedStyle(bar).width).toBe(value);
    }
  },
};
