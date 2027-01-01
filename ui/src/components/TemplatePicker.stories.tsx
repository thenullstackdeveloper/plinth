import type { Meta, StoryObj } from "@storybook/react-vite";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { expect, mocked, waitFor, within } from "storybook/test";

import type { Display, DisplaySettings, TemplateChoice, TemplateError, TemplateList } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import defaultTheme from "../testing/fixtures/themes/default.json";
import { named } from "../testing/templates";
import { component, viewWith } from "../testing/views";
import { SettingsApp } from "./App";
import { saying } from "../testing/saying";

const DISPLAY1 = "\\\\.\\DISPLAY1";

const display: Display = {
  id: DISPLAY1,
  name: "DISPLAY1",
  x: 0,
  y: 0,
  width: 1920,
  height: 1080,
  scale: 1,
  primary: true,
};

const desktop: TemplateChoice = named("builtin:desktop/", "Night Shift");
const features: TemplateChoice = named("builtin:features.yaml", "Features");
const raid: TemplateChoice = named("raid.yaml", "raid");
/** One of the user in a folder called as one of Plinth's. */
const ownDesktop: TemplateChoice = named("desktop/", "desktop/");
const broken: TemplateChoice = named("broken.yaml", "broken (invalid)");

/** What did not load before the window was open, and nobody has been told. */
let untold: TemplateError[] = [];

/** The templates the backend holds now: `set_template` changes the one on the panel. */
let templates: TemplateList;

/**
 * The backend as the Tauri commands answer: `list_templates` with Plinth's own
 * templates, `Night Shift` on the panel, and what `list` changes of it;
 * `set_template` puts the one chosen on the panel, or throws `refusal` when it
 * is given. The chosen display is `monitor`, or the window on the main one.
 */
function backend(list: Partial<TemplateList> = {}, monitor: string | null = null, refusal?: string) {
  templates = {
    active: desktop,
    app: null,
    waiting: null,
    locked: false,
    panelOff: false,
    question: null,
    builtin: [desktop, features],
    user: [],
    embedded: "Desktop",
    ...list,
  };
  const settings: DisplaySettings = {
    monitor,
    fullScreen: monitor !== null,
    keySize: "medium",
    keyInUse: "small",
    keysThatFit: ["small", "medium", "large"],
    templateSetsKeys: false,
    layout: "fill",
    motion: "always",
    movingPictures: "quality",
    keepMouseOff: true,
    keepWindowsOff: true,
    sidebarSide: "right",
    fitRows: 4,
    fitCols: 10,
    panelWidth: 900,
    panelHeight: 300,
    placed: { monitor: DISPLAY1, fullScreen: false },
    onScreen: !templates.panelOff,
  };
  mocked(invoke).mockImplementation(async (cmd: string, args?: unknown) => {
    if (cmd === "default_theme") return defaultTheme.vars;
    if (cmd === "list_displays") return [display];
    if (cmd === "display_settings") return settings;
    if (cmd === "render_state") return viewWith([[component("volume_up", "Volume up")]]);
    if (cmd === "template_images") return {};
    if (cmd === "template_checks") return { contrast: [], languages: [], widgets: [] };
    if (cmd === "list_templates") return templates;
    if (cmd === "startup_errors") return untold.splice(0);
    if (cmd === "list_applications") return { supported: false, applications: [], error: null };
    if (cmd === "set_template") {
      if (refusal !== undefined) throw refusal;
      const { key } = args as { key: string };
      const active = [...templates.builtin, ...templates.user].find((template) => template.key === key) ?? null;
      templates = { ...templates, active, waiting: null };
      return null;
    }
    throw new Error(`unexpected command ${cmd}`);
  });
}

const findPicker = async (canvas: Pick<ReturnType<typeof within>, "findByRole">) =>
  (await canvas.findByRole("combobox", { name: "Template" })) as HTMLSelectElement;

