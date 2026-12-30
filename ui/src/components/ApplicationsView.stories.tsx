import type { Meta, StoryObj } from "@storybook/react-vite";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { expect, mocked, waitFor, within } from "storybook/test";

import {
  type FakeApplication,
  type FakeApplications,
  fakeSetup,
  type FakeTemplate,
  fakeWindow,
} from "../../e2e/fakeBackend";
import type { OpenApplication } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import { SettingsApp } from "./App";
import { saying } from "../testing/saying";

const RAID: FakeTemplate = { key: "raid.yaml", label: "raid" };
const WORK: FakeTemplate = { key: "work.yaml", label: "work" };
const BROKEN: FakeTemplate = {
  key: "broken.yaml",
  label: "broken (invalid)",
  refuse: "components `a` and `b` share a cell on page main",
};

const ENSHROUDED: OpenApplication = { program: "enshrouded.exe", name: "Enshrouded", title: "Enshrouded - Flameborn" };
const NOTEPAD: OpenApplication = { program: "notepad.exe", name: "Notepad", title: "notes.txt - Notepad" };

const THREE: FakeApplication[] = [
  { program: "enshrouded.exe", name: "Enshrouded", template: "raid.yaml" },
  { program: "notepad.exe", name: "Notepad", template: "work.yaml" },
  { program: "mspaint.exe", name: "Paint", template: "builtin:features.yaml" },
];

/** What the fake backend puts on a window for `@tauri-apps/api`. */
type Internals = {
  invoke: (cmd: string, args?: unknown) => Promise<unknown>;
  transformCallback: (callback: (payload: unknown) => void) => number;
};

/** The fake backend of the e2e tests under the mocks of Tauri, with `applications` and the templates `user`. */
function backend(applications: Partial<FakeApplications> = {}, user: FakeTemplate[] = [RAID, WORK]) {
  const fake: Record<string, unknown> = {};
  fakeWindow(fakeSetup({ applications, templates: { user } }), fake);
  const rust = fake.__TAURI_INTERNALS__ as Internals;
  mocked(invoke).mockImplementation((cmd: string, args?: unknown) => rust.invoke(cmd, args));
  mocked(listen).mockImplementation(async (event, handler) => {
    const id = rust.transformCallback(handler as (payload: unknown) => void);
    await rust.invoke("plugin:event|listen", { event, handler: id });
    return () => void rust.invoke("plugin:event|unlisten", { eventId: id });
  });
}

type Canvas = Pick<ReturnType<typeof within>, "findByRole">;
type User = { click: (element: Element) => Promise<void> };

/** Goes to the applications by the menu, and gives their view. */
async function openView(canvas: Canvas, userEvent: User) {
  await userEvent.click(await canvas.findByRole("button", { name: "Applications" }));
  return within(await canvas.findByRole("region", { name: "Applications" }));
}
type View = Awaited<ReturnType<typeof openView>>;

/** Opens what adds one, and gives it. */
async function openAdding(view: View, userEvent: User) {
  await userEvent.click(await view.findByRole("button", { name: "Add application…" }));
  return within(await view.findByRole("group", { name: "Add an application" }));
}

const templateFor = (view: View, name: string) =>
  view.findByRole<HTMLSelectElement>("combobox", { name: `Template for ${name}` });

/** The text of the option a `select` shows. */
const shown = (select: HTMLSelectElement) => select.selectedOptions[0]?.text;

/** What the row of one without a template says. */
const CHOOSE = "Choose a template to add it";

/** The applications in the list, by what names their templates. */
const listed = (view: View) =>
  within(view.getByRole("list", { name: "Applications with a template" })).getAllByRole("listitem");

/** Every change of the applications the window asked for, in order. */
const asked = () =>
  mocked(invoke).mock.calls.filter(([cmd]) => cmd === "set_application" || cmd === "remove_application");

const EMPTY = "Pick a template for a game or an application, and it comes up when you are using it.";
const LAUNCHER = "Started from a launcher? Open the game first and pick it here, not the launcher.";

