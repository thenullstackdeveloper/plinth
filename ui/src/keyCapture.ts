/**
 * What a key pressed in the window is in a template. It goes by the place of the key
 * (`KeyboardEvent.code`), as a template does, and not by what it types.
 */

export type Captured =
  /** A key, with its modifiers, as a template writes them: `ctrl+shift+m`. */
  | { kind: "keys"; keys: string }
  /** A modifier that may wait for its key, or a key let go. */
  | { kind: "waiting" }
  /**
   * AltGr with a key, which no template combines. `instead` is the same with Ctrl and Alt, which Windows takes
   * for AltGr, and `types` the sign that both type; null for none that is seen, or that is not always the same.
   */
  | { kind: "altgr"; instead: string; types: string | null }
  /** One no template can have. */
  | { kind: "unknown" };

const letters = [..."abcdefghijklmnopqrstuvwxyz"].map((letter) => [`Key${letter.toUpperCase()}`, letter]);
const digits = [..."0123456789"].flatMap((digit) => [
  [`Digit${digit}`, digit],
  [`Numpad${digit}`, `num${digit}`],
]);
const functions = Array.from({ length: 24 }, (_, n) => [`F${n + 1}`, `f${n + 1}`]);

/** The name a template gives to each key, by its `code`. */
export const KEY_BY_CODE: Record<string, string> = {
  ...(Object.fromEntries([...letters, ...digits, ...functions]) as Record<string, string>),
  Escape: "esc",
  Minus: "-",
  Equal: "=",
  Backspace: "backspace",
  Tab: "tab",
  BracketLeft: "[",
  BracketRight: "]",
  Enter: "enter",
  Semicolon: ";",
  Quote: "'",
  Backquote: "`",
  Backslash: "\\",
  IntlBackslash: "iso",
  Comma: ",",
  Period: ".",
  Slash: "/",
  Space: "space",
  ControlLeft: "ctrl",
  ShiftLeft: "shift",
  AltLeft: "alt",
  MetaLeft: "win",
  MetaRight: "win",
  ControlRight: "rctrl",
  ShiftRight: "rshift",
  AltRight: "ralt",
  ArrowUp: "up",
  ArrowDown: "down",
  ArrowLeft: "left",
  ArrowRight: "right",
  Home: "home",
  End: "end",
  PageUp: "pageup",
  PageDown: "pagedown",
  Insert: "insert",
  Delete: "delete",
  NumpadMultiply: "nummultiply",
  NumpadSubtract: "numminus",
  NumpadAdd: "numplus",
  NumpadDecimal: "numdecimal",
  NumpadDivide: "numdivide",
  NumpadEnter: "numenter",
  NumLock: "numlock",
  ScrollLock: "scrolllock",
  CapsLock: "capslock",
  PrintScreen: "printscreen",
  ContextMenu: "menu",
  AudioVolumeMute: "mute",
  AudioVolumeDown: "volumedown",
  AudioVolumeUp: "volumeup",
  MediaPlayPause: "playpause",
  MediaTrackNext: "nexttrack",
  MediaTrackPrevious: "prevtrack",
  MediaStop: "stop",
};

/** `key` (`KeyboardEvent.key`) if it is a sign that is seen, and not the name of a key: `Dead`, `Enter`. */
function signOf(key: string): string | null {
  const isOne = [...new Intl.Segmenter().segment(key)].length === 1;
  return isOne && !/[\p{C}\p{Z}]/u.test(key) ? key : null;
}

/** Whether the key of `code` is one that is held with others. */
export function isModifier(code: string): boolean {
  return /^(Control|Shift|Alt|Meta)(Left|Right)$/.test(code);
}

/**
 * What `event` is. A modifier going down waits for its key, and going up is that key alone: whoever
 * asks knows whether another one was pressed in between.
 */
export function keyOf(event: KeyboardEvent): Captured {
  const key = Object.hasOwn(KEY_BY_CODE, event.code) ? KEY_BY_CODE[event.code] : undefined;
  if (event.type === "keyup") {
    return isModifier(event.code) && key !== undefined ? { kind: "keys", keys: key } : { kind: "waiting" };
  }
  if (isModifier(event.code)) return { kind: "waiting" };
  if (key === undefined) return { kind: "unknown" };
  if (event.getModifierState("AltGraph")) {
    // With the capitals locked it is the sign of now, and another one once they are not.
    const types = event.getModifierState("CapsLock") ? null : signOf(event.key);
    return { kind: "altgr", instead: `ctrl+${event.shiftKey ? "shift+" : ""}alt+${key}`, types };
  }
  const held = [event.ctrlKey && "ctrl", event.shiftKey && "shift", event.altKey && "alt", event.metaKey && "win"];
  return { kind: "keys", keys: [...held.filter((name) => name !== false), key].join("+") };
}

/**
 * Takes what is left of the key of `code`, that was just taken: held, it goes on coming until it is let go,
 * and F5 would load the window again. It goes by the window, as what took it may not be there any more.
 */
export function takeUntilUp(code: string): void {
  const take = (event: KeyboardEvent) => {
    if (event.code !== code) return;
    // It was let go where nobody saw it, and this is another press.
    if (event.type === "keydown" && !event.repeat) return stop();
    event.preventDefault();
    event.stopPropagation();
    if (event.type === "keyup") stop();
  };
  const stop = () => {
    window.removeEventListener("keydown", take, true);
    window.removeEventListener("keyup", take, true);
    window.removeEventListener("blur", stop);
  };
  window.addEventListener("keydown", take, true);
  window.addEventListener("keyup", take, true);
  window.addEventListener("blur", stop);
}