/** The text of the option the picker shows. */
const shown = (picker: HTMLSelectElement) => picker.selectedOptions[0]?.text;

/** The templates of the group `name`, as they are listed. */
const listed = (picker: HTMLSelectElement, name: string) =>
  within(within(picker).getByRole("group", { name })).getAllByRole<HTMLOptionElement>("option");

const texts = (options: HTMLOptionElement[]) => options.map((option) => option.text);

/** The keys the window asked for, in order. */
const asked = () =>
  mocked(invoke)
    .mock.calls.filter(([cmd]) => cmd === "set_template")
    .map(([, args]) => args);

const waitingLine = (canvasElement: HTMLElement) => canvasElement.querySelector(".settings-window__waiting");

/** The only line under the picker says exactly `text`, and is seen. */
async function expectLine(canvasElement: HTMLElement, text: string) {
  await waitFor(() => expect(waitingLine(canvasElement)?.textContent).toBe(text));
  await expect(canvasElement.querySelectorAll(".settings-window__waiting")).toHaveLength(1);
  await expect(waitingLine(canvasElement)).toBeVisible();
  await expect(waitingLine(canvasElement)!.closest(".settings-window__head")).not.toBeNull();
}

/** What Rust says of the templates from now on, told to the window as a press on the panel does. */
function fromThePanel(patch: Partial<TemplateList>) {
  templates = { ...templates, ...patch };
  for (const [event, handler] of mocked(listen).mock.calls) {
    if (event === "settings-changed") handler({ event, id: 1, payload: null });
  }
}

const meta = {
  title: "Views/TemplatePicker",
  // The whole window, as it opens: TemplatePicker is its head, and a template
  // that is refused is told at its foot.
  component: SettingsApp,
  parameters: { window: "settings" },
  beforeEach: () => {
    usePanelStore.setState(usePanelStore.getInitialState(), true);
    mocked(invoke).mockReset();
    mocked(listen).mockReset();
    mocked(listen).mockResolvedValue(() => {});
    untold = [];
    backend();
  },
} satisfies Meta<typeof SettingsApp>;

export default meta;
type Story = StoryObj<typeof meta>;

export const WithOwnTemplates: Story = {
  name: "With my templates",
  beforeEach: () => {
    backend({ active: raid, user: [ownDesktop, raid] });
  },
  play: async ({ canvas, canvasElement }) => {
    const picker = await findPicker(canvas);
    await expect(picker).toBeVisible();
    await expect(shown(picker)).toBe("raid");
    await expect(texts(listed(picker, "Built-in"))).toEqual(["Night Shift", "Features"]);
    await expect(texts(listed(picker, "My templates"))).toEqual(["desktop/", "raid"]);
    for (const option of within(picker).getAllByRole("option")) await expect(option).toBeEnabled();
    await expect(waitingLine(canvasElement)).toBeNull();
    // Shown, not chosen.
    await expect(asked()).toEqual([]);
  },
};

export const WithoutOwnTemplates: Story = {
  name: "Without my templates",
  play: async ({ canvas }) => {
    const picker = await findPicker(canvas);
    await expect(shown(picker)).toBe("Night Shift");
    const own = listed(picker, "My templates");
    await expect(texts(own)).toEqual(["(none)"]);
    await expect(own[0]).toBeDisabled();
  },
};

export const OneThatDoesNotLoad: Story = {
  name: "Invalid template",
  beforeEach: () => {
    backend({ user: [broken, raid] });
  },
  play: async ({ canvas }) => {
    const picker = await findPicker(canvas);
    const own = listed(picker, "My templates");
    await expect(texts(own)).toEqual(["broken (invalid)", "raid"]);
    // It can be chosen, to read why.
    await expect(own[0]).toBeEnabled();
    await expect(shown(picker)).toBe("Night Shift");
  },
};

