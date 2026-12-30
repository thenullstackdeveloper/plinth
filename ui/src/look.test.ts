import { expect, test } from "vitest";

import type { EditorImage, Look } from "./adapters/panelApi";
import { drawingOf, hasLook, NO_LOOK, pictureKey } from "./look";

const OWN: [what: string, its: Partial<Look>][] = [
  ["an icon", { icon: { kind: "named", name: "lucide:map" } }],
  ["an image", { image: { kind: "file", path: "img/a.png" } }],
  ["one that is not saved", { image: { kind: "new", id: 1 } }],
  ["its name hidden", { hideLabel: true }],
  ["a tone", { tone: "info" }],
  ["a colour", { style: { "color.button.border": "#ffffff" } }],
  ["a second text", { sublabel: "Of the world" }],
  // It is not said to the window which language it is in, but it is there.
  ["a second text that is empty", { sublabel: "" }],
];

test("without anything of its own it has no look", () => {
  expect(hasLook(NO_LOOK)).toBe(false);
});

test.each(OWN)("with %s it has a look", (_, its) => {
  expect(hasLook({ ...NO_LOOK, ...its })).toBe(true);
});

test("a picture is called as the template writes it", () => {
  expect(pictureKey({ kind: "named", name: "game:lorc/crossed-swords" })).toBe("game:lorc/crossed-swords");
  expect(pictureKey({ kind: "file", path: "img/a.png" })).toBe("img/a.png");
  expect(pictureKey({ kind: "new", id: 7 })).toBe("new:7");
});

test("a button is drawn with its icon, or with its image without one", () => {
  const drawing = (uri: string): EditorImage => ({ uri, mask: false });
  const images = { "lucide:map": drawing("map"), "img/a.png": drawing("a"), "new:7": drawing("seven") };
  const image: Look["image"] = { kind: "file", path: "img/a.png" };
  const icon: Look["icon"] = { kind: "named", name: "lucide:map" };
  expect(drawingOf(images, { ...NO_LOOK, icon, image })).toEqual(drawing("map"));
  expect(drawingOf(images, { ...NO_LOOK, image })).toEqual(drawing("a"));
  expect(drawingOf(images, { ...NO_LOOK, icon: { kind: "new", id: 7 } })).toEqual(drawing("seven"));
  expect(drawingOf(images, NO_LOOK)).toBeUndefined();
  expect(drawingOf(images, { ...NO_LOOK, icon: { kind: "named", name: "lucide:gone" } })).toBeUndefined();
});
