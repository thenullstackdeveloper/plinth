import type { Meta, StoryObj } from "@storybook/react-vite";
import type { CSSProperties } from "react";
import { expect, within } from "storybook/test";

import type { ThemeVars } from "../adapters/panelApi";
import { themeStyle } from "../theme";
import { appComponent, component, viewWith } from "../testing/views";
import { PanelButton } from "./PageView";
import { Sidebar } from "./Sidebar";

type ThemeFixture = { vars: ThemeVars; tones: Record<string, ThemeVars> };

/** Every theme of the catalogue, by name, from the fixtures Rust generates. */
const themes: Record<string, ThemeFixture> = Object.fromEntries(
  Object.entries(
    import.meta.glob<ThemeFixture>("../testing/fixtures/themes/*.json", { eager: true, import: "default" }),
  ).map(([path, fixture]) => [path.replace(/^.*\/(.+)\.json$/, "$1"), fixture]),
);

/** The states a button of the panel is drawn in. */
const STATES = ["rest", "pressed", "toggled"] as const;
type State = (typeof STATES)[number];

const lock = appComponent("lock", "Lock", "toggle_lock");
const mouse = appComponent("mouse", "Mouse", "toggle_mouse_guard", 1);
const quit = appComponent("quit", "Quit", "quit", 2);
/** The root deck on its second page of three. */
const location = viewWith([[], [], []], { at: 1 }).view.location;

/**
 * A button in `state`, with the colours of `tone` over the theme. Pressed is
 * what `:active` paints, which a still picture cannot hold, so the button
 * takes `color.button.background.pressed` at rest. A tone gives no toggled
 * colours: a toggle that is on takes the theme's.
 */
function StateButton({ name, tone, state }: { name: string; tone: ThemeVars; state: State }) {
  const pressed: CSSProperties = state === "pressed" ? { backgroundColor: "var(--plinth-color-button-background-pressed)" } : {};
  return (
    <PanelButton
      component={component(`${name}-${state}`, name)}
      label={name}
      allowImage={false}
      pressed={state === "toggled" ? true : undefined}
      style={{ ...themeStyle(tone), ...pressed, minWidth: 112, minHeight: 44 }}
      onPress={() => {}}
    />
  );
}

/**
 * The theme `name` at a glance: its sidebar with a toggle that is on and
 * Quit, as tall as the window, and every tone Rust gives it in every state,
 * after the theme's own button.
 */
function ThemeGallery({ name }: { name: string }) {
  const theme = themes[name] ?? themes.default;
  return (
    <div
      data-testid="gallery"
      // Its own background, as it grows past the window's height.
      style={{
        display: "flex",
        alignSelf: "flex-start",
        minHeight: "100%",
        width: "100%",
        backgroundColor: "var(--plinth-color-panel-background)",
      }}
    >
      {/* As wide as the sidebar's token: Firefox sizes this box by the
          sidebar's content, not its flex-basis, and the table overlaps it. */}
      <div style={{ display: "flex", width: "var(--plinth-size-sidebar-width)", height: 300 }}>
        <Sidebar components={[lock, mouse, quit]} locked={false} mouseGuard viewKey="root/p0" location={location} indicator />
      </div>
      <table style={{ borderSpacing: 8, alignSelf: "flex-start", fontFamily: "var(--plinth-font-label-family)" }}>
        <caption>Tones of the theme {name}</caption>
        <thead>
          <tr>
            <th scope="col">Tone</th>
            {STATES.map((state) => (
              <th key={state} scope="col">
                {state}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          <tr>
            <th scope="row">none</th>
            {STATES.map((state) => (
              <td key={state}>
                <StateButton name="no tone" tone={{}} state={state} />
              </td>
            ))}
          </tr>
          {Object.entries(theme.tones).map(([tone, style]) => (
            <tr key={tone} data-tone={tone}>
              <th scope="row">{tone}</th>
              {STATES.map((state) => (
                <td key={state}>
                  <StateButton name={tone} tone={style} state={state} />
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

const meta = {
  title: "Foundations/Theme gallery",
  // The gallery outgrows the window: let the canvas scroll.
  parameters: { layout: "fullscreen" },
} satisfies Meta;

export default meta;
type Story = StoryObj<typeof meta>;

/** `#rrggbb` or `#rrggbbaa` as Chromium reports a colour it painted. */
function rgb(hex: string | undefined): string {
  if (hex === undefined) throw new Error("no colour");
  const [r, g, b, a] = [1, 3, 5, 7].map((i) => parseInt(hex.slice(i, i + 2), 16));
  if (hex.length === 7) return `rgb(${r}, ${g}, ${b})`;
  // The alpha with two decimals, or three when two do not give the same byte back.
  const twoDecimals = Math.round((a / 255) * 100) / 100;
  const alpha = Math.round(twoDecimals * 255) === a ? twoDecimals : Math.round((a / 255) * 1000) / 1000;
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

export const Gallery: Story = {
  name: "Gallery",
  render: (_args, { globals }) => <ThemeGallery name={globals.theme as string} />,
  play: async ({ canvasElement, globals }) => {
    const theme = themes[globals.theme as string];
    const gallery = within(canvasElement).getByTestId("gallery");
    // Each tone paints its own colours, at rest and pressed, and a toggle the theme's.
    for (const [tone, style] of Object.entries(theme.tones)) {
      const row = gallery.querySelector<HTMLElement>(`[data-tone="${tone}"]`);
      if (!row) throw new Error(`no row for ${tone}`);
      const [rest, pressed, toggled] = [...row.querySelectorAll<HTMLElement>("button")].map((b) => getComputedStyle(b));
      await expect(rest.backgroundColor).toBe(rgb(style["--plinth-color-button-background-rest"]));
      await expect(rest.color).toBe(rgb(style["--plinth-color-button-text-rest"]));
      await expect(rest.borderTopColor).toBe(rgb(style["--plinth-color-button-border"]));
      await expect(pressed.backgroundColor).toBe(rgb(style["--plinth-color-button-background-pressed"]));
      await expect(toggled.backgroundColor).toBe(rgb(theme.vars["--plinth-color-button-background-toggled"]));
      await expect(toggled.color).toBe(rgb(theme.vars["--plinth-color-button-text-toggled"]));
    }
    // The sidebar keeps its width beside the table: none of the table under it.
    const sidebar = gallery.querySelector<HTMLElement>(".sidebar");
    if (!sidebar) throw new Error("no sidebar");
    const toneHeader = within(gallery).getByRole("columnheader", { name: "Tone" });
    await expect(sidebar.getBoundingClientRect().right).toBeLessThanOrEqual(toneHeader.getBoundingClientRect().left);
    // The sidebar, with Quit in its fixed colours.
    const quitButton = within(gallery).getByRole("button", { name: "Quit" });
    await expect(getComputedStyle(quitButton).backgroundColor).toBe(rgb(theme.vars["--plinth-color-quit-background"]));
  },
};