const meta = {
  title: "Views/ApplicationsView",
  // The whole window, as it opens: ApplicationsView is what `Applications` of
  // its menu shows, and a change that is refused is told at its foot.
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

export const NoApplications: Story = {
  name: "Empty",
  play: async ({ canvas, userEvent }) => {
    const view = await openView(canvas, userEvent);
    await expect(await view.findByText(EMPTY)).toBeVisible();
    await expect(view.queryByRole("list")).toBeNull();
    await expect(view.getByRole("button", { name: "Add application…" })).toBeEnabled();
  },
};

export const ThreeApplications: Story = {
  name: "Three applications",
  beforeEach: () => backend({ saved: THREE }),
  play: async ({ canvas, userEvent }) => {
    const view = await openView(canvas, userEvent);
    await expect(shown(await templateFor(view, "Enshrouded"))).toBe("raid");
    await expect(shown(await templateFor(view, "Notepad"))).toBe("work");
    await expect(shown(await templateFor(view, "Paint"))).toBe("Features");
    const rows = listed(view);
    await expect(rows).toHaveLength(3);
    for (const [index, { name, program }] of THREE.entries()) {
      const row = within(rows[index]);
      await expect(row.getByText(name)).toBeVisible();
      await expect(row.getByText(program)).toBeVisible();
      await expect(row.getByRole("button", { name: `Remove ${name}` })).toBeVisible();
    }
    await expect(view.queryByText(EMPTY)).toBeNull();
    await expect(asked()).toEqual([]);
  },
};

export const OneWithAProblem: Story = {
  name: "With a problem",
  beforeEach: () =>
    backend({ saved: [{ ...THREE[0], template: "broken.yaml" }, { ...THREE[1], template: "old.yaml" }, THREE[2]] }, [
      BROKEN,
      RAID,
    ]),
  play: async ({ canvas, userEvent }) => {
    const view = await openView(canvas, userEvent);
    const broken = await templateFor(view, "Enshrouded");
    await expect(shown(broken)).toBe("broken (invalid)");
    await expect(broken).toHaveAccessibleDescription("components a and b share a cell on page main");
    // One that left its folder is shown as the one it has, and cannot be chosen again.
    const gone = await templateFor(view, "Notepad");
    await expect(gone).toHaveAccessibleDescription("old is no longer in its folder");
    await expect(shown(gone)).toBe("old");
    await expect(gone.selectedOptions[0]).toBeDisabled();
    await expect(await templateFor(view, "Paint")).not.toHaveAccessibleDescription();
    for (const [index, why] of ["components a and b share a cell on page main", "old is no longer in its folder"].entries()) {
      await expect(within(listed(view)[index]).getByText(saying(why))).toBeVisible();
    }
    await expect(canvas.queryByRole("alert")).toBeNull();
  },
};

export const AddingAnApplication: Story = {
  name: "Adding one",
  beforeEach: () => backend({ saved: [THREE[1]], open: [ENSHROUDED, NOTEPAD] }),
  play: async ({ canvas, userEvent }) => {
    const view = await openView(canvas, userEvent);
    const adding = await openAdding(view, userEvent);
    const enshrouded = await adding.findByRole("button", {
      name: "Enshrouded, Enshrouded - Flameborn, enshrouded.exe",
    });
    await waitFor(() => expect(enshrouded).toHaveFocus());
    // The one in the list is not offered again.
    await expect(adding.getAllByRole("button")).toHaveLength(3);
    await expect(adding.getByRole("button", { name: "Choose a file…" })).toBeVisible();
    await expect(adding.getByRole("button", { name: "Cancel" })).toBeVisible();
    await expect(adding.getByText(LAUNCHER)).toBeVisible();
    await expect(adding.queryByText("No other application is open.")).toBeNull();
  },
};

export const AddingWithNothingOpen: Story = {
  name: "Nothing open",
  play: async ({ canvas, userEvent }) => {
    const adding = await openAdding(await openView(canvas, userEvent), userEvent);
    await expect(await adding.findByText("No other application is open.")).toBeVisible();
    await expect(adding.getByText(LAUNCHER)).toBeVisible();
    const [first, second, ...rest] = adding.getAllByRole("button");
    await expect([first.textContent, second.textContent]).toEqual(["Choose a file…", "Cancel"]);
    await expect(rest).toEqual([]);
    await waitFor(() => expect(first).toHaveFocus());
  },
};

export const WaitingForItsTemplate: Story = {
  name: "Without template yet",
  beforeEach: () => backend({ saved: [THREE[1]], open: [ENSHROUDED] }),
  play: async ({ canvas, userEvent }) => {
    const view = await openView(canvas, userEvent);
    const adding = await openAdding(view, userEvent);
    await userEvent.click(await adding.findByRole("button", { name: /^Enshrouded, / }));
    const select = await templateFor(view, "Enshrouded");
    await expect(listed(view).at(-1)).toContainElement(select);
    await expect(select).toHaveFocus();
    await expect(shown(select)).toBe("Choose a template…");
    await expect(select).toHaveValue("");
    await expect(select.selectedOptions[0]).toBeDisabled();
    await expect(view.queryByRole("group", { name: "Add an application" })).toBeNull();
    const [saved, waiting] = listed(view);
    await expect(waiting).toHaveAttribute("data-pending");
    await expect(saved).not.toHaveAttribute("data-pending");
    await expect(within(waiting).getByText(CHOOSE)).toBeVisible();
    await expect(select).toHaveAccessibleDescription(CHOOSE);
    // The only ways out are its template and going back.
    await expect(within(waiting).getByRole("button", { name: "Back" })).toBeVisible();
    await expect(within(waiting).getAllByRole("button")).toHaveLength(1);
    await expect(within(saved).getByRole("button", { name: "Remove Notepad" })).toBeVisible();
    await expect(view.queryByRole("button", { name: "Add application…" })).toBeNull();
    await expect(asked()).toEqual([]);
  },
};

export const AnInvalidFile: Story = {
  name: "Invalid file",
  beforeEach: () => backend({ error: "applications.json: expected `,` or `]` at line 3 column 5" }),
  play: async ({ canvas, userEvent }) => {
    const view = await openView(canvas, userEvent);
    await expect(
      await view.findByText(saying("applications.json: expected , or ] at line 3 column 5")),
    ).toBeVisible();
    await expect(view.getByRole("button", { name: "Add application…" })).toBeDisabled();
    await expect(view.queryByRole("list")).toBeNull();
  },
};

const LONG = "GAMES" + " MAMMOTH WARBAND WOW MAIN".repeat(3);

export const ALongName: Story = {
  name: "Long name",
  beforeEach: () => backend({ saved: [{ ...THREE[0], name: LONG }, THREE[1]] }),
  play: async ({ canvas, userEvent }) => {
    await expect(LONG).toHaveLength(80);
    const view = await openView(canvas, userEvent);
    const [select, remove] = [
      await templateFor(view, LONG),
      view.getByRole("button", { name: `Remove ${LONG}` }),
    ].map((element) => element.getBoundingClientRect());
    const around = (await canvas.findByRole("region", { name: "Applications" })).getBoundingClientRect();
    for (const box of [select, remove]) {
      await expect(box.left).toBeGreaterThanOrEqual(around.left);
      await expect(box.right).toBeLessThanOrEqual(around.right);
    }
  },
};

export const ALongNameWithoutTemplate: Story = {
  name: "Long name waiting",
  beforeEach: () => backend({ saved: [THREE[1]], open: [{ ...ENSHROUDED, name: LONG, title: LONG }] }),
  play: async ({ canvas, userEvent }) => {
    const view = await openView(canvas, userEvent);
    const adding = await openAdding(view, userEvent);
    await userEvent.click(await adding.findByRole("button", { name: /^GAMES MAMMOTH/ }));
    const select = await templateFor(view, LONG);
    const row = within(listed(view)[1]);
    const region = await canvas.findByRole("region", { name: "Applications" });
    const around = region.getBoundingClientRect();
    for (const element of [select, row.getByRole("button", { name: "Back" }), row.getByText(LONG), row.getByText(CHOOSE)]) {
      const box = element.getBoundingClientRect();
      await expect(box.left).toBeGreaterThanOrEqual(around.left);
      await expect(box.right).toBeLessThanOrEqual(around.right);
      await expect(element.scrollWidth).toBeLessThanOrEqual(Math.ceil(box.width));
    }
    await expect(region.scrollWidth).toBe(region.clientWidth);
  },
};

export const ARefusedChangeSaysWhy: Story = {
  name: "Refused change",
  beforeEach: () => backend({ saved: THREE, refuse: "applications.json could not be written: access is denied" }),
  play: async ({ canvas, userEvent }) => {
    const view = await openView(canvas, userEvent);
    const select = await templateFor(view, "Notepad");
    await userEvent.selectOptions(select, "raid");
    const alert = await canvas.findByRole("alert");
    await expect(alert).toHaveTextContent("applications.json could not be written: access is denied");
    // At the foot, out of the view.
    await expect(alert.closest("section, [role=region]")).toBeNull();
    await waitFor(() => expect(shown(select)).toBe("work"));
    await expect(listed(view)).toHaveLength(3);
  },
};

export const ChoosingATemplateCallsSet: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => backend({ saved: THREE }),
  play: async ({ canvas, userEvent }) => {
    const view = await openView(canvas, userEvent);
    const select = await templateFor(view, "Notepad");
    await userEvent.selectOptions(select, "raid");
    await waitFor(() =>
      expect(asked()).toEqual([["set_application", { program: "notepad.exe", name: "Notepad", template: "raid.yaml" }]]),
    );
    await waitFor(async () => expect(shown(await templateFor(view, "Notepad"))).toBe("raid"));
    await expect(canvas.queryByRole("alert")).toBeNull();
  },
};

