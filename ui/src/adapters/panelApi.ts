import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import type { WindowSize } from "../neededSize";
import type defaultThemeFixture from "../testing/fixtures/themes/default.json";
import { read } from "./reads";

export type ComponentDto = {
  id: string;
  /** The component's cell, zero-based. */
  row: number;
  col: number;
  /** The rows it covers from `row`. Absent when it is 1, as in the sidebar. */
  rowSpan?: number;
  /** The columns it covers from `col`. Absent when it is 1, as in the sidebar. */
  colSpan?: number;
  label: string | null;
  /**
   * The smaller line under the label, in the template's language and with its value written in:
   * never the button's name, only its description. Absent when it has none.
   */
  sublabel?: string;
  /**
   * What a tap does, by its nature only. `"none"` is a button with no tap: it only shows a value
   * Rust reads, in its `label`, and is never pressed.
   */
  actionKind: "game" | "app" | "keys" | "steps" | "hold" | "none";
  /**
   * The app action the component triggers (`"toggle_lock"`, `"launch"`, …), or null for game, key
   * and steps buttons. A `"launch"` opens a launcher once its press answers; which one, the view
   * does not say.
   */
  appAction: string | null;
  /** The image that fills the button: a key of `fetchTemplateImages()`. Absent when it has none. */
  imageId?: string;
  /** The small image next to the label, or alone: a key of `fetchTemplateImages()` too. Absent when it has none. */
  iconId?: string;
  /**
   * The icon is one Plinth brings, by name (`lucide:swords`): it is drawn as a mask in the colour
   * of the button's text, not as an image. Absent for an icon from a file, or none.
   */
  iconMask?: boolean;
  /** The label is hidden from view but stays the button's name. Absent when it is shown. */
  hideLabel?: boolean;
  /** The button's own colours, like `RenderView.theme` but with only the tokens its `style` gives. Absent when it has none. */
  style?: ThemeVars;
  /**
   * The button's long press: whether it would do what it says now. Absent when it has none. With
   * `enabled: false` it still fires, and Rust refuses it, but its effect is not drawn.
   */
  longPress?: { enabled: boolean };
  /**
   * The button's double tap: whether it would do what it says now. Absent when it has none, and
   * only then does a tap on it go out at once.
   */
  doubleTap?: { enabled: boolean };
  /** Whether a tap now would do what the key says: false when the lock or the view would refuse it. A key that is not enabled is dimmed but still presses: Rust decides what a press does. */
  enabled: boolean;
  /** What the button keeps running now: a key it holds down, a loop or a repeat. Absent when nothing. */
  active?: ActiveDto;
  /**
   * The button sends its keys while the pointer stays on it: it presses with `"down"` as the
   * pointer goes down, and `releasePress` as it lifts, leaves it or is cancelled. Absent when not.
   */
  repeats?: true;
  /** The widget the button shows, with what it says now. Absent when it has none. */
  widget?: WidgetDto;
};

/**
 * What a widget shows now, as Rust sends it: what its brain answered, already checked, and the colours of its drawing.
 * The colours of the key itself are in the button's `style`, and its image in `imageId`, as those of any other.
 */
export type WidgetDto = {
  /** Its drawing: a key of what `widget_looks` answers, `"performance-meter/radar"`. */
  look: string;
  /** Where the drawing goes: `square` beside the text, or over it on a key that is not wide, and `wide` under it. */
  shape: "square" | "wide";
  /** Whether the edge of the key beats in the alarm: only where the drawing asks for it. */
  beats: boolean;
  level: "ok" | "warn" | "alarm";
  /** What the brain tells its drawing, by name: whole numbers. */
  numbers: Record<string, number>;
  /** What can be changed of the drawing, by name, as CSS writes it: a colour `"#7dffa0"`, or a time `"4000ms"`. */
  parts: Record<string, string>;
  /** The value, its number already written in the language of the template; `null` when it cannot be read. */
  value: { text: string; unit: "percent" | "gb" } | null;
  /** The value is not shown, only the drawing and the name. */
  hideValue: boolean;
};

/**
 * What a button keeps running, by its kind, as Rust sends it: never its keys.
 * A loop or a repeat says how often a round starts, in milliseconds, so the button can beat with it.
 */
export type ActiveDto = { kind: "hold" } | { kind: "loop"; everyMs: number } | { kind: "repeat"; everyMs: number };

/**
 * A gesture other than the tap, as the `press` command names it: `down` is the pointer going
 * down on a button that `repeats`. A tap sends none.
 */
export type GestureKind = "longPress" | "doubleTap" | "down";

/** How long a press is held before it is a long press, and how soon a second tap makes a double tap, in milliseconds. */
export type Gestures = { longPressMs: number; doubleTapMs: number };

/** Image id (`"t1i0"`) → `data:` URI, for the template on screen. */
export type TemplateImages = Record<string, string>;

/**
 * The CSS custom property of a design token, like `"--plinth-color-button-background-rest"`: the
 * names of the default theme's variables in the fixture Rust writes (`tests/generated.rs`).
 */
export type ThemeToken = keyof (typeof defaultThemeFixture)["vars"];

/** CSS custom property → value (`"--plinth-color-button-background-rest"` → `"#262a3b"`), resolved by Rust. */
export type ThemeVars = Partial<Record<ThemeToken, string>>;

/** One page: its components and the size of its grid (the largest `row + rowSpan` and `col + colSpan`). */
export type PageDto = {
  components: ComponentDto[];
  rows: number;
  cols: number;
  /** The page's background, its own or the template's default, resolved by Rust: a key of `fetchTemplateImages()`. Absent when it has none. */
  backgroundId?: string;
};

/**
 * The template's effects, from the catalogue: how the page changes, how a
 * button reacts while held down, how it shows a long press coming, how it
 * shows the key its hold keeps down and how it shows the loop it runs. The
 * durations stay `pageTransitionMs`, `motion.press-feedback.duration` and
 * `gestures.longPressMs`; a loop beats with its `everyMs`.
 */
export type Effects = {
  pageTransition: "slide" | "fade" | "none";
  press: "lighten" | "sink" | "none";
  longPress: "fill" | "pulse" | "none";
  hold: "glow" | "none";
  loop: "pulse" | "glow" | "none";
};

/** A view's key in transport form (`root/main`): the UI only sends it back. */
export type ViewKey = string;
/**
 * Where the view sits: its deck, its page's place in it, from 0, and how many
 * pages it has; the open folders on the way to it, outermost first (none at
 * the root), each with the name to show, which Rust resolves (the folder's
 * `name`, or its id); and the page's `name`, `null` without one.
 */