export const TheActiveOneIsGone: Story = {
  name: "No longer there",
  beforeEach: () => {
    backend({ active: named("old.yaml", "old"), user: [raid] });
  },
  play: async ({ canvas }) => {
    const picker = await findPicker(canvas);
    await expect(shown(picker)).toBe("old");
    const [first, ...rest] = within(picker).getAllByRole<HTMLOptionElement>("option");
    await expect(first).toBe(picker.selectedOptions[0]);
    await expect(first).toBeDisabled();
    await expect(first.value).toBe("");
    await expect(texts(rest)).toEqual(["Night Shift", "Features", "raid"]);
  },
};

export const TheEmbeddedOne: Story = {
  name: "Embedded template",
  beforeEach: () => {
    // Its title is told by Rust, in the language of Plinth: here nobody can know it.
    backend({ active: null, builtin: [], user: [raid], embedded: "Escritorio" });
  },
  play: async ({ canvas, userEvent }) => {
    const picker = await findPicker(canvas);
    await expect(shown(picker)).toBe("Escritorio");
    await expect(picker.selectedOptions[0]).toBeDisabled();
    await expect(picker.options[0]).toBe(picker.selectedOptions[0]);
    // Another one can take its place, and then it is not listed.
    await userEvent.selectOptions(picker, "raid");
    await waitFor(() => expect(shown(picker)).toBe("raid"));
    await expect(within(picker).queryByRole("option", { name: "Escritorio" })).toBeNull();
  },
};

export const WaitingForItsDisplay: Story = {
  name: "Its display missing",
  beforeEach: () => {
    backend({ waiting: raid, user: [raid] }, "\\\\.\\DISPLAY6");
  },
  play: async ({ canvas, canvasElement }) => {
    const picker = await findPicker(canvas);
    await expect(shown(picker)).toBe("Night Shift");
    const line = await canvas.findByText(saying("raid comes back with its display."));
    await expect(line).toBeVisible();
    // Beside the picker, in the head of the window.
    await expect(line.closest(".settings-window__waiting")).not.toBeNull();
    await expect(line.closest(".settings-window__head")).toBe(picker.closest(".settings-window__head"));
    await expect(canvasElement.querySelectorAll(".settings-window__waiting")).toHaveLength(1);
  },
};

export const WaitingThoughItsDisplayIsThere: Story = {
  name: "Does not fit",
  beforeEach: () => {
    backend({ waiting: raid, user: [{ ...raid, label: "raid (invalid)" }] }, DISPLAY1);
  },
  play: async ({ canvas }) => {
    await expect(shown(await findPicker(canvas))).toBe("Night Shift");
    await expect(await canvas.findByText(saying("raid is not on the panel: it does not load or fit."))).toBeVisible();
    await expect(canvas.queryByText(/comes back with its display/)).toBeNull();
  },
};

/** The user's own waits because an application has another there, and it says when it is back. */
export const AnApplicationHasItsOwn: Story = {
  name: "For an application",
  beforeEach: () => {
    backend({ active: raid, app: "Enshrouded", waiting: desktop, user: [raid] });
  },
  play: async ({ canvas, canvasElement }) => {
    const picker = await findPicker(canvas);
    await expect(shown(picker)).toBe("raid");
    await expect(picker).toBeEnabled();
    await expectLine(canvasElement, "Enshrouded is in use. Night Shift comes back when you leave it.");
  },
};

export const AnApplicationWithTheChosenOne: Story = {
  name: "Same as mine",
  beforeEach: () => {
    backend({ active: raid, app: "Enshrouded", user: [raid] });
  },
  play: async ({ canvas, canvasElement }) => {
    await expect(shown(await findPicker(canvas))).toBe("raid");
    // Nothing comes back when it is left: it is there already.
    await expectLine(canvasElement, "Enshrouded is in use.");
  },
};