export const RemovingOneCallsRemove: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => backend({ saved: THREE }),
  play: async ({ canvas, userEvent }) => {
    const view = await openView(canvas, userEvent);
    await userEvent.click(await view.findByRole("button", { name: "Remove Notepad" }));
    await waitFor(() => expect(asked()).toEqual([["remove_application", { program: "notepad.exe" }]]));
    await waitFor(() => expect(listed(view)).toHaveLength(2));
    await expect(view.queryByRole("combobox", { name: "Template for Notepad" })).toBeNull();
    await waitFor(() => expect(view.getByRole("button", { name: "Remove Paint" })).toHaveFocus());
  },
};

// In Spanish: what the window says, with the names of the templates and the applications as they are.

/** Goes to the applications by the menu in Spanish, and gives their view. */
async function openInSpanish(canvas: Canvas, userEvent: User) {
  await userEvent.click(await canvas.findByRole("button", { name: "Aplicaciones" }));
  return within(await canvas.findByRole("region", { name: "Aplicaciones" }));
}

/** The rows of the applications, in Spanish. */
const listedInSpanish = (view: View) =>
  within(view.getByRole("list", { name: "Aplicaciones con plantilla" })).getAllByRole("listitem");

export const EmptyInSpanish: Story = {
  name: "Empty in Spanish",
  parameters: { language: "es" },
  play: async ({ canvas, userEvent }) => {
    const view = await openInSpanish(canvas, userEvent);
    await expect(
      await view.findByText("Elige una plantilla para un juego o una aplicación, y aparecerá cuando la uses."),
    ).toBeVisible();
    await expect(view.getAllByRole("button").map((button) => button.textContent)).toEqual(["Añadir aplicación…"]);
  },
};

