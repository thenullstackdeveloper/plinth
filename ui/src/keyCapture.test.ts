import { expect, test } from "vitest";

import { KEY_BY_CODE, keyOf } from "./keyCapture";
import keyNames from "./testing/fixtures/key-names.json" with { type: "json" };

const down = (code: string, init: KeyboardEventInit = {}) => keyOf(new KeyboardEvent("keydown", { code, ...init }));
const up = (code: string, init: KeyboardEventInit = {}) => keyOf(new KeyboardEvent("keyup", { code, ...init }));

/** Each modifier key: its code, its name and what the browser says while it is down. */
const MODIFIERS: [code: string, name: string, init: KeyboardEventInit][] = [
  ["ControlLeft", "ctrl", { key: "Control", ctrlKey: true }],
  ["ShiftLeft", "shift", { key: "Shift", shiftKey: true }],
  ["AltLeft", "alt", { key: "Alt", altKey: true }],
  ["MetaLeft", "win", { key: "Meta", metaKey: true }],
  ["ControlRight", "rctrl", { key: "Control", ctrlKey: true }],
  ["ShiftRight", "rshift", { key: "Shift", shiftKey: true }],
  ["AltRight", "ralt", { key: "Alt", altKey: true }],
  ["MetaRight", "win", { key: "Meta", metaKey: true }],
];
const MODIFIER_CODES = MODIFIERS.map(([code]) => code);

test("every code of the table gives a name a template can use", () => {
  const codes = Object.entries(KEY_BY_CODE);
  expect(codes.length).toBeGreaterThan(0);
  expect(codes.filter(([, name]) => !keyNames.includes(name))).toEqual([]);
});

test("every name a template can use has a code", () => {
  const names = new Set(Object.values(KEY_BY_CODE));
  expect(keyNames.length).toBeGreaterThan(0);
  expect(keyNames.filter((name) => !names.has(name))).toEqual([]);
});

test("only the two Windows keys share a name", () => {
  const codesOf = new Map<string, string[]>();
  for (const [code, name] of Object.entries(KEY_BY_CODE)) codesOf.set(name, [...(codesOf.get(name) ?? []), code]);
  const shared = [...codesOf].filter(([, codes]) => codes.length > 1).map(([name, codes]) => [name, codes.sort()]);
  expect(shared).toEqual([["win", ["MetaLeft", "MetaRight"]]]);
});

test("every key of the table that is not a modifier is captured by its name", () => {
  const codes = Object.keys(KEY_BY_CODE).filter((code) => !MODIFIER_CODES.includes(code));
  expect(codes.length).toBeGreaterThan(0);
  for (const code of codes) expect(down(code), code).toEqual({ kind: "keys", keys: KEY_BY_CODE[code] });
});

test.each([
  ["KeyM", "m"],
  ["Digit7", "7"],
  ["Minus", "-"],
  ["Backquote", "`"],
  ["Backslash", "\\"],
  ["Space", "space"],
  ["ArrowUp", "up"],
  ["PageDown", "pagedown"],
  ["Numpad7", "num7"],
  ["NumpadAdd", "numplus"],
  ["NumpadEnter", "numenter"],
  ["ContextMenu", "menu"],
  ["F24", "f24"],
  ["MediaTrackNext", "nexttrack"],
])("%s is %s", (code, keys) => {
  expect(down(code)).toEqual({ kind: "keys", keys });
});

test.each([
  ["Escape", "esc"],
  ["Tab", "tab"],
  ["F5", "f5"],
])("%s is captured", (code, keys) => {
  expect(down(code, { key: code })).toEqual({ kind: "keys", keys });
});

test("a key is told by its place, not by what the layout writes with it", () => {
  expect(down("Digit7", { key: "/", shiftKey: true })).toEqual({ kind: "keys", keys: "shift+7" });
  expect(down("Semicolon", { key: "ñ" })).toEqual({ kind: "keys", keys: ";" });
});

test.each<[string, KeyboardEventInit]>([
  ["ctrl+r", { ctrlKey: true }],
  ["shift+r", { shiftKey: true }],
  ["alt+r", { altKey: true }],
  ["win+r", { metaKey: true }],
])("a key with one modifier is %s", (keys, init) => {
  expect(down("KeyR", init)).toEqual({ kind: "keys", keys });
});

test("the modifiers go in the order ctrl, shift, alt, win", () => {
  expect(down("KeyM", { metaKey: true, altKey: true, shiftKey: true, ctrlKey: true })).toEqual({
    kind: "keys",
    keys: "ctrl+shift+alt+win+m",
  });
  expect(down("KeyM", { metaKey: true, shiftKey: true })).toEqual({ kind: "keys", keys: "shift+win+m" });
  expect(down("KeyM", { altKey: true, ctrlKey: true })).toEqual({ kind: "keys", keys: "ctrl+alt+m" });
});

test("the right shift with a key is shift", () => {
  expect(down("ShiftRight", { key: "Shift", shiftKey: true })).toEqual({ kind: "waiting" });
  expect(down("KeyM", { key: "M", shiftKey: true })).toEqual({ kind: "keys", keys: "shift+m" });
});

