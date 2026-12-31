import { expect, test } from "vitest";

import type { MovingPictures } from "./adapters/panelApi";
import { copyPainted, paintedEditorImages, paintedImages, safeImageSrc } from "./image";

test("safeImageSrc accepts png, webp, jpeg, gif and svg data uris", () => {
  for (const uri of [
    "data:image/png;base64,iVBORw0KGgo=",
    "data:image/webp;base64,UklGRg==",
    "data:image/png;base64,ab+/",
    "data:image/jpeg;base64,/9j/4AAQ",
    "data:image/gif;base64,R0lGODlh",
    "data:image/svg+xml;base64,PHN2Zz4=",
  ]) {
    expect(safeImageSrc(uri)).toBe(uri);
  }
});

test("safeImageSrc rejects anything else", () => {
  for (const uri of [
    "https://example.com/x.png",
    "data:image/svg;base64,PHN2Zz4=",
    "data:image/svg+xml,<svg/>",
    "data:image/svg+xml;utf8,%3Csvg%2F%3E",
    "data:image/SVG+XML;base64,PHN2Zz4=",
    "data:image/svg xml;base64,PHN2Zz4=",
    "data:image/jpg;base64,/9j/4AAQ",
    "data:image/GIF;base64,R0lGODlh",
    "data:image/bmp;base64,Qk0=",
    'data:image/gif;base64,R0lG"ODlh',
    "javascript:alert(1)",
    "data:image/png;base64,iVBO Rw0K",
    'data:image/png;base64,iVBO"Rw0K',
    "data:image/png;base64,iVBO)Rw0K",
    "data:image/png;base64,iVBORw0KGgo=\n",
    "data:image/png;base64,",
    "data:image/png,iVBORw0KGgo=",
    "data:image/PNG;base64,iVBORw0KGgo=",
    "data:image/png;base64,iVBORw0KGgo===",
    "",
    null,
    undefined,
  ]) {
    expect(safeImageSrc(uri)).toBeNull();
  }
  // Whatever the backend sent that is not text.
  expect(safeImageSrc(42 as unknown as string)).toBeNull();
});

const GIF = "data:image/gif;base64,R0lGODlh";
const STILL = "data:image/png;base64,iVBORw0KGgo=";
const PNG = "data:image/png;base64,ab+/";

const SLOWED = "data:image/gif;base64,R0lGODlhAQ==";
const OTHER = "data:image/gif;base64,R0lGODlhAg==";

/** `t1i0` moves and can be slowed, `t1i1` moves and cannot, and `t1i2` never moves. */
const IMAGES = { t1i0: GIF, "t1i0-still": STILL, "t1i0-balanced": SLOWED, t1i1: GIF, "t1i1-still": STILL, t1i2: PNG };

test.each<[MovingPictures, boolean, { slowed: string; other: string }]>([
  ["quality", false, { slowed: GIF, other: GIF }],
  ["balanced", false, { slowed: SLOWED, other: GIF }],
  ["performance", false, { slowed: STILL, other: STILL }],
  // With motion reduced they all stand still, whatever is chosen.
  ["quality", true, { slowed: STILL, other: STILL }],
  ["balanced", true, { slowed: STILL, other: STILL }],
  ["performance", true, { slowed: STILL, other: STILL }],
])("with %s, and motion reduced %s, each image is painted as it has to be", (moving, reduced, { slowed, other }) => {
  const images = { ...IMAGES };
  const painted = paintedImages(images, reduced, moving);
  expect([painted.t1i0, painted.t1i1, painted.t1i2]).toEqual([slowed, other, PNG]);
  // The map of the store is left as it was.
  expect(images).toEqual(IMAGES);
});

test("with nothing to change the images are the very same map", () => {
  // Another one would paint every key again with each reading.
  expect(paintedImages(IMAGES, false, "quality")).toBe(IMAGES);
});

test("an image without a still copy, or without a slowed one, is painted as it is", () => {
  for (const [reduced, moving] of [[true, "quality"], [false, "performance"], [false, "balanced"]] as const) {
    expect(paintedImages({ t1i0: GIF }, reduced, moving).t1i0, moving).toBe(GIF);
  }
  // A copy with no image of its own adds none.
  const alone = { "t1i2-still": STILL, "t1i3-balanced": SLOWED };
  expect(paintedImages(alone, true, "quality")).toEqual(alone);
  expect(paintedImages(alone, false, "balanced")).toEqual(alone);
});

test("the images of the editor are painted as those of the panel, each with its own copies", () => {
  const editor = {
    slowed: { uri: GIF, mask: false, moves: true },
    moving: { uri: OTHER, mask: false, moves: true },
    plain: { uri: PNG, mask: true },
  };
  const made = { still: new Map([[GIF, STILL], [OTHER, STILL]]), balanced: new Map([[GIF, SLOWED]]) };
  for (const moving of ["quality", "balanced", "performance"] as const) {
    for (const reduced of [false, true]) {
      const onPanel = paintedImages({ ...IMAGES, t1i1: OTHER }, reduced, moving);
      const copy = copyPainted(reduced, moving);
      const { slowed, moving: other, plain } = paintedEditorImages(editor, copy === null ? new Map() : made[copy]);
      const said = `${moving}, reduced ${reduced}`;
      expect([slowed.uri, other.uri, plain.uri], said).toEqual([onPanel.t1i0, onPanel.t1i1, onPanel.t1i2]);
      expect(plain.mask, said).toBe(true);
    }
  }
});

test("until its copy comes, an image of the editor is painted as it is", () => {
  const editor = { slowed: { uri: GIF, mask: false, moves: true } };
  expect(paintedEditorImages(editor, new Map())).toEqual(editor);
  expect(paintedEditorImages(editor, new Map([[OTHER, STILL]])).slowed.uri).toBe(GIF);
  // While nothing may move it is not painted, and what does not move is.
  const held = paintedEditorImages({ ...editor, plain: { uri: PNG, mask: false } }, new Map(), true);
  expect([safeImageSrc(held.slowed.uri), held.plain.uri]).toEqual([null, PNG]);
  expect(paintedEditorImages(editor, new Map([[GIF, STILL]]), true).slowed.uri).toBe(STILL);
});