export const ThreeInSpanish: Story = {
  name: "Three in Spanish",
  parameters: { language: "es" },
  beforeEach: () => backend({ saved: THREE }),
  play: async ({ canvas, userEvent }) => {
    const view = await openInSpanish(canvas, userEvent);
    await waitFor(() => expect(listedInSpanish(view)).toHaveLength(3));
    for (const [index, { name, program }] of THREE.entries()) {
      const row = within(listedInSpanish(view)[index]);
      await expect(row.getByText(program)).toBeVisible();
      const select = row.getByRole<HTMLSelectElement>("combobox", { name: `Plantilla para ${name}` });
      await expect(shown(select)).toBe(["raid", "work", "Features"][index]);
      const groups = [...select.querySelectorAll("optgroup")].map(({ label }) => label);
      await expect(groups).toEqual(["Incluidas", "Mis plantillas"]);
      await expect(row.getByRole("button", { name: `Quitar ${name}` })).toHaveTextContent(/^Quitar$/);
    }
  },
};

export const AddingInSpanish: Story = {
  name: "Adding in Spanish",
  parameters: { language: "es" },
  beforeEach: () => backend({ saved: [THREE[1]], open: [ENSHROUDED, NOTEPAD] }),
  play: async ({ canvas, userEvent }) => {
    const view = await openInSpanish(canvas, userEvent);
    await userEvent.click(await view.findByRole("button", { name: "Añadir aplicación…" }));
    const adding = within(await view.findByRole("group", { name: "Añadir una aplicación" }));
    await expect(
      await adding.findByRole("button", { name: "Enshrouded, Enshrouded - Flameborn, enshrouded.exe" }),
    ).toBeVisible();
    await expect(
      adding.getByText("¿Se abre desde un lanzador? Abre primero el juego y elígelo aquí, no el lanzador."),
    ).toBeVisible();
    await expect(adding.getAllByRole("button").slice(1).map((button) => button.textContent)).toEqual([
      "Elegir un archivo…",
      "Cancelar",
    ]);
  },
};

