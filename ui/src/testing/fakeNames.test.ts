import { expect, test } from "vitest";

import { fakeSetup, fakeWindow } from "../../e2e/fakeBackend";
import type { EditButton, EditProblem, EditTemplate } from "../adapters/panelApi";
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
