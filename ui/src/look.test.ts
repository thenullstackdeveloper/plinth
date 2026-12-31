import { expect, test } from "vitest";

import type { EditorImage, EditTemplate, Look } from "./adapters/panelApi";
import { drawingOf, hasLook, isBlank, NO_LOOK, pictureKey, settled, withColour } from "./look";
import editTemplate from "./testing/fixtures/edit-template.json";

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

const REST = "color.button.background.rest";
const BORDER = "color.button.border";
const TEXT = "color.button.text.rest";

// The draft is compared as text, so another order would be a change that nobody made.
test("colours_are_in_the_same_order_however_they_are_put", () => {
  const put = (...tokens: string[]) => tokens.reduce((look, token) => withColour(look, token, "#112233"), NO_LOOK);
  const wanted = JSON.stringify({ [REST]: "#112233", [BORDER]: "#112233", [TEXT]: "#112233" });
  for (const order of [
    [REST, BORDER, TEXT],
    [TEXT, BORDER, REST],
    [BORDER, TEXT, REST],
  ]) {
    expect(JSON.stringify(put(...order).style)).toBe(wanted);
  }
  // Changed again, or taken away and put back, it goes to its place.
  const all = put(REST, BORDER, TEXT);
  expect(JSON.stringify(withColour(withColour(all, REST, null), REST, "#112233"))).toBe(JSON.stringify(all));
  expect(Object.entries(withColour(all, REST, "#445566").style)[0]).toEqual([REST, "#445566"]);
});

test("a colour that is taken away leaves the others and the rest of the look", () => {
  const look: Look = { ...NO_LOOK, tone: "info", hideLabel: true, style: { [BORDER]: "#11223380", [TEXT]: "#445566" } };
  const before = structuredClone(look);
  expect(withColour(look, BORDER, null)).toEqual({ ...look, style: { [TEXT]: "#445566" } });
  expect(withColour(withColour(look, BORDER, null), TEXT, null).style).toEqual({});
  expect(withColour(look, REST, null), "one that is not there").toEqual(look);
  expect(look, "the one of before is as it was").toEqual(before);
});

test("a button is blank with its name hidden and nothing in its place", () => {
  const hidden: Look = { ...NO_LOOK, hideLabel: true };
  expect(isBlank(hidden)).toBe(true);
  expect(isBlank({ ...hidden, tone: "info", sublabel: "Of the world" }), "its second text goes with its name").toBe(true);
  expect(isBlank(NO_LOOK), "its name is seen").toBe(false);
  expect(isBlank({ ...hidden, icon: { kind: "named", name: "lucide:map" } })).toBe(false);
  expect(isBlank({ ...hidden, image: { kind: "new", id: 7 } })).toBe(false);
});

test("each new picture is its file once it is saved, in the buttons and in their states", () => {
  const template = structuredClone(editTemplate) as EditTemplate;
  const [all, light] = template.buttons;
  all.look.image = { kind: "new", id: 8 };
  light.faces[1].look.image = { kind: "new", id: 9 };
  const before = structuredClone(template);
  const after = settled(template, { "7": "images/fire.png", "8": "images/water.svg" });
  expect(after.buttons[0].look.image).toEqual({ kind: "file", path: "images/water.svg" });
  expect(after.buttons[1].faces[0].look.icon).toEqual({ kind: "file", path: "images/fire.png" });
  expect(after.buttons[1].faces[1].look.image, "one that was not saved").toEqual({ kind: "new", id: 9 });
  // The rest is as it was, and so is what it was made of.
  expect(after.buttons[0].look.icon).toEqual(before.buttons[0].look.icon);
  expect(after.buttons.slice(2)).toEqual(before.buttons.slice(2));
  expect(template).toEqual(before);
  expect(settled(template, {})).toEqual(template);
});

test("each new picture behind the panel or a page is its file once it is saved", () => {
  const template = structuredClone(editTemplate) as EditTemplate;
  // One of them is a file already, the same new one is in two places, and one was not saved.
  template.pages[0].background = { kind: "new", id: 7 };
  template.background = { kind: "new", id: 9 };
  const before = structuredClone(template);
  expect(before.panelBackground).toEqual({ kind: "new", id: 8 });
  const after = settled(template, { "7": "images/fire.png", "8": "images/water.svg" });
  expect(after.pages.map(({ background }) => background)).toEqual([{ kind: "file", path: "images/fire.png" }, before.pages[1].background]);
  expect(after.panelBackground).toEqual({ kind: "file", path: "images/water.svg" });
  expect(after.background).toEqual({ kind: "new", id: 9 });
  expect(template, "what it was made of is as it was").toEqual(before);
  expect(settled(template, {})).toBe(template);
  // Without any there is none, and not something else.
  const bare: EditTemplate = { ...before, background: null, panelBackground: null, pages: before.pages.map((page) => ({ ...page, background: null })) };
  const { background, panelBackground, pages } = settled(bare, { "7": "images/fire.png" });
  expect({ background, panelBackground, pages }).toEqual({ background: null, panelBackground: null, pages: bare.pages });
});