export const WaitingInSpanish: Story = {
  name: "Waiting in Spanish",
  parameters: { language: "es" },
  beforeEach: () => backend({ saved: [THREE[1]], open: [ENSHROUDED] }),
  play: async ({ canvas, userEvent }) => {
    const view = await openInSpanish(canvas, userEvent);
    await userEvent.click(await view.findByRole("button", { name: "Añadir aplicación…" }));
    await userEvent.click(await view.findByRole("button", { name: /^Enshrouded, / }));
    const select = await view.findByRole<HTMLSelectElement>("combobox", { name: "Plantilla para Enshrouded" });
    await expect(shown(select)).toBe("Elige una plantilla…");
    await expect(select).toHaveAccessibleDescription("Elige una plantilla para añadir la aplicación");
    const waiting = within(listedInSpanish(view)[1]);
    await expect(waiting.getAllByRole("button").map((button) => button.textContent)).toEqual(["Volver"]);
  },
};

export const ProblemInSpanish: Story = {
  name: "Problem in Spanish",
  parameters: { language: "es" },
  // Why it is not on the panel comes from Rust, already in the language of the window.
  beforeEach: () =>
    backend({ saved: [{ ...THREE[0], template: "broken.yaml" }, THREE[1]] }, [
      { key: "broken.yaml", label: "broken (no válida)", refuse: { message: "falta `id` en `/pages/0`", original: "missing `id`" } },
      WORK,
    ]),
  play: async ({ canvas, userEvent }) => {
    const view = await openInSpanish(canvas, userEvent);
    const broken = await view.findByRole<HTMLSelectElement>("combobox", { name: "Plantilla para Enshrouded" });
    await expect(shown(broken)).toBe("broken (no válida)");
    await expect(broken).toHaveAccessibleDescription("falta id en /pages/0 (missing id)");
    await expect(view.getByText(saying("falta id en /pages/0 (missing id)"))).toBeVisible();
    await expect(
      view.getByRole("combobox", { name: "Plantilla para Notepad" }),
    ).not.toHaveAccessibleDescription();
  },
};
