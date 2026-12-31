import { render } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import type { Editor, EditTemplate } from "../../adapters/panelApi";
import { safeImageSrc } from "../../image";
import { changeButton } from "../../store/editorStore";
import editorFixture from "../../testing/fixtures/editor.json";
import { EditorPanel } from "./EditorPanel";

vi.mock("../../image", async (original) => {
  const real = await original<typeof import("../../image")>();
  return { ...real, safeImageSrc: vi.fn(real.safeImageSrc) };
});
const looked = vi.mocked(safeImageSrc);

const EDITOR = editorFixture as Editor;
const MIST = "data:image/webp;base64,UklGRg==";
const STONE = "data:image/webp;base64,UklGRh==";
const backed: EditTemplate = {
  ...EDITOR.template,
  panelBackground: { kind: "file", path: "images/mist.webp" },
  background: { kind: "file", path: "images/stone.webp" },
};
const images = (mist = MIST) => ({ ...EDITOR.images, "images/mist.webp": { uri: mist, mask: false }, "images/stone.webp": { uri: STONE, mask: false } });
const panelOf = (template: EditTemplate, mist?: string) => (
  <EditorPanel template={template} images={images(mist)} launchers={[]} page="/menus" chosen="map" onChoose={() => {}} />
);
const times = (uri: string) => looked.mock.calls.filter(([one]) => one === uri).length;

beforeEach(() => looked.mockClear());

// One of several megabytes takes longer to look at than a letter has to be seen, and the panel is drawn again with each.
test("a background is looked at once, however many times the small panel is drawn", () => {
  const { container, rerender } = render(panelOf(backed));
  const behind = () => container.querySelector<HTMLElement>(".editor-panel")!.style.backgroundImage;
  expect(behind()).toContain(MIST);
  for (const label of ["A", "At", "Atl"]) rerender(panelOf(changeButton(backed, "map", (one) => ({ ...one, label }))));
  expect(behind()).toContain(MIST);
  expect([times(MIST), times(STONE)]).toEqual([1, 1]);

  // Another one is, and it is the one that is seen.
  const other = "data:image/webp;base64,UklGRi==";
  rerender(panelOf(backed, other));
  expect(behind()).toContain(other);
  expect([times(other), times(STONE)]).toEqual([1, 1]);
  rerender(panelOf({ ...backed, panelBackground: null }));
  expect(behind()).toBe("");
});