export type Location = {
  deck: string;
  pageIndex: number;
  pageCount: number;
  trail: { id: string; name: string }[];
  pageName: string | null;
};
/** The view on screen: its key, where it sits and its page. */
export type ViewDto = { key: ViewKey; location: Location; page: PageDto };
/** How this answer's view came from the one before, as Rust decides it. */
export type NavTransition = "none" | "next" | "prev" | "push" | "pop" | "replace";
/** A change of view the UI asks for, as `NavIntentDto` in Rust reads it. */
export type NavIntent =
  | { kind: "nextPage" }
  | { kind: "prevPage" }
  | { kind: "goToPage"; page: string }
  | { kind: "openFolder"; folder: string }
  | { kind: "back" }
  | { kind: "home" };

export type RenderView = {
  /** How many templates the panel has loaded: a new one is a new generation, never a change of page. */
  generation: number;
  /** The language the template is shown in, `es`; `null` when nothing says which it is. */
  language: string | null;
  /** The view on screen. */
  view: ViewDto;
  /** How `view` came from the one before. */
  transition: NavTransition;
  locked: boolean;
  /** Whether a swipe now would change page, as Rust decides it from the lock and the template: the page drags only when it is `true`. */
  canSwipe: boolean;
  sidebar: ComponentDto[];
  /** Whether the sidebar draws its indicator strip, as Rust decides it from the template as loaded: more than one page at the root, or a folder. */
  sidebarIndicator: boolean;
  sidebarSide: BarSide;
  /** The name of the template's theme, `default` when it names none. The panel carries it in `data-plinth-theme` for tests only: no CSS selector depends on it. */
  themeName: string;
  theme: ThemeVars;
  /** How long the change of page takes, from `motion.page-transition.duration`. */
  pageTransitionMs: number;
  effects: Effects;
  /** The template's gesture times. */
  gestures: Gestures;
  /** The square keys of the page area at the panel's size: `cols` × `rows` keys of `keySize` px, the key size in use or the theme's `size.button.min`, whichever is larger. */
  grid: KeyGrid;
  /** How the panel moves, as the user chose it in the settings: Rust sends it, the UI only follows it. */
  motion: MotionMode;
  /** How much the pictures of the template move, as the user chose it in the settings. */
  movingPictures: MovingPictures;
  /** Whether the mouse is kept off the panel, as the user last chose it, whether or not it acts now: a mouse button shows pressed while it is `true`. */
  mouseGuard: boolean;
  /** The one image behind the whole panel, pages and sidebar alike, that stays still when the page changes: a key of the template's images. Absent when the template has none. */
  panelBackgroundId?: string;
};

/**
 * As many square keys as fit the page area, their side in pixels, and how the
 * page lays out its buttons: `fill` stretches the page's own grid over the
 * area, every key at least `keySize`; `fixed` draws the square keys, centred,
 * with empty slots.
 */
export type KeyGrid = { cols: number; rows: number; keySize: number; mode: LayoutMode };

/** How a page lays out its buttons, as Rust names it (`GridDto.mode`). */
export type LayoutMode = "fill" | "fixed";

/**
 * How the panel moves, as Rust names it: `always` slides and zooms even when
 * the system asks for less motion, `system` does as the system asks, and
 * `reduced` fades even when the system animates.
 */
export type MotionMode = "system" | "always" | "reduced";

/**
 * How much the pictures of a template move, as Rust names it: `quality` as they are drawn, `balanced` at
 * about ten frames a second where it can be done, and `performance` not at all.
 */
export type MovingPictures = "quality" | "balanced" | "performance";

/** The side of the panel the sidebar is on. */
export type SidebarSide = "left" | "right";

/** Where the sidebar is drawn: on a side, or in a row over or under the page on a device held upright. */
export type BarSide = SidebarSide | "top" | "bottom";

/**
 * The view of the panel now. `shown` is the generation of the one on screen when only a newer view of
 * that same template is wanted: Rust then knows that another template has not been seen yet.
 */
export function renderState(shown?: number): Promise<RenderView> {
  return shown === undefined ? invoke<RenderView>("render_state") : invoke<RenderView>("render_state", { shown });
}

/** The images of the template on screen, once per template: the view only carries their ids. */
export function fetchTemplateImages(): Promise<TemplateImages> {
  return invoke<TemplateImages>("template_images");
}

/** The drawings of the widgets, each an SVG by its name, `performance-meter/radar`. Like the images, once per template. */
export function fetchWidgetLooks(): Promise<Record<string, string>> {
  return invoke<Record<string, string>>("widget_looks");
}

/**
 * A press on `componentId`, made on the view of key `viewKey`: Rust refuses it
 * if that view is no longer on screen. `touch` says a finger made it; it is
 * sent only when `true`, so a press with the mouse or the keyboard carries
 * just the component and the view. `gesture` says a long press or a double
 * tap made it; it is sent only then, so a tap carries none. `confirmed` says
 * the user was asked and said yes: Rust closes Plinth with nothing less, and
 * only the answer of the question sends it. `null` when Rust
 * dropped the press because a press on a button that blocks the others
 * (`block_other_presses`) was still running: nothing was sent and the view
 * did not change.
 */
export function press(
  componentId: string,
  viewKey: ViewKey,
  touch: boolean,
  gesture?: GestureKind,
  confirmed?: boolean,
): Promise<RenderView | null> {
  return invoke<RenderView | null>("press", {
    componentId,
    viewKey,
    ...(touch && { touch: true }),
    ...(gesture !== undefined && { gesture }),
    ...(confirmed === true && { confirmed: true }),
  });
}

/**
 * The pointer that went down on `componentId`, a button that repeats, lifted,
 * left it or was cancelled: Rust stops the repeat and answers with the view.
 * Never dropped, as a press can be, so never `null` in practice.
 */
export function releasePress(componentId: string): Promise<RenderView | null> {
  return invoke<RenderView | null>("release_press", { componentId });
}

/**
 * The last finger left the panel a moment ago: Rust puts the mouse pointer
 * back where it was before the touch, as it does before the keys of a press
 * made with a finger, and stops every repeat, telling `panel-changed` if one
 * ran.
 */
export function touchEnded(): Promise<void> {
  return invoke<void>("touch_ended");
}

/** A change of view, such as a swipe's next page. */
export function navigate(intent: NavIntent): Promise<RenderView> {
  return invoke<RenderView>("navigate", { intent });
}

/** Sent by Rust when the panel changes outside a command (a template picked in the tray). */
export const PANEL_CHANGED_EVENT = "panel-changed";