export const AskedOnThePanel: Story = {
  name: "An open question",
  beforeEach: () => {
    backend({ active: features, app: "Enshrouded", waiting: desktop, question: raid, user: [raid] });
  },
  play: async ({ canvas, canvasElement }) => {
    const picker = await findPicker(canvas);
    // The one on the panel, not the one asked for.
    await expect(shown(picker)).toBe("Features");
    await expect(picker).toBeEnabled();
    await expectLine(canvasElement, "Answer on the panel: change to raid?");

    // Answered there, it says again what rules.
    fromThePanel({ question: null });
    await expectLine(canvasElement, "Enshrouded is in use. Night Shift comes back when you leave it.");
    await expect(asked()).toEqual([]);
  },
};

export const LockedPanel: Story = {
  name: "Locked panel",
  beforeEach: () => {
    // Whatever else there is to say, only the lock is told.
    backend({ active: raid, app: "Enshrouded", waiting: desktop, question: features, locked: true, user: [raid] });
  },
  play: async ({ canvas, canvasElement }) => {
    const picker = await findPicker(canvas);
    await expect(picker).toBeDisabled();
    await expect(shown(picker)).toBe("raid");
    await expectLine(canvasElement, "Panel locked: unlock it to change template");
  },
};

export const UnlockingLetsItChange: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend({ locked: true, user: [raid] });
  },
  play: async ({ canvas, canvasElement, userEvent }) => {
    const picker = await findPicker(canvas);
    // Without an application too.
    await expect(picker).toBeDisabled();
    await expectLine(canvasElement, "Panel locked: unlock it to change template");

    fromThePanel({ locked: false });
    await waitFor(() => expect(picker).toBeEnabled());
    await expect(waitingLine(canvasElement)).toBeNull();
    await userEvent.selectOptions(picker, "raid");
    await waitFor(() => expect(asked()).toEqual([{ key: "raid.yaml" }]));
    await waitFor(() => expect(shown(picker)).toBe("raid"));

    fromThePanel({ locked: true });
    await waitFor(() => expect(picker).toBeDisabled());
    await expect(shown(picker)).toBe("raid");
    await expectLine(canvasElement, "Panel locked: unlock it to change template");
  },
};

export const ARefusedTemplateSaysWhy: Story = {
  name: "Refused template",
  beforeEach: () => {
    backend({ user: [broken] }, null, "`broken` did not load: components `a` and `b` share a cell on page main");
  },
  play: async ({ canvas, canvasElement, userEvent }) => {
    const picker = await findPicker(canvas);
    await userEvent.selectOptions(picker, "broken (invalid)");
    const alert = await canvas.findByRole("alert");
    await expect(alert).toHaveTextContent("broken did not load: components a and b share a cell on page main");
    // At the foot, under everything.
    const body = canvasElement.querySelector(".settings-window__body")!.getBoundingClientRect();
    await expect(alert.getBoundingClientRect().top).toBeGreaterThanOrEqual(body.bottom - 0.5);
    await expect(asked()).toEqual([{ key: "broken.yaml" }]);
    await waitFor(() => expect(shown(picker)).toBe("Night Shift"));
    await expect(picker).toBeEnabled();
  },
};

export const ChoosingATemplateCallsSet: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend({ user: [ownDesktop, raid] });
  },
  play: async ({ canvas, userEvent }) => {
    const picker = await findPicker(canvas);
    // Two have the same name: the key says which.
    await userEvent.selectOptions(picker, listed(picker, "My templates")[0]);
    await waitFor(() => expect(asked()).toEqual([{ key: "desktop/" }]));
    await waitFor(() => expect(picker.selectedOptions[0]).toBe(listed(picker, "My templates")[0]));
    await waitFor(() => expect(picker).not.toHaveAttribute("aria-busy", "true"));

    await userEvent.selectOptions(picker, listed(picker, "Built-in")[1]);
    await waitFor(() => expect(asked()).toEqual([{ key: "desktop/" }, { key: "builtin:features.yaml" }]));
    await waitFor(() => expect(shown(picker)).toBe("Features"));
    await expect(canvas.queryByRole("alert")).toBeNull();
  },
};

const WRONG = { message: "It needs 7 rows and there are 4.", original: null };

