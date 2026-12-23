import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, within } from "storybook/test";

import tokenFile from "../../../design/tokens.json";
import { composite, contrastRatio } from "./contrast";

type ThemeFixture = { vars: Record<string, string>; tones: Record<string, Record<string, string>> };

/** Every theme of the catalogue, by name, from the fixtures Rust generates. */
const themes: Record<string, ThemeFixture> = Object.fromEntries(
  Object.entries(
    import.meta.glob<ThemeFixture>("../testing/fixtures/themes/*.json", { eager: true, import: "default" }),
  ).map(([path, fixture]) => [path.replace(/^.*\/(.+)\.json$/, "$1"), fixture]),
);

type TokenNode = { $value?: unknown; [key: string]: unknown };

/** The path of every token under `node`, in the file's order; keys starting with `$` are not groups. */
function tokenPaths(node: TokenNode, path: string[]): string[][] {
  if ("$value" in node) return [path];
  return Object.entries(node)
    .filter(([key]) => !key.startsWith("$"))
    .flatMap(([key, child]) => tokenPaths(child as TokenNode, [...path, key]));
}

const colorGroup = (tokenFile as unknown as { color: Record<string, TokenNode> }).color;

/** The variable Rust sets on `.panel` for a token: `color.surface.base` is `--plinth-color-surface-base`. */
const cssVarOf = (path: string[]) => `--plinth-${path.join("-")}`;

/** The variables of the roles, the colours everything else is built from. */
const ROLE = /^--plinth-color-(surface-|text-|border-default$)/;

/**
 * A role's token from its variable: the group is one word, so the first dash
 * after `--plinth-color-` is the only one that stands for a dot.
 */
const roleName = (cssVar: string) => `color.${cssVar.replace("--plinth-color-", "").replace("-", ".")}`;

/** The five colours of a tone, by the button variable each one overrides. */
const TONE_COLOURS = [
  { part: "background.rest", cssVar: "--plinth-color-button-background-rest" },
  { part: "background.pressed", cssVar: "--plinth-color-button-background-pressed" },
  { part: "text", cssVar: "--plinth-color-button-text-rest" },
  { part: "border", cssVar: "--plinth-color-button-border" },
  { part: "icon", cssVar: "--plinth-color-button-icon-rest" },
] as const;

/** The groups of `color` that are not the components': the roles and the tones. */
const FOUNDATION_GROUPS = ["surface", "text", "border", "tone"];

/**
 * The colours of the components, from `design/tokens.json`: each with the role
 * it points to when it is an alias, like `{color.surface.base}`.
 */
const componentTokens = Object.entries(colorGroup)
  .filter(([group]) => !group.startsWith("$") && !FOUNDATION_GROUPS.includes(group))
  .flatMap(([group, node]) => tokenPaths(node, ["color", group]))
  .map((path) => {
    let node: TokenNode = { color: colorGroup };
    for (const key of path) node = node[key] as TokenNode;
    const alias = typeof node.$value === "string" ? node.$value.replace(/^\{(.+)\}$/, "$1") : undefined;
    return { path: path.join("."), cssVar: cssVarOf(path), alias };
  });

/** A colour as a square; the name and the value next to it say what it is. */
function Swatch({ color, name }: { color: string | undefined; name: string }) {
  return (
    <span
      aria-hidden="true"
      data-swatch={name}
      style={{
        display: "inline-block",
        width: 28,
        height: 28,
        verticalAlign: "middle",
        backgroundColor: color,
        border: "1px solid var(--plinth-color-border-default)",
        borderRadius: 4,
      }}
    />
  );
}

const sectionStyle = { borderSpacing: "12px 6px", textAlign: "left", marginBottom: 16 } as const;

/**
 * The colours of a theme: its roles, every tone with its four colours and the
 * contrast of its text on its background, and the colours of the components
 * with the role each alias points to.
 */
