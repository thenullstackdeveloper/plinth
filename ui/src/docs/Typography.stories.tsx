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

const tableStyle = { borderSpacing: "12px 6px", textAlign: "left", marginBottom: 16 } as const;

/** The variables of one group of a theme, by their prefix. */
const varsOf = (theme: ThemeFixture, prefix: string) => Object.keys(theme.vars).filter((name) => name.startsWith(prefix));

/**
 * The label of a button as the panel sets it, then every font and motion
 * token of a theme; a duration is drawn as a bar, a pixel per millisecond.
 */
function TypeAndMotion({ theme }: { theme: ThemeFixture }) {
  return (
    <div
      data-testid="type-and-motion"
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
      <p
        data-testid="label-sample"
        style={{
          margin: "8px 12px 16px",
          fontFamily: "var(--plinth-font-label-family)",
          fontSize: "var(--plinth-font-label-size)",
          fontWeight: "var(--plinth-font-label-weight)",
          lineHeight: "var(--plinth-font-label-line-height)",
        }}
      >
        Next page · Mute · Scene 2
      </p>

      <table data-testid="fonts" style={tableStyle}>
        <caption style={{ textAlign: "left" }}>Typography: the label of every button</caption>
        <thead>
          <tr>
            <th scope="col">Token</th>
            <th scope="col">Value</th>
            <th scope="col">CSS variable</th>
          </tr>
        </thead>
        <tbody>
          {varsOf(theme, "--plinth-font-").map((cssVar) => (
            <tr key={cssVar} data-var={cssVar}>
              <th scope="row">
                <code>{cssVar.replace("--plinth-font-", "")}</code>
              </th>
              <td>
                <code>{theme.vars[cssVar]}</code>
              </td>
              <td>
                <code>{cssVar}</code>
              </td>
            </tr>
          ))}
        </tbody>
      </table>

      <table data-testid="motion" style={tableStyle}>
        <caption style={{ textAlign: "left" }}>Motion: how long each change takes</caption>
        <thead>
          <tr>
            <th scope="col">Token</th>
            <th scope="col">Value</th>
            <th scope="col">CSS variable</th>
            <th scope="col">1px per ms</th>
          </tr>
        </thead>
        <tbody>
          {varsOf(theme, "--plinth-motion-").map((cssVar) => (
            <tr key={cssVar} data-var={cssVar}>
              <th scope="row">
                <code>{cssVar.replace("--plinth-motion-", "")}</code>
              </th>
              <td>
                <code>{theme.vars[cssVar]}</code>
              </td>
              <td>
                <code>{cssVar}</code>
              </td>
              <td style={{ width: 420 }}>
                <div
                  aria-hidden="true"
                  data-bar
                  style={{
                    width: parseFloat(theme.vars[cssVar]),
                    height: 12,
                    backgroundColor: "var(--plinth-color-surface-accent)",
                  }}
                />
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

const meta = {
  title: "Foundations/Typography and motion",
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

export const LabelAndMotion: Story = {
  name: "Label and motion",
  render: (_args, { globals }) => <TypeAndMotion theme={themes[globals.theme as string] ?? themes.default} />,
  play: async ({ canvasElement }) => {
    const page = within(canvasElement).getByTestId("type-and-motion");
    const panel = canvasElement.querySelector<HTMLElement>(".panel");
    if (!panel) throw new Error("no panel");
    const variable = (name: string) => getComputedStyle(panel).getPropertyValue(name).trim();
    const file = tokenFile as unknown as { font: TokenNode; motion: TokenNode };
    const cssVars = (group: "font" | "motion") =>
      tokenPaths(file[group], [group]).map((path) => `--plinth-${path.join("-")}`);

    // The sample is drawn with the label's size and weight, the variables of font.label.
    const sample = getComputedStyle(within(page).getByTestId("label-sample"));
    await expect(variable("--plinth-font-label-size")).toMatch(/^\d+px$/);
    await expect(sample.fontSize).toBe(variable("--plinth-font-label-size"));
    await expect(sample.fontWeight).toBe(variable("--plinth-font-label-weight"));

    // A row for every font and motion token of design/tokens.json.
    for (const [group, testId] of [
      ["font", "fonts"],
      ["motion", "motion"],
    ] as const) {
      const rows = [...within(page).getByTestId(testId).querySelectorAll<HTMLElement>("tbody tr")];
      await expect(cssVars(group).length).toBeGreaterThan(0);
      await expect(rows.map((row) => row.dataset.var).sort()).toEqual(cssVars(group).sort());
    }
    // Each duration as long as its milliseconds, in pixels.
    for (const cssVar of cssVars("motion")) {
      const bar = page.querySelector(`[data-var="${cssVar}"] [data-bar]`);
      if (!bar) throw new Error(`no bar for ${cssVar}`);
      await expect(variable(cssVar)).toMatch(/^\d+ms$/);
      await expect(getComputedStyle(bar).width).toBe(variable(cssVar).replace("ms", "px"));
    }
  },
};