/** What it carries when only the language of what is shown changed. Same text in `commands.rs`. */
export const ONLY_LANGUAGE = "language";

/**
 * Calls `handler` on every panel change, and tells it whether only the language of what is shown changed;
 * resolves to the function that stops listening.
 */
export function onPanelChanged(handler: (onlyLanguage: boolean) => void): Promise<() => void> {
  return listen<string | null>(PANEL_CHANGED_EVENT, (event) => handler(event.payload === ONLY_LANGUAGE));
}

/**
 * Sent by Rust when something Plinth settings shows changed outside it: a press on the panel changed
 * whether the mouse is kept off it or the side of the sidebar, the displays changed, or the templates
 * were read again.
 */
export const SETTINGS_CHANGED_EVENT = "settings-changed";

/** Calls `handler` every time that happens; resolves to the function that stops listening. */
export function onSettingsChanged(handler: () => void): Promise<() => void> {
  return listen(SETTINGS_CHANGED_EVENT, () => handler());
}

/** Sent by Rust to every window when Plinth speaks another language, with its tag. */
export const LANGUAGE_CHANGED_EVENT = "language-changed";

export function onLanguageChanged(handler: (tag: string) => void): Promise<() => void> {
  return listen<string>(LANGUAGE_CHANGED_EVENT, (event) => handler(event.payload));
}

/**
 * The language of Plinth: the one chosen, or null for the system's; the tag of the one that would
 * be; and those there are to choose, each by its own name.
 */
export type LanguageSettings = { chosen: string | null; system: string; offered: { tag: string; name: string }[] };

export function languageSettings(): Promise<LanguageSettings> {
  return read<LanguageSettings>("language_settings");
}

/**
 * Makes the settings window at least of `size`, or as tall as its display lets it, unless the user gave it another size. If it
 * cannot be so wide nothing changes, and it answers with the width it can have.
 */
export function fitSettingsWindow({ width, height }: WindowSize): Promise<number | null> {
  return invoke<number | null>("fit_settings_window", { width, height });
}

/** Sent by Rust to the settings when their window may have room it did not have: it is restored, or on another display. */
export const SETTINGS_ROOM_EVENT = "settings-room";

export function onSettingsRoom(handler: () => void): Promise<() => void> {
  return listen(SETTINGS_ROOM_EVENT, () => handler(), { target: "settings" });
}

/** Shows Plinth and its templates in the language `tag`, or in the system's with null, and answers with what is saved. */
export function setLanguage(tag: string | null): Promise<LanguageSettings> {
  return read<LanguageSettings>("set_language", { tag });
}

/**
 * Sent by Rust when the value or the face of a button on screen changed, as a clock that turns a
 * minute: the UI asks for the view again, without the images.
 */
export const READINGS_CHANGED_EVENT = "panel-readings";

/** Calls `handler` every time a value on screen changes; resolves to the function that stops listening. */
export function onReadingsChanged(handler: () => void): Promise<() => void> {
  return listen(READINGS_CHANGED_EVENT, () => handler());
}

/** Sent by Rust when a template picked in the tray does not load, and the panel keeps its template; or when one was not all deleted. */
export const TEMPLATE_ERROR_EVENT = "template-error";

/** Why something failed, as Rust says it: in the language of Plinth, and in English in `original` when that is another. */
export type Reason = { message: string; original: string | null };

/** What a command was refused with, as a `Reason`. */
export function reasonOf(refusal: unknown): Reason {
  if (typeof refusal === "object" && refusal !== null && "message" in refusal && !(refusal instanceof Error)) {
    return { original: null, ...(refusal as { message: string }) };
  }
  return { message: String(refusal), original: null };
}

/**
 * Why a template did not load: its label in the tray menu and the reason. With `deleting`, why not all was done of deleting
 * it, told here once the settings are closed: the applications that still have it, if it is gone, or none.
 */
export type TemplateError = { name: string; deleting?: string[] } & Reason;

/**
 * What did not load when Plinth started, once: the last template first, then
 * `launchers.json`. The panel asks as it starts, since Rust could not tell it
 * then; what fails later is told with `template-error`. With the panel off this
 * computer they are only for Plinth settings, with what failed in the tray, which opened them.
 */
export function startupErrors(): Promise<TemplateError[]> {
  return invoke<TemplateError[]>("startup_errors");
}

/** The label Rust gives this window: the settings and the import have theirs as the hash of the page. */
function ownLabel(): string {
  return window.location.hash.slice(1) || "main";
}

/** Calls `handler` with every template that did not load that is told to this window, and to no other; resolves to the function that stops listening. */
export function onTemplateError(handler: (e: TemplateError) => void): Promise<() => void> {
  return listen<TemplateError>(TEMPLATE_ERROR_EVENT, (event) => handler(event.payload), { target: ownLabel() });
}

/**
 * A display the system has now: its `id`, null when the system names none and so it cannot be saved;
 * its name for the user; its place and size among the others, in physical pixels; how many of those
 * are a CSS pixel; and whether it is the main one.
 */
export type Display = {
  id: string | null;
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  scale: number;
  primary: boolean;
};

/** The side of a page key: 64, 80 or 96 px, or the theme's `size.button.min` when larger. */
export type KeySize = "small" | "medium" | "large";

/**
 * Where the panel goes: a display by its `id`, or null for the window on the
 * primary one, and whether it covers it; the side of its keys the user chose
 * (`keySize`) and the one the panel uses (`keyInUse`): with `fixed`, the
 * largest up to that one that fits, and with `fill` always `small`; the sides
 * that fit the panel with the template on it, from the smallest
 * (`keysThatFit`), and whether they all give the same keys, those the template
 * asks for (`templateSetsKeys`), both whatever the layout; how the page lays
 * the keys out; how the panel moves; whether the mouse is kept off it; the
 * side of its sidebar; the rows, and keys in a row, that fit the panel with
 * the keys in use, as Rust counts them; the panel's size, in CSS pixels; and
 * where the panel really is (`placed`), which is the window on the main
 * display while the chosen one is missing or no template fits it. Its
 * `monitor` is null when that display has no `id`. `onScreen` is whether the
 * panel is shown on this computer.
 */
export type DisplaySettings = {
  monitor: string | null;
  fullScreen: boolean;
  keySize: KeySize;
  keyInUse: KeySize;
  keysThatFit: KeySize[];
  templateSetsKeys: boolean;
  layout: LayoutMode;
  motion: MotionMode;
  movingPictures: MovingPictures;
  keepMouseOff: boolean;
  keepWindowsOff: boolean;
  sidebarSide: SidebarSide;
  fitRows: number;
  fitCols: number;
  panelWidth: number;
  panelHeight: number;
  placed: { monitor: string | null; fullScreen: boolean };
  onScreen: boolean;
};