test.each(MODIFIERS)("%s alone waits while it is down, and is %s when it goes up", (code, name, init) => {
  expect(down(code, init)).toEqual({ kind: "waiting" });
  expect(up(code, { key: init.key })).toEqual({ kind: "keys", keys: name });
});

test("a key that is not a modifier says nothing when it goes up", () => {
  expect(up("KeyM", { key: "m" })).toEqual({ kind: "waiting" });
  expect(up("Enter", { key: "Enter" })).toEqual({ kind: "waiting" });
});

test("AltGr with a key is told apart from ctrl and alt", () => {
  expect(down("KeyE", { key: "€", modifierAltGraph: true })).toEqual({ kind: "altgr", instead: "ctrl+alt+e", types: "€" });
  // Windows sends AltGr as the left Ctrl and the right Alt.
  expect(down("KeyE", { key: "€", modifierAltGraph: true, ctrlKey: true, altKey: true })).toEqual({
    kind: "altgr",
    instead: "ctrl+alt+e",
    types: "€",
  });
});

test.each(["BrowserBack", "Unidentified", ""])("a key without a name, `%s`, is unknown", (code) => {
  expect(down(code)).toEqual({ kind: "unknown" });
  expect(down(code, { ctrlKey: true })).toEqual({ kind: "unknown" });
});

/** What the browser says of every key while AltGr is down. */
const ALTGR: KeyboardEventInit = { ctrlKey: true, altKey: true, modifierAltGraph: true };

test("the key between the left shift and the z is iso", () => {
  expect(down("IntlBackslash", { key: "<" })).toEqual({ kind: "keys", keys: "iso" });
  expect(down("IntlBackslash", { key: ">", shiftKey: true })).toEqual({ kind: "keys", keys: "shift+iso" });
});

test("altgr_and_a_key_offers_ctrl_alt", () => {
  // Windows sends the left Ctrl before the right Alt, and neither is taken for the key.
  expect(down("ControlLeft", { key: "Control", ctrlKey: true })).toEqual({ kind: "waiting" });
  expect(down("AltRight", { key: "AltGraph", ...ALTGR })).toEqual({ kind: "waiting" });
  expect(down("KeyE", { key: "€", ...ALTGR })).toEqual({ kind: "altgr", instead: "ctrl+alt+e", types: "€" });
  expect(down("Semicolon", { key: "ñ", ...ALTGR })).toEqual({ kind: "altgr", instead: "ctrl+alt+;", types: "ñ" });
  expect(down("IntlBackslash", { key: "<", ...ALTGR })).toEqual({ kind: "altgr", instead: "ctrl+alt+iso", types: "<" });
  // Ctrl and Alt pressed by hand are what they are.
  expect(down("KeyE", { key: "e", ctrlKey: true, altKey: true })).toEqual({ kind: "keys", keys: "ctrl+alt+e" });
});

test("what AltGr and a key type is said only when it is a sign that is seen", () => {
  const typed = (key: string) => down("KeyN", { key, ...ALTGR });
  expect(typed("ñ")).toEqual({ kind: "altgr", instead: "ctrl+alt+n", types: "ñ" });
  // A letter made of two pieces is one.
  expect(typed("n\u0303")).toEqual({ kind: "altgr", instead: "ctrl+alt+n", types: "n\u0303" });
  // A dead key waits for its letter; the others have a name and not a sign.
  for (const key of ["Dead", "Process", "Unidentified", "Enter", " ", "\u00a0", ""]) {
    expect(typed(key), key).toEqual({ kind: "altgr", instead: "ctrl+alt+n", types: null });
  }
});

test("what AltGr types with the shift is offered with the shift", () => {
  expect(down("KeyN", { key: "Ñ", ...ALTGR, shiftKey: true })).toEqual({
    kind: "altgr",
    instead: "ctrl+shift+alt+n",
    types: "Ñ",
  });
});

test("with the capitals locked what AltGr types is not said, as it is another without them", () => {
  const locked = { ...ALTGR, modifierCapsLock: true };
  expect(down("KeyN", { key: "Ñ", ...locked })).toEqual({ kind: "altgr", instead: "ctrl+alt+n", types: null });
});

test("altgr_alone_is_ralt", () => {
  expect(down("ControlLeft", { key: "Control", ctrlKey: true })).toEqual({ kind: "waiting" });
  expect(down("AltRight", { key: "AltGraph", ...ALTGR })).toEqual({ kind: "waiting" });
  expect(up("AltRight", { key: "AltGraph" })).toEqual({ kind: "keys", keys: "ralt" });
});

test.each(["BrowserBack", "LaunchMail", "IntlRo", "Unidentified", ""])(
  "an_unknown_code_changes_nothing: `%s`",
  (code) => {
    expect(down(code)).toEqual({ kind: "unknown" });
    expect(down(code, { ctrlKey: true, shiftKey: true })).toEqual({ kind: "unknown" });
    // Nor is it offered with Ctrl + Alt.
    expect(down(code, ALTGR)).toEqual({ kind: "unknown" });
    expect(up(code)).toEqual({ kind: "waiting" });
  },
);