function ColorPalette({ theme }: { theme: ThemeFixture }) {
  const roles = Object.keys(theme.vars).filter((name) => ROLE.test(name));
  return (
    <div
      data-testid="palette"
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
      <table data-testid="roles" style={sectionStyle}>
        <caption style={{ textAlign: "left" }}>Roles: the colours everything else is built from</caption>
        <thead>
          <tr>
            <th scope="col">Colour</th>
            <th scope="col">Role</th>
            <th scope="col">Hex</th>
            <th scope="col">CSS variable</th>
          </tr>
        </thead>
        <tbody>
          {roles.map((cssVar) => (
            <tr key={cssVar} data-var={cssVar}>
              <td>
                <Swatch color={`var(${cssVar})`} name="role" />
              </td>
              <th scope="row">
                <code>{roleName(cssVar)}</code>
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

      <table data-testid="tones" style={sectionStyle}>
        <caption style={{ textAlign: "left" }}>Tones: what a button&apos;s tone paints over the theme</caption>
        <thead>
          <tr>
            <th scope="col">Tone</th>
            <th scope="col">Sample</th>
            {TONE_COLOURS.map(({ part }) => (
              <th key={part} scope="col">
                {part}
              </th>
            ))}
            <th scope="col">Text on background</th>
          </tr>
        </thead>
        <tbody>
          {Object.entries(theme.tones).map(([tone, colours]) => (
            <tr key={tone} data-tone={tone}>
              <th scope="row">{tone}</th>
              <td>
                <span
                  style={{
                    display: "inline-block",
                    padding: "4px 10px",
                    borderRadius: 6,
                    border: `2px solid ${colours["--plinth-color-button-border"]}`,
                    backgroundColor: colours["--plinth-color-button-background-rest"],
                    color: colours["--plinth-color-button-text-rest"],
                    fontWeight: 600,
                  }}
                >
                  Aa
                </span>
              </td>
              {TONE_COLOURS.map(({ part, cssVar }) => (
                <td key={part} style={{ whiteSpace: "nowrap" }}>
                  <Swatch color={colours[cssVar]} name={part} /> <code>{colours[cssVar]}</code>
                </td>
              ))}
              <td data-ratio>
                {contrastRatio(
                  colours["--plinth-color-button-text-rest"],
                  composite(
                    colours["--plinth-color-button-background-rest"],
                    theme.vars["--plinth-color-panel-background"],
                  ),
                ).toFixed(2)}
                :1
              </td>
            </tr>
          ))}
        </tbody>
      </table>

      <table data-testid="components" style={sectionStyle}>
        <caption style={{ textAlign: "left" }}>Components: the colours the panel paints, most of them a role</caption>
        <thead>
          <tr>
            <th scope="col">Colour</th>
            <th scope="col">Token</th>
            <th scope="col">Role</th>
            <th scope="col">Hex</th>
          </tr>
        </thead>
        <tbody>
          {componentTokens.map(({ path, cssVar, alias }) => (
            <tr key={path} data-token={path}>
              <td>
                <Swatch color={`var(${cssVar})`} name="component" />
              </td>
              <th scope="row">
                <code>{path}</code>
              </th>
              <td data-alias>{alias === undefined ? "own value" : <code>{alias}</code>}</td>
              <td>
                <code>{theme.vars[cssVar]}</code>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

const meta = {
  title: "Foundations/Colors",
  // The tables outgrow the window: let the canvas scroll.
  parameters: { layout: "fullscreen" },
} satisfies Meta;

export default meta;
type Story = StoryObj<typeof meta>;

/** `#rrggbb` or `#rrggbbaa` as Chromium reports a colour it painted. */
function rgb(hex: string): string {
  if (!/^#[0-9a-f]{6}([0-9a-f]{2})?$/i.test(hex)) throw new Error(`not a #rrggbb or #rrggbbaa colour: "${hex}"`);
  const [r, g, b, a] = [1, 3, 5, 7].map((i) => parseInt(hex.slice(i, i + 2), 16));
  if (hex.length === 7) return `rgb(${r}, ${g}, ${b})`;
  // The alpha with two decimals, or three when two do not give the same byte back.
  const twoDecimals = Math.round((a / 255) * 100) / 100;
  const alpha = Math.round(twoDecimals * 255) === a ? twoDecimals : Math.round((a / 255) * 1000) / 1000;
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

export const Palette: Story = {
  name: "Palette",
  render: (_args, { globals }) => <ColorPalette theme={themes[globals.theme as string] ?? themes.default} />,
  play: async ({ canvasElement }) => {
    const palette = within(canvasElement).getByTestId("palette");
    const panel = canvasElement.querySelector<HTMLElement>(".panel");
    if (!panel) throw new Error("no panel");
    // What the panel holds for a variable: the theme the frame put on it.
    const variable = (name: string) => getComputedStyle(panel).getPropertyValue(name).trim();
    const painted = (swatch: Element | null) => {
      if (!swatch) throw new Error("no swatch");
      return getComputedStyle(swatch).backgroundColor;
    };

    // The roles, counted in design/tokens.json, each painted in its own variable.
    const roleVars = ["surface", "text", "border"]
      .flatMap((group) => tokenPaths(colorGroup[group], ["color", group]))
      .map(cssVarOf);
    await expect(roleVars.length).toBeGreaterThan(0);
    const roleRows = [...within(palette).getByTestId("roles").querySelectorAll<HTMLElement>("tbody tr")];
    await expect(roleRows.length).toBe(roleVars.length);
    await expect(roleRows.map((row) => row.dataset.var).sort()).toEqual([...roleVars].sort());
    for (const cssVar of roleVars) {
      const swatch = palette.querySelector(`[data-var="${cssVar}"] [data-swatch]`);
      await expect(painted(swatch)).toBe(rgb(variable(cssVar)));
    }

    // The tones, counted in design/tokens.json, each colour the one of its tone token.
    const tones = Object.keys(colorGroup.tone).filter((key) => !key.startsWith("$"));
    await expect(tones.length).toBeGreaterThan(0);
    const toneRows = [...within(palette).getByTestId("tones").querySelectorAll<HTMLElement>("tbody tr")];
    await expect(toneRows.length).toBe(tones.length);
    await expect(toneRows.map((row) => row.dataset.tone).sort()).toEqual([...tones].sort());
    for (const tone of tones) {
      // Its five painted colours: the halo goes around a key and the chip behind its icon, and
      // the palette draws neither.
      const parts = tokenPaths(colorGroup.tone[tone] as TokenNode, [])
        .map((path) => path.join("."))
        .filter((part) => part !== "halo" && part !== "chip.background");
      await expect(parts.length).toBe(5);
      for (const part of parts) {
        const swatch = palette.querySelector(`[data-tone="${tone}"] [data-swatch="${part}"]`);
        await expect(painted(swatch)).toBe(rgb(variable(cssVarOf(["color", "tone", tone, ...part.split(".")]))));
      }
      const tokenOf = (part: string) => variable(cssVarOf(["color", "tone", tone, ...part.split(".")]));
      // A translucent key is measured as it looks over the panel.
      const background = composite(tokenOf("background.rest"), variable("--plinth-color-panel-background"));
      const ratio = contrastRatio(tokenOf("text"), background);
      await expect(palette.querySelector(`[data-tone="${tone}"] [data-ratio]`)?.textContent).toBe(`${ratio.toFixed(2)}:1`);
    }

    // The components' colours, in their own variables; an alias names its role.
    const componentRows = [...within(palette).getByTestId("components").querySelectorAll<HTMLElement>("tbody tr")];
    await expect(componentRows.length).toBeGreaterThan(0);
    for (const row of componentRows) {
      const cssVar = cssVarOf((row.dataset.token ?? "").split("."));
      await expect(painted(row.querySelector("[data-swatch]"))).toBe(rgb(variable(cssVar)));
    }
    const toggled = palette.querySelector('[data-token="color.button.background.toggled"] [data-alias]');
    await expect(toggled?.textContent).toBe("color.surface.accent");
  },
};
