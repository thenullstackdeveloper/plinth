import type { Meta, StoryObj } from "@storybook/react-vite";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { expect, mocked, within } from "storybook/test";

import { type FakeOptions, fakeSetup, fakeWindow } from "../../../e2e/fakeBackend";
import { usePanelStore } from "../../store/panelStore";
import plugins from "../../testing/fixtures/plugins.json";
import { SettingsApp } from "../App";

/** What the fake backend puts on a window for `@tauri-apps/api`. */
type Internals = {
  invoke: (cmd: string, args?: unknown) => Promise<unknown>;
  transformCallback: (callback: (payload: unknown) => void) => number;
};

/** The fake backend of the e2e tests under the mocks of Tauri, in the language `system`. */
function backend(options: FakeOptions = {}, system = "en") {
  const fake: Record<string, unknown> = {};
  fakeWindow(fakeSetup({ language: { system }, ...options }), fake);
  const rust = fake.__TAURI_INTERNALS__ as Internals;
  mocked(invoke).mockImplementation((cmd: string, args?: unknown) => rust.invoke(cmd, args));
  mocked(listen).mockImplementation(async (event, handler) => {
    const id = rust.transformCallback(handler as (payload: unknown) => void);
    await rust.invoke("plugin:event|listen", { event, handler: id });
    return () => void rust.invoke("plugin:event|unlisten", { eventId: id });
  });
}

const NIGHT = { key: "night/", label: "Night Shift" };
/** «Night Shift» on the panel, with limits of its own, and what the user chose. */
const onNight = (mine: Record<string, number> = {}): FakeOptions => ({
  templates: { active: NIGHT, user: [NIGHT] },
  plugins: { templates: { "night/": { cpu_warn: 60, cpu_alarm: 75 } }, mine, usedBy: [{ title: "Night Shift", buttons: 2 }] },
});

type Canvas = Pick<ReturnType<typeof within>, "findByRole">;
type User = { click: (element: Element) => Promise<void> };

/** Goes to the plugins by the menu, where they are the last, and waits for the meter. */
async function openView(canvas: Canvas, userEvent: User) {
  const menu = within(await canvas.findByRole("navigation"));
  // The applications come with their own answer, before them.
  await expect(await menu.findByRole("button", { name: /^(Applications|Aplicaciones)$/ })).toBeVisible();
  await userEvent.click(menu.getAllByRole("button").at(-1)!);
  return canvas.findByRole("checkbox");
}

/** The number of the setting `id`, by the name Rust gives it in `tag`. */
const numberOf = (canvas: Canvas, id: string, tag: "en" | "es" = "en") =>
  canvas.findByRole("spinbutton", { name: plugins.asItComes[tag].settings.find((one) => one.id === id)!.label });

const meta = {
  title: "Views/PluginsView",
  // The whole window, as it opens: PluginsView is what `Plugins` of its menu shows, and a change that is refused is told at
  // its foot.
  component: SettingsApp,
  parameters: { window: "settings" },
  beforeEach: () => {
    usePanelStore.setState(usePanelStore.getInitialState(), true);
    mocked(invoke).mockReset();
    mocked(listen).mockReset();
    backend();
  },
} satisfies Meta<typeof SettingsApp>;

export default meta;
type Story = StoryObj<typeof meta>;

export const AsItComes: Story = {
  name: "As it comes",
  play: async ({ canvas, userEvent }) => {
    await expect(await openView(canvas, userEvent)).toBeChecked();
    await expect(canvas.getByRole("heading", { name: "Performance Meter" })).toBeVisible();
    for (const [id, value] of [["cpu_warn", "70"], ["cpu_alarm", "80"], ["memory_warn", "85"], ["memory_alarm", "95"]]) {
      await expect(await numberOf(canvas, id)).toHaveValue(value);
    }
  },
};

export const OfTheTemplate: Story = {
  name: "Of the template",
  beforeEach: () => backend(onNight()),
  play: async ({ canvas, userEvent }) => {
    await openView(canvas, userEvent);
    await expect(await numberOf(canvas, "cpu_warn")).toHaveValue("60");
    await expect(await numberOf(canvas, "cpu_warn")).toHaveAccessibleDescription(/Night Shift/);
  },
};

export const Yours: Story = {
  beforeEach: () => backend(onNight({ cpu_warn: 50, memory_warn: 88 })),
  play: async ({ canvas, userEvent }) => {
    await openView(canvas, userEvent);
    await expect(await numberOf(canvas, "cpu_warn")).toHaveValue("50");
    await expect(canvas.getByRole("button", { name: /\b60\b/ })).toBeVisible();
    await expect(canvas.getByRole("button", { name: /\b85\b/ })).toBeVisible();
  },
};

export const Moved: Story = {
  name: "One moved",
  beforeEach: () => backend(onNight({ cpu_warn: 90 })),
  play: async ({ canvas, userEvent }) => {
    await openView(canvas, userEvent);
    const alarm = await numberOf(canvas, "cpu_alarm");
    await expect(alarm).toHaveValue("91");
    await expect(alarm).toHaveAccessibleDescription(/Night Shift.*\b75\b/);
  },
};

export const Off: Story = {
  beforeEach: () => backend({ plugins: { off: true } }),
  play: async ({ canvas, userEvent }) => {
    await expect(await openView(canvas, userEvent)).not.toBeChecked();
  },
};

export const Stopped: Story = {
  beforeEach: () => backend({ plugins: { stopped: "outOfTime" } }),
  play: async ({ canvas, userEvent }) => {
    await expect(await openView(canvas, userEvent)).not.toBeChecked();
    await expect(canvas.getByText(plugins.stopped.en.outOfTime)).toBeVisible();
  },
};

export const InSpanish: Story = {
  name: "In Spanish",
  parameters: { language: "es" },
  beforeEach: () => backend(onNight({ memory_warn: 88 }), "es"),
  play: async ({ canvas, userEvent }) => {
    await openView(canvas, userEvent);
    await expect(await numberOf(canvas, "memory_warn", "es")).toHaveAccessibleDescription(/Tuyo/);
    await expect(canvas.getByRole("button", { name: "Volver a 85" })).toBeVisible();
    await expect(await numberOf(canvas, "cpu_warn", "es")).toHaveAccessibleDescription(/De Night Shift/);
  },
};

export const TakingItAwayAsksForIt: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => backend(onNight({ cpu_warn: 50 })),
  play: async ({ canvas, userEvent }) => {
    await openView(canvas, userEvent);
    await userEvent.click(canvas.getByRole("button", { name: /\b60\b/ }));
    await expect(await numberOf(canvas, "cpu_warn")).toHaveValue("60");
    const asked = mocked(invoke).mock.calls.filter(([cmd]) => cmd === "set_plugin_setting");
    await expect(asked).toEqual([["set_plugin_setting", { id: "performance-meter", setting: "cpu_warn", value: null, keep: true }]]);
  },
};
