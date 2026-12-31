import { useMemo } from "react";
import { create } from "zustand";

import { keyLabels } from "./adapters/panelApi";
import { type Texts, useTexts } from "./texts";

/** The texts of the editor, with what the keyboard in use has written on its keys, by their names in the format. */
export type Say = Texts["editor"] & { labels?: Record<string, string>; /** What the panel calls a Quit without a name. */ quitWord?: string };

const range = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, at) => from + at);

/** The keys held with another: those of the left. */
export const MODIFIERS = ["ctrl", "shift", "alt", "win"];

/** Every key a template can have, each in its group. */
export const KEY_GROUPS: { id: keyof Texts["editor"]["keyGroups"]; keys: string[] }[] = [
  { id: "letters", keys: [..."abcdefghijklmnopqrstuvwxyz"] },
  { id: "digits", keys: [..."1234567890"] },
  { id: "function", keys: range(1, 24).map((n) => `f${n}`) },
  { id: "moving", keys: ["up", "down", "left", "right", "home", "end", "pageup", "pagedown", "insert", "delete"] },
  {
    id: "typing",
    keys: ["space", "enter", "tab", "esc", "backspace", "`", "-", "=", "[", "]", ";", "'", "\\", "iso", ",", ".", "/"],
  },
  {
    id: "numpad",
    keys: [
      ...range(0, 9).map((n) => `num${n}`),
      "numplus",
      "numminus",
      "nummultiply",
      "numdivide",
      "numdecimal",
      "numenter",
    ],
  },
  { id: "media", keys: ["mute", "volumedown", "volumeup", "playpause", "nexttrack", "prevtrack", "stop"] },
  {
    id: "others",
    keys: [...MODIFIERS, "rctrl", "rshift", "ralt", "capslock", "numlock", "scrolllock", "printscreen", "menu"],
  },
];

/** The keys of the numeric pad that have a sign. */
const PAD: Record<string, string> = {
  nummultiply: "*",
  numminus: "-",
  numplus: "+",
  numdecimal: ".",
  numdivide: "/",
};

/** Those with a sign of their own and no name. */
const SIGNS: Record<string, string> = { up: "↑", down: "↓", left: "←", right: "→", iso: "<" };

/** A key as it is read: `esc` is Esc, `m` is M, `num1` is Num 1 and `;` is Ñ on a Spanish keyboard. */
export function keyName(name: string, say: Say): string {
  if (say.labels !== undefined && Object.hasOwn(say.labels, name)) {
    const label = say.labels[name];
    const capital = label.toUpperCase();
    // `ß` would be SS, which no key has written.
    return capital.length === label.length ? capital : label;
  }
  const names: Record<string, string> = say.keys;
  if (Object.hasOwn(names, name)) return names[name];
  if (Object.hasOwn(SIGNS, name)) return SIGNS[name];
  if (Object.hasOwn(PAD, name)) return say.numpad(PAD[name]);
  const pad = /^num(\d)$/.exec(name);
  return pad === null ? name.toUpperCase() : say.numpad(pad[1]);
}

/** The keys of a chord, `shift+m`, as the format names them. */
export function chordKeys(chord: string): string[] {
  return chord
    .toLowerCase()
    .split("+")
    .map((name) => name.trim())
    .filter((name) => name !== "");
}

/** The keys of a chord, each as it is read. */
export function chordNames(chord: string, say: Say): string[] {
  return chordKeys(chord).map((name) => keyName(name, say));
}

type KeyLabels = { labels: Record<string, string>; read(): Promise<void> };

/** What is written on the keys, as Rust said last: nothing until it answers. */
export const useKeyLabels = create<KeyLabels>()((set) => ({
  labels: {},
  async read() {
    try {
      set({ labels: await keyLabels() });
    } catch {
      // Each key keeps its name in the format.
    }
  },
}));

/** What the editor says, with the keys as the keyboard in use has them. */
export function useSay(): Say {
  const { editor, panel } = useTexts();
  const quitWord = panel.quit.confirm;
  const labels = useKeyLabels((state) => state.labels);
  return useMemo(() => ({ ...editor, labels, quitWord }), [editor, labels, quitWord]);
}