/** The displays connected now, in the system's order. */
export function listDisplays(): Promise<Display[]> {
  return read<Display[]>("list_displays");
}

/** The display settings as saved. */
export function displaySettings(): Promise<DisplaySettings> {
  return read<DisplaySettings>("display_settings");
}

/** Saves `s` and moves the panel at once; resolves to the settings as saved, or rejects with the reason in text. */
export function setDisplaySettings(s: DisplaySettings): Promise<DisplaySettings> {
  return read<DisplaySettings>("set_display_settings", { monitor: s.monitor, fullScreen: s.fullScreen });
}

/** Saves the key size and redraws the panel at once; resolves to the settings as saved, or rejects with the reason in text. */
export function setKeySize(size: KeySize): Promise<DisplaySettings> {
  return read<DisplaySettings>("set_key_size", { keySize: size });
}

/** Saves the layout and redraws the panel at once; resolves to the settings as saved, or rejects with the reason in text. */
export function setLayout(layout: LayoutMode): Promise<DisplaySettings> {
  return read<DisplaySettings>("set_layout", { layout });
}

/** Saves how the panel moves and redraws it at once; resolves to the settings as saved, or rejects with the reason in text. */
export function setMotion(motion: MotionMode): Promise<DisplaySettings> {
  return read<DisplaySettings>("set_motion", { motion });
}

/** Saves how much the pictures of the template move, and they change at once; resolves to the settings as saved, or rejects with the reason in text. */
export function setMovingPictures(movingPictures: MovingPictures): Promise<DisplaySettings> {
  return read<DisplaySettings>("set_moving_pictures", { movingPictures });
}

/** Saves whether the mouse is kept off the panel; resolves to the settings as saved, or rejects with the reason in text. */
export function setKeepMouseOff(on: boolean): Promise<DisplaySettings> {
  return read<DisplaySettings>("set_keep_mouse_off", { on });
}

/** Saves whether the windows of other applications are kept off the panel; resolves to the settings as saved, or rejects with the reason in text. */
export function setKeepWindowsOff(on: boolean): Promise<DisplaySettings> {
  return read<DisplaySettings>("set_keep_windows_off", { on });
}

/**
 * Saves whether the panel is shown on this computer, and shows it or takes it away at once; resolves to the
 * settings as saved. Rejects with the reason in text when they could not be saved: it holds until Plinth closes,
 * and `settings-changed` has them read again.
 */
export function setPanelOnScreen(on: boolean): Promise<DisplaySettings> {
  return read<DisplaySettings>("set_panel_on_screen", { on });
}

/** Saves the side of the sidebar and redraws the panel at once; resolves to the settings as saved, or rejects with the reason in text. */
export function setSidebarSide(side: SidebarSide): Promise<DisplaySettings> {
  return read<DisplaySettings>("set_sidebar_side", { side });
}

/**
 * A template the settings can choose: its key, and its name in the tray's menu, marked there when it does not load or
 * fit. In `builtin` and `user` it says more: the `game` it is for, empty if it cannot be read; the `applications` that
 * use it, by their names; and the `problem` that keeps it from the panel.
 */
export type TemplateChoice = {
  key: string;
  label: string;
  game: string;
  applications: string[];
  problem: Reason | null;
};

/**
 * The templates, in the two groups of the tray's menu. `active` is the one on the panel, null for
 * the one compiled into Plinth; `app`, the application in use when that one is its own; `waiting`,
 * the one the user chose when it is not on the panel; `locked`, whether the panel is, so its
 * template does not change; `panelOff`, whether the panel is off this computer: `active` is then what it
 * will have when it is back, it asks nothing and no application changes it; `question`, the one the panel is asking about; `embedded`, the title of
 * the one compiled into Plinth, which has no file.
 */
export type TemplateList = {
  active: TemplateChoice | null;
  app: string | null;
  waiting: TemplateChoice | null;
  locked: boolean;
  panelOff: boolean;
  question: TemplateChoice | null;
  builtin: TemplateChoice[];
  user: TemplateChoice[];
  embedded: string;
};

/** The templates in both folders now. */
export function listTemplates(): Promise<TemplateList> {
  return read<TemplateList>("list_templates");
}

/** Puts the template `key` on the panel, or rejects with the reason in text and the panel keeps its own. */
export function setTemplate(key: string): Promise<void> {
  return read<void>("set_template", { key });
}

/** Copies the template `key`, as its file is, to the user's, and gives the key of the copy; or rejects with the reason. */
export function duplicateTemplate(key: string): Promise<string> {
  return invoke<string>("duplicate_template", { key });
}

/** A template that has just been made; same shape as Rust's `CreatedDto`. */
export interface Created {
  key: string;
  /** The one it got: with a number, if the one asked for was taken. */
  title: string;
  /** Whether it is on the panel, the panel asks first, it is locked, or it cannot be there. */
  put: "put" | "asked" | "locked" | "refused";
  /** Why it cannot be there, when it is `refused`. */
  why: Reason | null;
}

/**
 * Makes one of the user's with this title, for this game, empty if nobody wrote one, from the template `from`
 * or blank, and puts it on the panel if it can be; or rejects with why, and there is no new one.
 */
export function createTemplate(title: string, game: string, from: string | null): Promise<Created> {
  return invoke<Created>("create_template", { title, game, from });
}

/**
 * Gives the user's template `key` this title and this game, at once; or rejects with why, and nothing
 * changes. One that is null was not touched, and stays as it is in the file.
 */
export function renameTemplate(key: string, title: string | null, game: string | null): Promise<void> {
  return invoke<void>("rename_template", { key, title, game });
}

/**
 * What came of deleting a template; same shape as Rust's `DeletedDto`. It is gone (`done`), and `still` has the
 * applications that go on with it, and why; it cannot go to the Recycle Bin, so it is where it was (`noBin`); or
 * Windows asked, and the user said no (`kept`).
 */
export type Deleted = { kind: "done"; still: Saved["still"] } | { kind: "noBin" } | { kind: "kept" };

/**
 * Deletes the user's template `key`: it goes to the Recycle Bin or, `forGood`, nowhere it can be taken back from,
 * which is only for who has said yes to that. It rejects with why, and then nothing changes.
 */
export function deleteTemplate(key: string, forGood: boolean): Promise<Deleted> {
  return invoke<Deleted>("delete_template", { key, forGood });
}

/** Asks for a Stream Deck profile and opens its window, as the tray does. */
export function importProfile(): Promise<void> {
  return invoke<void>("import_profile");
}

