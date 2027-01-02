// Where each button of Contraband goes and how it looks. What they say and do is that of `desktop/`.

/** A piece: no plate and no shadow, only its picture on the bench. */
const BARE = { "color.button.background.rest": "#0a131d00", "color.button.background.pressed": "#2f929833", "color.button.shadow": "#00000000" };
const AMBER = { "color.button.background.rest": "#181408", "color.button.text.rest": "#f3d479", "color.button.icon.rest": "#d9b23c" };
const SCREEN = { "color.button.background.rest": "#0a2027", "color.button.background.pressed": "#16424c", "color.button.text.rest": "#eef6f2", "color.button.icon.rest": "#7fe3e0" };
/** The dark each control of the sidebar has behind, in place of the yellow of what is on and the red of the one that quits. */
const CONTROL = { "color.button.background.rest": "#0a131d" };
/** The same for one that can be on: then its texts are not those of the yellow either. */
const SWITCH = { ...CONTROL, "color.button.text.rest": "#eef6f2", "color.button.icon.rest": "#86dcdc" };

const image = (name) => `images/${name}.webp`;
const icon = (colour) => ({ "color.button.icon.rest": colour });
const YELLOW = icon("#ecc95e");
const PINK = icon("#f08bb4");

const piece = (at, name) => ({ at, image: image(name), style: BARE, icon: null });
const small = (at) => ({ at, image: image("plate"), style: null });

/**
 * The page of a folder: its piece at the left, all the height of it, is its first key. The others, two
 * columns wide, go four to a row; the ones with a colour have it in their icon.
 */
function folder(name, first, others) {
  const keys = others.map(([id, style = null], index) => [id, { at: [Math.floor(index / 4), 2 + (index % 4) * 2, 1, 2], image: image("panel"), style }]);
  return { rows: 3, cols: 10, cells: { [first]: piece([0, 0, 3, 2], name), ...Object.fromEntries(keys) } };
}

/** @type {import("../template-pictures/dress.mjs").Sheet} */
export const SHEET = {
  header: `Contraband: a workshop on a roof, in the rain. Its images are drawn by
ui/scripts/contraband/, and this file is written there too, from the buttons of
desktop/template.yaml: change them there, and where they go in sheet.mjs.`,
  name: "Contraband",
  version: "desktop",
  panelBackground: image("city"),
  theme: {
    "color.panel.background": "#0a131d",
    "color.sidebar.background": "#0a131d",
    "color.button.background.rest": "#111d26e6",
    "color.button.background.pressed": "#24505ce6",
    "color.button.background.toggled": "#d9b23c",
    "color.button.text.rest": "#eef6f2",
    "color.button.text.toggled": "#14110a",
    "color.button.icon.rest": "#86dcdc",
    "color.button.icon.toggled": "#14110a",
    "color.button.secondary.text.rest": "#ecc95e",
    "color.button.secondary.text.toggled": "#14110a",
    "color.button.border": "#6b98a0",
    "color.button.shadow": "#000000a6",
    "color.label.shadow": "#000000d9",
    "size.button.border-width": "0px",
    "size.button.radius": "4px",
    "size.button.halo": "0px",
    "size.button.backdrop-blur": "0px",
    "size.page.padding": "6px",
    "size.page.gap": "6px",
    "size.sidebar.padding": "6px",
    "size.sidebar.gap": "6px",
    "size.sidebar.width": "120px",
    "font.label.size": "12px",
    "font.label.weight": 700,
    "font.label.line-height": 1.2,
    "font.sublabel.size": "12px",
  },
  home: {
    rows: 4,
    cols: 10,
    cells: {
      clock: { at: [0, 0, 1, 2], image: image("hour"), style: AMBER, icon: "lucide:clock" },
      open_browser: piece([0, 2, 4, 2], "planet"),
      cpu: { at: [0, 4, 1, 2], style: SCREEN, look: "bar" },
      memory: { at: [0, 6, 1, 2], style: SCREEN, look: "bar" },
      volume_down: small([0, 8]),
      volume_up: small([0, 9]),
      open_apps: piece([1, 0, 3, 2], "case"),
      open_games: piece([1, 4, 3, 2], "pad"),
      open_windows: piece([1, 6, 3, 2], "terminal"),
      open_media: piece([1, 8, 3, 2], "stereo"),
    },
  },
  folders: {
    browser: folder("planet", "address_bar", [
      ["new_tab"], ["reopen_tab"], ["close_tab", PINK], ["full_screen"],
      ["previous_tab"], ["next_tab"], ["reload"], ["history", YELLOW],
      ["downloads", YELLOW],
    ]),
    apps: folder("case-tall", "launch_explorer", [
      ["launch_browser"], ["launch_calculator"], ["launch_onepassword"], ["launch_gemini"],
      ["launch_slack"], ["launch_telegram"], ["launch_whatsapp"], ["launch_discord", YELLOW],
      ["launch_spotify", YELLOW],
    ]),
    games: folder("pad-tall", "launch_steam", [["launch_battlenet"], ["launch_razer"]]),
    windows: folder("terminal-tall", "show_desktop", [
      ["copy"], ["cut"], ["paste"], ["undo"],
      ["redo"], ["select_all"], ["find"], ["screenshot", YELLOW],
      ["task_manager", YELLOW],
    ]),
    media: folder("stereo-tall", "play_pause", [["prev_track"], ["next_track"], ["stop_media", YELLOW], ["mute", PINK]]),
  },
  sidebar: {
    back: { image: image("bar-back"), style: CONTROL },
    lock: { image: image("bar-lock-off"), style: SWITCH, states: [{ image: image("bar-lock-on") }] },
    mouse: { image: image("bar-mouse-off"), style: SWITCH, states: [{ image: image("bar-mouse-on") }] },
    quit: { image: image("bar-quit"), style: CONTROL },
  },
};
