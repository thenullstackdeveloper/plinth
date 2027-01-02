import { expect, test } from "vitest";

import { fakeSetup, fakeWindow } from "../../e2e/fakeBackend";
import type { EditButton, EditProblem, EditTemplate, LooksDto } from "../adapters/panelApi";
import answered from "./fixtures/editor-widget-looks.json";

const OPENED = answered.opened as unknown as EditTemplate;
type Invoke = (cmd: string, args: unknown) => Promise<unknown>;

/** What the fake says of `template` with `its` in the button `id`, once it was opened with `before` in it. */
async function checked(id: string, before: Partial<EditButton>, its: Partial<EditButton>) {
  const withIts = (template: EditTemplate, its: Partial<EditButton>): EditTemplate => ({ ...template, buttons: template.buttons.map((button) => (button.id === id ? { ...button, ...its } : button)) });
  const w: Record<string, unknown> = {};
  fakeWindow(fakeSetup({ editor: { template: withIts(OPENED, before) } }), w);
  const { invoke } = (w as { __TAURI_INTERNALS__: { invoke: Invoke } }).__TAURI_INTERNALS__;
  const { key, revision, template } = (await invoke("open_editor", {})) as { key: string; revision: number; template: EditTemplate };
  const problem = (await invoke("check_edit", { key, revision, base: revision, draft: withIts(template, its) })) as EditProblem | null;
  return problem?.reason ?? null;
}

// As `named_and_with_an_action` of `editor.rs`.
test("the fake asks for the name of a widget as Rust does: of one that loses it or is made a widget, and not of one that had none", async () => {
  const radar = OPENED.buttons.find(({ id }) => id === "radar")!;
  const bar = { ...radar.widget!, look: "bar" };
  expect(await checked("radar", { label: "" }, { widget: bar })).toBeNull();
  expect(await checked("radar", {}, { label: "" })).toBe("no-name");
  expect(await checked("radar", { label: "" }, { label: "  " })).toBe("no-name");
  expect(await checked("map", { label: "" }, { widget: bar, shows: true })).toBe("no-name");
});

// As `what_the_page_asks_of_a_look_is_answered` of `editor/tests/widgets/looks.rs`.
test("the fake says that a colour is over a picture when Rust does", async () => {
  const picks = Array.from({ length: 7 }, (_, at) => ({ name: `${at}.svg`, uri: `data:${at}`, width: 8, height: 8 }));
  const asked = answered.asked as unknown as { name: string; draft: EditTemplate; widgetColours: NonNullable<LooksDto["widgetColours"]> }[];
  const overIn = (all: NonNullable<LooksDto["widgetColours"]>) => Object.keys(all).filter((id) => all[id].overImage === true);
  expect(asked.filter(({ widgetColours }) => overIn(widgetColours).length > 0).map(({ name }) => name)).toEqual(["a new glass"]);
  const w: Record<string, unknown> = {};
  fakeWindow(fakeSetup({ editor: { template: OPENED, picks } }), w);
  const { invoke } = (w as { __TAURI_INTERNALS__: { invoke: Invoke } }).__TAURI_INTERNALS__;
  for (const _ of picks) await invoke("pick_picture", { use: "image" });
  const { key, revision } = (await invoke("open_editor", {})) as { key: string; revision: number };
  for (const { name, draft, widgetColours } of asked) {
    const said = (await invoke("look_edit", { key, revision, base: revision, draft })) as LooksDto;
    expect(overIn(said.widgetColours ?? {}), name).toEqual(overIn(widgetColours));
  }
});