/** Reads the templates and the launchers again, as the tray does. */
export function reloadLibrary(): Promise<void> {
  return invoke<void>("reload_library");
}

/** Opens the folder of the user's templates, as the tray does. */
export function openLibraryFolder(): Promise<void> {
  return invoke<void>("open_library_folder");
}

/** Fired by Rust when the panel has something to ask, or nothing any more; same name in `applications.rs`. */
export const TEMPLATE_QUESTION_EVENT = "template-question";

/**
 * Whether to put the template `asked` on the panel in place of `onPanel`, while the application
 * `app` is in use, which has `uses`. The templates are as people call them.
 */
export type TemplateQuestion = { id: number; app: string; uses: string; onPanel: string; asked: string };

/** Calls `handler` with every question, and with null when there is none any more. Resolves to the function that stops it. */
export function onTemplateQuestion(handler: (question: TemplateQuestion | null) => void): Promise<() => void> {
  return listen<TemplateQuestion | null>(TEMPLATE_QUESTION_EVENT, (event) => handler(event.payload));
}

/** What the panel has to ask now. */
export function templateQuestion(): Promise<TemplateQuestion | null> {
  return invoke<TemplateQuestion | null>("template_question");
}

/** Answers the question `id`. One that is not being asked any more does nothing. */
export function answerTemplateQuestion(id: number, change: boolean): Promise<void> {
  return invoke<void>("answer_template_question", { id, change });
}

/** An application with a template of its own; `problem` is why the panel cannot show it, if it cannot. */
export type Application = { program: string; name: string; template: TemplateChoice; problem: Reason | null };

/**
 * The applications with a template, in their order. `supported` says whether this system tells which
 * application is in front; `error`, why their file could not be read.
 */
export type Applications = { supported: boolean; applications: Application[]; error: string | null };

/** An application that can have a template; `title` is what its window says, empty for one chosen by its file. */
export type OpenApplication = { program: string; name: string; title: string };

/** The applications with a template of their own. */
export function listApplications(): Promise<Applications> {
  return read<Applications>("list_applications");
}

/** The applications open now that have none. */
export function openApplications(): Promise<OpenApplication[]> {
  return read<OpenApplication[]>("open_applications");
}

/** Asks the user for the file of a program: `null` if they pick none, and rejects with why it cannot be added. */
export function chooseApplicationFile(): Promise<OpenApplication | null> {
  return invoke<OpenApplication | null>("choose_application_file");
}

/** Gives `program` its template and answers with all of them, or rejects with why and nothing changes. */
export function setApplication(program: string, name: string, template: string): Promise<Applications> {
  return read<Applications>("set_application", { program, name, template });
}

/** Takes the template of `program` away and answers with those left. */
export function removeApplication(program: string): Promise<Applications> {
  return read<Applications>("remove_application", { program });
}

/**
 * A pair of a template's colours that falls short of its contrast: the button, by its id, or null
 * for the theme; its tone; the two tokens, the text or border and what is behind it; the ratio
 * they have, from 1 to 21, and the one they need (4.5 for text, 3 for a border).
 */
export type ContrastFailure = {
  component: string | null;
  tone: string | null;
  foreground: string;
  background: string;
  ratio: number;
  required: number;
};

/** A language of a template, and how many of its texts do not have it. */
export type LanguageCheck = { tag: string; missing: number };

/**
 * Something a template says of a widget, `widget` by its key, that is not used as it is written or is not seen. Each thing
 * is named as its file writes it: `at` is a part by its look, `radar.turn`, or a setting by itself, `cpu_warn`.
 */
export type WidgetCheck = { widget: string } & (
  /** Its file is a link or cannot be opened, is no YAML, is over 64 KB, or is of another version; or it is one more than the sixteen that are read. */
  | { kind: "notRead" | "notYaml" | "tooLarge" | "unknownVersion" | "tooMany" }
  | { kind: "unknownLook"; look: string }
  | { kind: "unknownPart"; look: string; part: string }
  | { kind: "unknownSetting"; setting: string }
  | { kind: "unknownKey" | "wrongKind" | "outOfRange" | "imageNotRead" | "crossed"; at: string }
  /** The button `button` asks for it, and nobody has it. */
  | { kind: "missing"; button: string }
  /** A colour that is not told from the key it is on in that level, with the ratio they have and the one they need. */
  | { kind: "contrast"; look: string; part: string; level: WidgetDto["level"]; ratio: number; required: number }
  /** Its colours cannot be measured over a picture. */
  | { kind: "overImage"; look: string }
);

/**
 * What there is to say of a template: the pairs of its colours that fall short of their contrast, the languages it is in,
 * and what is wrong with what it says of its widgets: of a long list, the first ones, and how many more there are.
 */
export type TemplateCheck = { contrast: ContrastFailure[]; languages: LanguageCheck[]; widgets: WidgetCheck[]; moreWidgets?: number };

/** What there is to say of the active template: a warning, as the template stays on screen. */
export function templateChecks(): Promise<TemplateCheck> {
  return read<TemplateCheck>("template_checks");
}

/** A value of a setting of a plugin. */
export type PluginValue = number | boolean | string;

/** A setting of a plugin, with what it has on the panel of this computer. */
export type PluginSetting = {
  id: string;
  label: string;
  kind: "number" | "flag" | "choice";
  /** The one it has, already moved if it had to be. */
  value: PluginValue;
  /** Who says it: as it comes, the template on the panel, whose title is `fromTitle`, or the user. */
  from: "builtIn" | "template" | "user";
  fromTitle: string | null;
  /** What there would be without the user's, as it is said and never moved: of one that `moved`, what it was. */
  back: PluginValue;
  min?: number;
  max?: number;
  /** The setting it is always under: neither goes past the other. */
  below?: string;
  of?: { id: string; label: string }[];
  /** Plinth moved it, because the user's crosses it. */
  moved: boolean;
};

/**
 * A plugin as its page shows it. `stopped` says why it stopped by itself, and it is off then. `unread` is there while what was
 * chosen of it is not known, and says why: what the rest says is as it comes.
 */
export type PluginDto = {
  id: string;
  name: string;
  description: string;
  version: string;
  builtIn: boolean;
  on: boolean;
  stopped: string | null;
  unread?: string;
  settings: PluginSetting[];
  usedBy: { title: string; buttons: number }[];
};

/** What the panel is told of a plugin that stopped by itself, for its error strip. */
export type PluginStopped = { name: string; reason: string };

/** The event of `onPluginStopped`. Same name in `crates/plinth-tauri/src/plugins.rs`. */
export const PLUGIN_STOPPED_EVENT = "plugin-stopped";

