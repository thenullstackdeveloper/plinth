import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import type { EditButton } from "../../adapters/panelApi";
import { useEditorStore } from "../../store/editorStore";
import { CATALOGUES, TextsProvider } from "../../texts";
import type { UiLanguage } from "../../texts/languages";
import { SaveBar } from "./SaveBar";

// What stops a template from being saved names the button it is in as the card, the list and the small panel do.

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => null) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));
afterEach(cleanup);

const { template } = DEFAULT_EDITOR;
const LOCK = template.buttons.find(({ id }) => id === "lock")!;
const QUIT: EditButton = { ...LOCK, id: "leave_now", label: "", tap: { kind: "app", action: "app.quit" } };

/** What the foot says, in `tag`, with `button` wrong. */
function said(tag: UiLanguage, button: EditButton): string {
  const problem = { message: "It is wrong.", original: null, reason: "wrong", button: button.id, face: null, gesture: null, step: null, place: null, folder: null };
  const wrong = { ...template, buttons: [button] };
  useEditorStore.setState({ ...useEditorStore.getInitialState(), editor: DEFAULT_EDITOR, saved: template, template: wrong, dirty: true, problem });
  render(
    <TextsProvider language={tag}>
      <SaveBar />
    </TextsProvider>,
  );
  const text = screen.getByRole("alert").textContent ?? "";
  cleanup();
  return text;
}

test.each(Object.keys(CATALOGUES) as UiLanguage[])("in %s a Quit without a name is called by its word", (tag) => {
  expect(said(tag, QUIT)).toMatch(new RegExp(`^${CATALOGUES[tag].panel.quit.confirm}: `));
  // Its own name goes first, and one that does not quit is called by its id.
  expect(said(tag, { ...QUIT, label: "Leave" })).toMatch(/^Leave: /);
  expect(said(tag, { ...LOCK, label: "" })).toMatch(/^lock: /);
});
