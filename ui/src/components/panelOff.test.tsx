import { invoke } from "@tauri-apps/api/core";
import { cleanup, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import { DEFAULT_EDITOR } from "../../e2e/fakeBackend";
import { useEditorStore } from "../store/editorStore";
import { asRead } from "../testing/saying";
import { named } from "../testing/templates";
import { CATALOGUES, TextsProvider } from "../texts";
import type { UiLanguage } from "../texts/languages";
import { SaveBar } from "./editor/SaveBar";
import { DeleteDialog } from "./library/DeleteDialog";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const LANGUAGES = Object.keys(CATALOGUES) as UiLanguage[];

beforeEach(() => {
  vi.mocked(invoke).mockResolvedValue(undefined);
  // jsdom has no dialogs.
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
  };
});

/** What the foot of the buttons says of the changes to one of Plinth. */
function footOf(language: UiLanguage, isPanelOff: boolean) {
  const { template } = DEFAULT_EDITOR;
  useEditorStore.setState({
    ...useEditorStore.getInitialState(),
    editor: { ...DEFAULT_EDITOR, own: false, copyName: "Mist 2" },
    saved: template,
    template: { ...template, longPressMs: template.longPressMs + 1 },
    dirty: true,
    isPanelOff,
  });
  render(
    <TextsProvider language={language}>
      <SaveBar />
    </TextsProvider>,
  );
  const says = screen.getByRole("status").textContent ?? "";
  cleanup();
  return says;
}

/** What is said to delete the one the user chose, each thing apart. */
function deletingIn(language: UiLanguage, panelOff: boolean) {
  render(
    <TextsProvider language={language}>
      <DeleteDialog
        template={named("raid/", "Raid")}
        onPanel={false}
        panelOff={panelOff}
        isChoice
        hasChanges={false}
        noBin={false}
        onDelete={() => {}}
        onClose={() => {}}
      />
    </TextsProvider>,
  );
  const says = screen.getAllByRole("listitem").map((line) => line.textContent ?? "");
  cleanup();
  return says;
}

test("the ten languages are looked at", () => expect(LANGUAGES).toHaveLength(10));

test.each(LANGUAGES)("with the panel off, where the changes go does not say that it changes to them, in %s", (language) => {
  const asOn = asRead(CATALOGUES[language].editor.goesToCopy("Mist 2"));
  expect(footOf(language, false)).toBe(asOn);
  const off = footOf(language, true);
  expect(off).not.toBe(asOn);
  // It still says what is made.
  expect(off).toContain("Mist 2");
});

test.each(LANGUAGES)("with the panel off, deleting the chosen one does not speak of what is on it, in %s", (language) => {
  const { library } = CATALOGUES[language];
  const asOn = asRead(library.deleteChosen);
  const desktop = /`(.+?)`/.exec(library.deleteChosen)![1];
  expect(deletingIn(language, false)).toContain(asOn);
  const off = deletingIn(language, true);
  expect(off).not.toContain(asOn);
  // It still says that it is the one chosen, and which comes in its place.
  expect(off).toHaveLength(2);
  expect(off[0]).toContain(desktop);
});