/** With the panel off no application has its own there: if it is not what is ready, it cannot be. */
export const RefusedWithThePanelOff: Story = {
  name: "Refused, panel off",
  beforeEach: () => {
    // What waits is only named: the list says what is wrong with each one.
    backend({ panelOff: true, waiting: raid, user: [{ ...raid, label: "raid (invalid)", problem: WRONG }] }, DISPLAY1);
  },
  play: async ({ canvas, canvasElement }) => {
    await expect(shown(await findPicker(canvas))).toBe("Night Shift");
    await waitFor(() => expect(waitingLine(canvasElement)).toHaveTextContent(/^raid\b.*\bdoes not load or fit\b/));
  },
};

/** The one of an application was there as the panel was taken off: the chosen one is all right. */
export const WaitingWithThePanelOff: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend({ active: features, app: "Enshrouded", panelOff: true, waiting: raid, user: [raid] }, DISPLAY1);
  },
  play: async ({ canvas, canvasElement }) => {
    await expect(shown(await findPicker(canvas))).toBe("Features");
    await expect(waitingLine(canvasElement)).toBeNull();
  },
};

/** What Rust tells of a template picked in the tray, or of `launchers.json`, that did not load. */
function didNotLoad(error: TemplateError) {
  for (const [event, handler] of mocked(listen).mock.calls) {
    if (event === "template-error") handler({ event, id: 1, payload: error });
  }
}

/** Nobody sees the panel, which tells it when it is there. */
export const AFailureInTheTrayWithThePanelOff: Story = {
  name: "Failure, panel off",
  beforeEach: () => backend({ panelOff: true, user: [broken] }),
  play: async ({ canvas }) => {
    await findPicker(canvas);
    for (const name of ["broken", "launchers.json"]) {
      didNotLoad({ name, ...WRONG });
      await waitFor(() => expect(canvas.getByRole("alert")).toHaveTextContent(name));
      await expect(canvas.getByRole("alert")).toHaveTextContent(WRONG.message);
    }
  },
};

export const AFailureInTheTrayIsToldOnThePanel: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend({ user: [broken] });
    // Not for this window either: the panel asks for it.
    untold = [{ name: "broken", ...WRONG }];
  },
  play: async ({ canvas }) => {
    const picker = await findPicker(canvas);
    didNotLoad({ name: "broken", ...WRONG });
    // Another answer from Rust, so that whatever came of that has been drawn.
    fromThePanel({ active: features });
    await waitFor(() => expect(shown(picker)).toBe("Features"));
    await expect(canvas.queryByRole("alert")).toBeNull();
    await expect(untold).toHaveLength(1);
  },
};

/** It failed with this window closed: it says so as it opens. */
export const AFailureFromBeforeItWasOpen: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend({ panelOff: true, user: [broken] });
    untold = [{ name: "broken", ...WRONG }];
  },
  play: async ({ canvas }) => {
    const alert = await canvas.findByRole("alert");
    await expect(alert).toHaveTextContent("broken");
    await expect(alert).toHaveTextContent(WRONG.message);
  },
};

/** With the panel off nobody else tells what did not load as Plinth started: the template and the launchers. */
export const EveryFailureOfTheStart: Story = {
  name: "Failures at start",
  beforeEach: () => {
    backend({ panelOff: true, user: [broken] });
    untold = [
      { name: "broken", ...WRONG },
      { name: "launchers.json", message: "line 3: expected a list", original: null },
    ];
  },
  play: async ({ canvas }) => {
    await findPicker(canvas);
    for (const said of ["broken", WRONG.message, "launchers.json", "line 3: expected a list"]) {
      await waitFor(() => expect(canvas.getByRole("alert")).toHaveTextContent(said));
    }
    // All at once: the last one did not take the place of the first.
    await expect(canvas.getByRole("alert")).toHaveTextContent("broken");
    await expect(untold).toEqual([]);
  },
};