/** Calls `handler` as a plugin stops by itself: `takePluginStops` says which. Resolves to the function that stops listening. */
export function onPluginStopped(handler: () => void): Promise<() => void> {
  return listen(PLUGIN_STOPPED_EVENT, () => handler());
}

/** The plugins that stopped by themselves and nobody was told of, once: who asks has to say it. */
export function takePluginStops(): Promise<PluginStopped[]> {
  return invoke<PluginStopped[]>("take_plugin_stops");
}

/** The plugins there are, with what their settings have on the panel of this computer. */
export function listPlugins(): Promise<PluginDto[]> {
  return read<PluginDto[]>("list_plugins");
}

/** Turns a plugin on, which also tries again one that stopped, or off; resolves to all of them, or rejects with why and nothing changes. */
export function setPluginOn(id: string, on: boolean): Promise<PluginDto[]> {
  return read<PluginDto[]>("set_plugin_on", { id, on });
}

/**
 * Gives a setting of a plugin the user's `value`, or takes the user's away with `null`; resolves to all of them, or rejects with
 * why and nothing changes. Without `keep`, which is while a button is held down, only the panels have it, until the next change.
 */
export function setPluginSetting(id: string, setting: string, value: PluginValue | null, keep: boolean): Promise<PluginDto[]> {
  return read<PluginDto[]>("set_plugin_setting", { id, setting, value, keep });
}

/** Where a button is: a page of the root (`folder` null) or of a folder, or the sidebar. */
export type EditPlace = { kind: "page"; folder: string | null; page: string } | { kind: "sidebar" };

/** A step of a macro, its keys as the template writes them (`shift+m`). `other` is one the editor does not know. */
export type EditStep =
  | { kind: "keys"; keys: string[]; holdMs: number | null }
  | { kind: "wait"; ms: number }
  | { kind: "app"; action: string }
  | { kind: "other"; action: string };

/** What a gesture does. An `app` action is of the panel (`app.back`); `other` is one the editor does not know. */
export type EditAction =
  | { kind: "keys"; keys: string[] }
  | { kind: "steps"; steps: EditStep[] }
  | { kind: "hold"; key: string }
  | { kind: "repeat"; keys: string[]; everyMs: number }
  | { kind: "loop"; steps: EditStep[]; asKeys: boolean; everyMs: number }
  | { kind: "app"; action: string }
  | { kind: "other"; action: string };

/** A picture of a button: an icon Plinth brings by its name, a file of the template, or one that was chosen and is not saved yet. */
export type Picture = { kind: "named"; name: string } | { kind: "file"; path: string } | { kind: "new"; id: number };

/**
 * How a button looks, or one of its states, as the template writes it: `style` has the colour of each token it
 * changes, `hideLabel` is always false in a state, and `sublabel`, the second text, is only to be read.
 */
export type Look = {
  icon: Picture | null;
  image: Picture | null;
  hideLabel: boolean;
  tone: string | null;
  style: Record<string, string>;
  sublabel: string | null;
};

/**
 * What a button shows and sends in one of its states: `on`, `off`, `above 80` or `below 10`. What it does not have
 * is the button's. `labelLanguage` is the one its name is written in, as that of the button.
 */
export type EditFace = {
  value: string;
  label: string | null;
  labelLanguage: string | null;
  tap: EditAction | null;
  look: Look;
};

/** Whether the panel shows a button: not one that opens an application that is not here, nor one that leads nowhere. */
export type EditOnPanel = { kind: "shown" } | { kind: "noLauncher"; name: string } | { kind: "leadsNowhere" };

/**
 * What a gesture of a button does in another language than the one it was opened in; `language` is null for what the
 * button does on its own, beside its others. `shown` says that it is what is shown, being nothing in the one of the user.
 */
export type EditApart = { gesture: "tap" | "longPress" | "doubleTap"; language: string | null; shown: boolean; action: EditAction };

/**
 * A button of a template, with its texts and its keys in the languages it was opened in:
 * `labelLanguage` and `keysLanguage` say which, when it has them in several, and
 * `changesEveryLanguage` whether another kind of action takes the keys of all of them away. `copyOf`
 * is the button it is a copy of, by its id in the text the draft is made of. `apart` is what it does in the other
 * languages, and is not there without them.
 */
export type EditButton = {
  id: string;
  place: EditPlace;
  row: number;
  col: number;
  rowSpan: number;
  colSpan: number;
  label: string;
  labelLanguage: string | null;
  tap: EditAction | null;
  longPress: EditAction | null;
  doubleTap: EditAction | null;
  faces: EditFace[];
  shows: boolean;
  look: Look;
  copyOf: string | null;
  keysLanguage: string | null;
  changesEveryLanguage: boolean;
  apart?: EditApart[];
  /** What of the computer it shows as a text, which a widget can show too, and in what. Absent when it is nothing of that. */
  reads?: EditReads | null;
  /** Its widget. Absent when it has none. */
  widget?: EditWidget | null;
  onPanel: EditOnPanel;
};

/**
 * What of the computer a button shows as a text, and in what. `ownPace` is there, and true, if it is not read as often as
 * a widget, which is every two seconds.
 */
export type EditReads = { measure: "cpu" | "memory"; unit: "percent" | "gb"; ownPace?: boolean };

/** The widget of a button, as the template writes it: what it does not say is as the widget comes. */
export type EditWidget = { name: string; look: string | null; params: Record<string, number | boolean | string>; hideValue: boolean };

/**
 * What a template writes for a part of a look of a widget: a colour as `#rrggbb`, or `#rrggbbaa` if it is not opaque; a
 * picture, a file by its path from the folder of the template; or how long something takes.
 */
export type PartValue = { kind: "colour"; colour: string } | { kind: "image"; image: Picture } | { kind: "time"; ms: number };

/** What a template changes of the looks of a widget: the parts of each look, by its name. */
export type WidgetLooks = Record<string, Record<string, PartValue>>;

/** A widget there is, in the language of Plinth; it is not `on` when the user has it off. Each look with its drawing, an SVG. */
export type WidgetCardDto = {
  id: string;
  name: string;
  on: boolean;
  /** Why what the template changes of it can only be changed by hand, in its file. Absent when it can be changed here. */
  byHand?: Reason;
  params: { id: string; label: string; of: { id: string; label: string }[]; default: string }[];
  looks: {
    id: string;
    label: string;
    shape: "square" | "wide";
    drawing: string;
    /** One that is `onKey` is of the key, and the others of the drawing. */
    parts: { id: string; label: string; kind: "colour" | "image" | "time"; onKey?: boolean; min?: number; max?: number; default?: number }[];
  }[];
};

