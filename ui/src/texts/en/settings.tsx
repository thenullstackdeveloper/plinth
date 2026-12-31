import { plural } from "../plural";

/** What the settings window says. */
export const settings = {
  sections: "Sections",
  panel: "Panel",
  library: "Templates",
  buttons: "Buttons",
  applications: "Applications",
  /** The template on the panel, at the head of the window, and what is said under it. */
  template: {
    title: "Template",
    asking: (name: string): string => `Answer on the panel: change to \`${name}\`?`,
    inUse: (app: string): string => `${app} is in use.`,
    inUseOver: (app: string, name: string): string => `${app} is in use. \`${name}\` comes back when you leave it.`,
    missing: (name: string): string => `\`${name}\` comes back with its display.`,
    refused: (name: string): string => `\`${name}\` is not on the panel: it does not load or fit.`,
  },
  /** Where the panel goes: the map of the displays, and what is said under it. */
  map: {
    title: "Where the panel goes",
    display: (name: string, size: string): string => `${name}, ${size}`,
    mainDisplay: (name: string, size: string): string => `${name}, ${size}, main display`,
    main: (name: string): string => `${name} · main`,
    notConnected: (name: string): string => `${name} · not connected`,
    until: "The panel is a window on the main display until it is back.",
    unfit: (name: string): string => `No template fits ${name}. The panel is a window on the main display.`,
    fullScreenOn: (name: string): string => `Full screen on ${name}`,
    fullScreenOnMain: "Full screen on the main display",
    windowOn: (name: string): string => `Window on ${name}`,
    windowOnMain: "Window on the main display",
  },
  onScreen: { title: "Show the panel on this PC", hint: "Off, Plinth goes on in the tray" },
  shownAs: { title: "Show as", fullScreen: "Full screen", window: "Window" },
  sidebarSide: { title: "Sidebar side", left: "Left", right: "Right" },
  mouse: {
    title: "Keep the mouse off the panel",
    hint: "Only while the panel is full screen, on a display that is not the main one",
  },
  windows: {
    title: "Keep windows off the panel",
    hint: "With the panel full screen, they go to the main display",
  },
  layout: { title: "Layout", fill: "Fill screen", fixed: "Fixed keys" },
  keySize: {
    title: "Key size",
    small: "Small",
    medium: "Medium",
    large: "Large",
    /** What it means now, one line for each case. */
    onlyFixed: "Only for Fixed keys: Fill screen sizes keys itself",
    byTemplate: "This template sets its own key size",
    any: "The size of every key",
    notLarge: "Large is too big here",
    notLargeNow: "Large is too big here. It returns where it fits",
    onlySmall: "Only Small fits here",
    notMediumNow: "Only Small fits here. Medium returns where it fits",
    notLargeNorMediumNow: "Only Small fits here. Large returns where it fits",
    fits: (rows: number, cols: number): string => {
      const row = plural("en", rows, { one: "row", other: "rows" });
      const key = plural("en", cols, { one: "key", other: "keys" });
      return `Your panel fits up to ${rows} ${row} × ${cols} ${key}`;
    },
  },
  motion: {
    title: "Animations",
    always: "Always animate",
    system: "Follow Windows",
    reduced: "Reduce motion",
    alwaysHint: "Slides and zooms even when Windows asks for less motion",
    systemHint: "Slides and zooms unless Windows asks for less motion",
    reducedHint: "Fades instead of sliding or zooming",
  },
  movingPictures: {
    title: "Moving pictures",
    quality: "Quality",
    balanced: "Balanced",
    performance: "Performance",
    qualityHint: "As they are drawn",
    balancedHint: "10 pictures a second, where it can be done",
    performanceHint: "They stand still",
  },
  language: {
    /** Always with the word in English too, for who cannot read the language Plinth is in. */
    title: "Language",
    system: (name: string): string => `System default (${name})`,
  },
  /** The colours of the template that are hard to read, and the languages it is in. */
  check: {
    title: "Template check",
    none: "No contrast problems",
    languages: (names: string[]): string => `Languages: ${names.join(", ")}`,
    missing: (name: string, n: number): string =>
      `${name}: ${plural("en", n, { one: `${n} text missing`, other: `${n} texts missing` })}`,
    button: (id: string, text: string, background: string, ratio: string, needed: string): string =>
      `${id} · ${text} on ${background} · ${ratio}:1 (needs ${needed}:1)`,
    theme: (text: string, background: string, ratio: string, needed: string): string =>
      `theme · ${text} on ${background} · ${ratio}:1 (needs ${needed}:1)`,
  },
};
