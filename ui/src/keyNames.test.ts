import { expect, test } from "vitest";

import { chordNames, KEY_GROUPS, keyName, MODIFIERS } from "./keyNames";
import allNames from "./testing/fixtures/key-names.json" with { type: "json" };
import { CATALOGUES } from "./texts";
import { LANGUAGES } from "./texts/languages";

const en = CATALOGUES.en.editor;
/** What Rust says of a Spanish keyboard, as far as these tests read it. */
const spanish = { ...en, labels: { ";": "ñ", "`": "º", "\\": "ç", iso: "<", m: "m" } };

const keysOf = (id: (typeof KEY_GROUPS)[number]["id"]) => KEY_GROUPS.find((group) => group.id === id)?.keys ?? [];

test("every_key_name_is_in_the_picker_once", () => {
  expect(allNames).toContain("iso");
  expect(KEY_GROUPS.flatMap(({ keys }) => keys).sort()).toEqual([...allNames].sort());
});

test("the groups go in their order, each with its keys", () => {
  expect(KEY_GROUPS.map(({ id }) => id)).toEqual([
    "letters",
    "digits",
    "function",
    "moving",
    "typing",
    "numpad",
    "media",
    "others",
  ]);
  expect([...keysOf("letters")].sort()).toEqual([..."abcdefghijklmnopqrstuvwxyz"]);
  expect([...keysOf("digits")].sort()).toEqual([..."0123456789"]);
  expect(keysOf("function")).toEqual(Array.from({ length: 24 }, (_, n) => `f${n + 1}`));
  expect(keysOf("moving")).toEqual(
    expect.arrayContaining(["up", "down", "left", "right", "home", "end", "pageup", "pagedown"]),
  );
  expect(keysOf("typing")).toEqual(
    expect.arrayContaining(["-", "=", "[", "]", ";", "'", "`", "\\", ",", ".", "/", "iso"]),
  );
  expect(keysOf("numpad")).toEqual(
    expect.arrayContaining(["num0", "num9", "nummultiply", "numminus", "numplus", "numdecimal", "numdivide", "numenter"]),
  );
  expect([...keysOf("media")].sort()).toEqual(
    ["mute", "nexttrack", "playpause", "prevtrack", "stop", "volumedown", "volumeup"],
  );
  expect(keysOf("others")).toEqual(expect.arrayContaining(["ctrl", "shift", "alt", "win", "rshift", "rctrl", "ralt"]));
});

test("the modifiers of a chord are the left ones, in the order they are written", () => {
  expect(MODIFIERS).toEqual(["ctrl", "shift", "alt", "win"]);
});

test.each(LANGUAGES)("every_named_key_has_a_text_in_the_ten_languages: $tag", ({ tag }) => {
  const say = CATALOGUES[tag].editor;
  // The ones of one sign and F1 to F24 are read as they are written.
  const named = allNames.filter((name) => name.length > 1 && !/^f\d+$/.test(name));
  expect(named).toContain("volumeup");
  // In capitals is how a name without a text comes out.
  expect(named.filter((name) => ["", name.toUpperCase()].includes(keyName(name, say).trim()))).toEqual([]);
});

test("there are ten languages", () => {
  expect(LANGUAGES).toHaveLength(10);
});

test.each([
  ["m", "M"],
  ["7", "7"],
  [";", ";"],
  ["iso", "<"],
  ["f13", "F13"],
  ["esc", "Esc"],
  ["up", "↑"],
  ["num1", "Num 1"],
  ["numplus", "Num +"],
  ["volumeup", "Volume up"],
])("without labels `%s` is read %s", (name, read) => {
  expect(keyName(name, en)).toBe(read);
});

test.each([
  [";", "Ñ"],
  ["`", "º"],
  ["\\", "Ç"],
  ["iso", "<"],
  ["m", "M"],
  // The keyboard says nothing of these.
  ["'", "'"],
  ["esc", "Esc"],
  ["num1", "Num 1"],
])("on a Spanish keyboard `%s` is read %s", (name, read) => {
  expect(keyName(name, spanish)).toBe(read);
});

test("the label wins over the sign and the letter of the format", () => {
  expect(keyName("iso", { ...en, labels: { iso: "\\" } })).toBe("\\");
  expect(keyName("q", { ...en, labels: { q: "a" } })).toBe("A");
  expect(keyName("q", { ...en, labels: { q: "й" } })).toBe("Й");
});

test("a letter with no capital of one sign stays as the keyboard has it", () => {
  // In capitals it would be SS, which no key has written.
  expect(keyName("-", { ...en, labels: { "-": "ß" } })).toBe("ß");
});

test("a chord is read key by key, with the labels", () => {
  expect(chordNames("ctrl+shift+;", spanish)).toEqual(["Ctrl", "Shift", "Ñ"]);
  expect(chordNames("Shift + ISO", spanish)).toEqual(["Shift", "<"]);
  expect(chordNames("shift+;", en)).toEqual(["Shift", ";"]);
});