/** A page, its size now and the least one its template asks for. `nameLanguage` says which one its name is in, when it has it in several. */
export type EditPage = {
  place: EditPlace;
  name: string | null;
  nameLanguage: string | null;
  rows: number;
  cols: number;
  minRows: number;
  minCols: number;
  /** The picture behind its buttons, or null for that of the template. */
  background: Picture | null;
};

/** What a folder does once a button of its pages has sent its keys: it closes, goes back to the first page or stays open. */
export type AfterPress = "close" | "home" | "stay";

/** A folder, and the one it is opened from, null for the root. `nameLanguage` is as that of a page. */
export type EditFolder = { id: string; name: string | null; nameLanguage: string | null; afterPress: AfterPress; parent: string | null };

/** The theme of a template: the one of Plinth it writes, null for none, which is `default`; and how many values of its own it has over it. */
export type EditTheme = { base: string | null; own: number };

/** A template to edit: what `open_editor` gives, and the draft `check_edit` and `save_edit` take. */
export type EditTemplate = {
  pages: EditPage[];
  folders: EditFolder[];
  buttons: EditButton[];
  theme: EditTheme;
  /** The picture behind every page that has none of its own. */
  background: Picture | null;
  /** The one behind the whole panel, the sidebar too. */
  panelBackground: Picture | null;
  longPressMs: number;
  doubleTapMs: number;
  /** What it changes of the looks of each widget, by its id, for all its buttons that have it. Absent when it is nothing. */
  widgetLooks?: Record<string, WidgetLooks>;
};

/** A theme of Plinth, with some of its colours and sizes, by the custom properties of the panel, to draw a sample of it. */
export type ThemeSample = { name: string; vars: Record<string, string> };

/** Whether an image moves: it is absent if not. Its copies are asked for apart (`pictureCopies`). */
export type Moving = { moves?: boolean };

/** The image of a button; `mask` says it is drawn in the colour of the text. */
export type EditorImage = { uri: string; mask: boolean } & Moving;

/** Something a button can open; not `shown` when it is not on this computer, or the user hid it. */
export type Launcher = { name: string; shown: boolean };

/**
 * The template on the panel, to edit it: its key, null for the one compiled into Plinth; whether it
 * is one of the user's (`own`), and if not how the copy it is saved in would be called (`copyName`); how many rows and columns fit the panel and its window, and buttons
 * its sidebar; the number of the text it was read from (`revision`), and those of the texts a draft can be made
 * of (`bases`), that one and what it was before each save; the `images` of its buttons, by their `pictureKey`; and why it can only be looked at, if so.
 */
export type Editor = {
  key: string | null;
  label: string;
  own: boolean;
  copyName: string | null;
  template: EditTemplate;
  maxRows: number;
  maxCols: number;
  windowRows: number;
  windowCols: number;
  maxSidebar: number;
  revision: number;
  bases: number[];
  images: Record<string, EditorImage>;
  launchers: Launcher[];
  /** The themes the template can go on. */
  themes: ThemeSample[];
  /** The widgets a button can have. */
  widgets: WidgetCardDto[];
  readOnly: Reason | null;
};

/**
 * What is wrong with a draft: `reason` names it, and the rest says where, when it is of a button, of a page (`place`)
 * or of a folder; `face` is the state of the button it is in, by its place among its `faces`.
 */
export type EditProblem = Reason & {
  reason: string;
  button: string | null;
  face: number | null;
  gesture: "tap" | "longPress" | "doubleTap" | null;
  step: number | null;
  place: EditPlace | null;
  folder: string | null;
};

/**
 * What was saved: a copy, for a template of Plinth. `notShown` is why the panel, which shows another
 * template, could not show it, and `still` the applications that go on with the one it is a copy of, and why.
 */
export type Saved = {
  key: string;
  label: string;
  revision: number;
  notShown: Reason | null;
  still: { applications: string[]; reason: Reason } | null;
  /** The file each new picture is now, by its number. */
  pictures: Record<string, string>;
  /** Why the file of a template that is a folder now is still there. */
  left: Reason | null;
  /** Why it could not be kept that a template that is a folder now is the one the user chose: its file is still there. */
  unchosen?: Reason | null;
};

/**
 * Why a draft was not saved; `changed` when its file is not as it was opened, and `becomesFolder` when the template
 * has to be a folder, which would be called so, and the user has not said yes to that name. With `halfSaved` the file of a
 * widget is the new one and the template is not.
 */
export type NotSaved = Reason & { changed: boolean; halfSaved?: boolean; becomesFolder: string | null };

/**
 * A picture the user chose, which is not saved yet; `was` is the size it had, if it was made smaller, and `weighed`, the
 * bytes it had and has, if only they changed.
 */
export type Picked = {
  id: number;
  name: string;
  uri: string;
  width: number;
  height: number;
  was: [number, number] | null;
  weighed?: [number, number] | null;
} & Moving;

/** Asks for a picture for `use`, or null if none is chosen; it rejects with why it is not put. */
export function pickPicture(use: "icon" | "image" | "background"): Promise<Picked | null> {
  return invoke<Picked | null>("pick_picture", { use });
}

/** A copy of a picture that moves: standing still, or slowed, as `balanced` draws it. */
export type PictureCopy = "still" | "balanced";

const COPIES = { still: "still_pictures", balanced: "slowed_pictures" } as const;

/**
 * The `copy` of those of `pictures`, by their `pictureKey`, that have one: of the template opened as
 * `revision`, or not saved yet. They take a while and are heavy: ask only for those to be drawn.
 */
export function pictureCopies(copy: PictureCopy, key: string | null, revision: number, pictures: string[]): Promise<Record<string, string>> {
  return invoke<Record<string, string>>(COPIES[copy], { key, revision, pictures });
}

/** The template on the panel, to edit it. */
export function openEditor(): Promise<Editor> {
  return read<Editor>("open_editor");
}

/** How the copy of the template of Plinth `key`, null for the one compiled into it, would be called now. */
export function copyNameOf(key: string | null): Promise<string | null> {
  return read<string | null>("copy_name", { key });
}

/** Some of the icons Plinth brings, and how many there are in all of those that were looked for. */
export type FoundIcons = { total: number; icons: { name: string; uri: string }[] };

/** The icons whose name has `query`, 96 of them from the number `from`. */
export function findIcons(query: string, from: number): Promise<FoundIcons> {
  return read<FoundIcons>("find_icons", { query, from });
}

