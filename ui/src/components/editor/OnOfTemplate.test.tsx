import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import type { EditButton, EditFace } from "../../adapters/panelApi";
import { NO_LOOK } from "../../look";
import { CATALOGUES, TextsProvider } from "../../texts";
import type { UiLanguage } from "../../texts/languages";
import { ButtonCard } from "./ButtonCard";

// Until the lock has something of its own for being on, what is on has the colours of the template: another colour of
// the button is not seen then, and what is said beside the states does not say that it is.

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => null) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));
afterEach(cleanup);

const { template, launchers } = DEFAULT_EDITOR;
const LOCK = template.buttons.find(({ id }) => id === "lock")!;
const ON: EditFace = { value: "on", label: null, labelLanguage: null, tap: null, look: { ...NO_LOOK, tone: "info" } };

/** What the card of `button` says, in the tab of its look, with its state `face` chosen. */
function said(tag: UiLanguage, button: EditButton, face: number | null): string {
  const { container } = render(
    <TextsProvider language={tag}>
      <ButtonCard template={template} button={button} face={face} image={undefined} launchers={launchers} readOnly={false} onChange={() => {}} onCopy={() => {}} onRemove={() => {}} />
    </TextsProvider>,
  );
  fireEvent.click(screen.getAllByRole("tab").at(-1)!);
  const text = container.textContent ?? "";
  cleanup();
  return text;
}

const capital = (text: string) => text.charAt(0).toLocaleUpperCase() + text.slice(1);

test.each(Object.keys(CATALOGUES) as UiLanguage[])("in %s it says whose colours are those of on", (tag) => {
  const { editor: say } = CATALOGUES[tag];
  const on = capital(say.stateOn);
  const mouse: EditButton = { ...LOCK, tap: { kind: "app", action: "app.toggle_mouse_guard" } };
  for (const bare of [LOCK, mouse]) {
    expect(said(tag, bare, null)).toContain(say.alsoButColours(on));
    expect(said(tag, bare, null)).not.toContain(say.alsoChanges(on));
    expect(said(tag, bare, 0)).toContain(say.onOfTemplate);
    expect(said(tag, bare, 0)).not.toContain(say.lookOfState);
  }
  // Once it is written, though it is by hand and with nothing in it, the colours are those of the button.
  for (const written of [{ ...LOCK, shows: true, faces: [ON] }, { ...LOCK, shows: true }]) {
    expect(said(tag, written, null)).toContain(say.alsoChanges(on));
    expect(said(tag, written, 0)).not.toContain(say.onOfTemplate);
  }
});

/** `text` in small letters, and only its letters. */
const letters = (text: string) => text.toLocaleLowerCase().replace(/[^\p{L}]/gu, "");
/** What is said of a word that has another ending in the sentence: its start. */
const start = (word: string) => letters(word).slice(0, Math.max(2, letters(word).length - 1));

// Its colours are those of the template, but for the two that have no pair for what is on: they are the button's own.
test.each(Object.keys(CATALOGUES) as UiLanguage[])("in %s it says that the border and the shadow of the button stay", (tag) => {
  const { editor: say } = CATALOGUES[tag];
  for (const part of ["border", "shadow"] as const) expect(letters(say.onOfTemplate)).toContain(start(say.colourNames[part]));
  expect(letters(say.onOfTemplate)).toContain(start(say.colours));
});