/** What is written on the keys of the keyboard in use, by their names in a template: `{ ";": "ñ" }` on a Spanish one. */
export function keyLabels(): Promise<Record<string, string>> {
  return read<Record<string, string>>("key_labels");
}

/** The colours of a button, or of its state `face`, by the custom properties of the panel, and what of it reads badly. */
export type ButtonLookDto = {
  button: string;
  face: number | null;
  vars: Record<string, string>;
  failures: ContrastFailure[];
  /** Whether what is behind it is a picture and something of it cannot be measured for that. */
  overImage: boolean;
  /** Whether nobody would tell it from how the button is while it is off: only of what is on, with an image. */
  sameWhenOn: boolean;
};

/** How the buttons of a draft look: the colours of the template and how large its names are at least, those of each tone by its name, and those of each button. */
export type LooksDto = {
  panel: Record<string, string>;
  tones: Record<string, Record<string, string>>;
  buttons: ButtonLookDto[];
  /** What the widget of each button shows in small, by its id, always with the same readings. Absent without any. */
  widgets?: Record<string, WidgetDto>;
  /**
   * The key of each button whose widget changes it: the picture behind it, by its name among the images, or null for none,
   * not even that of the button; and its colours over those of the button. Absent without any.
   */
  widgetKeys?: Record<string, { image: string | null; vars: Record<string, string> }>;
  /** The widgets that are off now, by their ids: they may be turned off, or stop, with a draft open. Absent without any. */
  widgetsOff?: string[];
  /** The colours of the look of each button with a widget, by its id. Absent without any. */
  widgetColours?: Record<string, WidgetColours>;
};

/**
 * Each colour of a look as it is painted, by its part: the one the template writes, or the one the widget comes with, moved
 * if it had to be to be seen; and those that are not told from the key they are on, each once and by its worst.
 * With `overImage` some of those the template writes are over a picture, be it of the look, of the button or of its page.
 */
export type WidgetColours = { colours: Record<string, string>; failures: PartFailure[]; overImage?: boolean };

/** A part that is not told from its key: the contrast there is and the one it takes. */
export type PartFailure = { part: string; ratio: number; required: number };

/** How much fits the panel, the window and the sidebar with the theme of a draft. */
export type Room = Pick<Editor, "maxRows" | "maxCols" | "windowRows" | "windowCols" | "maxSidebar">;

/** How the buttons of `draft` look, made of the text `base` of the template of number `revision`, and what fits with its theme. */
export function lookEdit(key: string | null, revision: number, base: number, draft: EditTemplate): Promise<LooksDto & { room?: Room }> {
  return read<LooksDto & { room?: Room }>("look_edit", { key, revision, base, draft });
}

/** What is wrong with `draft`, made of the text `base`, or null. Nothing is written. */
export function checkEdit(
  key: string | null,
  revision: number,
  base: number,
  draft: EditTemplate,
): Promise<EditProblem | null> {
  return read<EditProblem | null>("check_edit", { key, revision, base, draft });
}

/**
 * Writes `draft`, made of the text `base`, in the file of the template, or in a copy if it is one of Plinth or
 * with `asCopy`, and the panel shows it; or rejects with a `NotSaved`, and nothing changes. `folder` is the name the
 * user accepted for the folder that a template of a single file becomes, once a `NotSaved` asked for it.
 */
export function saveEdit(
  key: string | null,
  revision: number,
  base: number,
  draft: EditTemplate,
  asCopy: boolean,
  folder: string | null,
): Promise<Saved> {
  return invoke<Saved>("save_edit", { key, revision, base, draft, asCopy, folder });
}

/** Tells Rust whether there are changes that are not saved: with them, closing, quitting and another template ask first. */
export function editorUnsaved(unsaved: boolean): Promise<void> {
  return invoke<void>("editor_unsaved", { unsaved });
}

/** What would lose the changes that are not saved: the settings close, Plinth ends or another template goes on the panel. */
export type AfterClose = { kind: "close" } | { kind: "quit" } | { kind: "template"; key: string };

/** Sent by Rust when one of those was asked for and there are changes that are not saved. */
export const CLOSE_ASKED_EVENT = "settings-close-asked";

export function onSettingsCloseAsked(handler: (then: AfterClose) => void): Promise<() => void> {
  return listen<AfterClose>(CLOSE_ASKED_EVENT, (event) => handler(event.payload));
}

/** Nothing is left to save, or it was let go: Rust does `then`. */
export function closeSettings(then: AfterClose): Promise<void> {
  return invoke<void>("close_settings", { then });
}

/** The variables of Plinth's `default` theme, which the settings and import windows are drawn with whatever the template. */
export function defaultTheme(): Promise<ThemeVars> {
  return read<ThemeVars>("default_theme");
}

/** Something of a Stream Deck profile the import left out (`lost`) or changed, where it was (`page`, and `"row,col"` for a key) and why. */
export type ImportNote = {
  kind: "lost" | "changed";
  page: string;
  position: string | null;
  title: string;
  reason: string;
};

/** A launcher the imported template proposes: a link or a program, and exactly what it opens. */
export type ImportLauncher = { name: string; target: string; kind: "link" | "program" };

/**
 * The profile being imported: its name, the template folder it makes and the title it gets, how many
 * pages and buttons it has, every note and the pairs of its colours that fall short of their contrast; with `reportOnly`, a profile with nothing to import, whose notes only
 * its report keeps; or only why it cannot be imported, in `error`.
 */
export type ImportSummary = {
  profile: string;
  folderName: string;
  title: string;
  pages: number;
  buttons: number;
  notes: ImportNote[];
  launchers: ImportLauncher[];
  contrast: ContrastFailure[];
  reportOnly: boolean;
  error: string | null;
};

/**
 * What `Import` did: where the template went, or null when the folder was not picked; whether
 * that is the user's templates folder; and why `launchers.json` was not written, if so.
 */
export type ImportDone = { path: string | null; inMyTemplates: boolean; launchersError: string | null };

/** The profile the import window shows. */
export function importSummary(): Promise<ImportSummary> {
  return invoke<ImportSummary>("import_summary");
}

/** Asks where to put the template and writes it, with the launchers named in `launchers` accepted. */
export function importAccept(launchers: string[]): Promise<ImportDone> {
  return invoke<ImportDone>("import_accept", { launchers });
}

/**
 * Asks where to save the report of a profile with nothing to import and writes it: where it went
 * in `path`, or null when the file was not picked.
 */
export function saveImportReport(): Promise<ImportDone> {
  return invoke<ImportDone>("import_save_report");
}

/** Lets the import go and closes its window. */
export function importCancel(): Promise<void> {
  return invoke<void>("import_cancel");
}
