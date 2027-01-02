import type { Page } from "@playwright/test";

import type {
  AfterClose,
  Application,
  Applications,
  ComponentDto,
  ContrastFailure,
  LanguageCheck,
  Display,
  DisplaySettings,
  EditPlace,
  EditProblem,
  Editor,
  EditorImage,
  FoundIcons,
  EditTemplate,
  Effects,
  Gestures,
  ImportDone,
  ImportSummary,
  KeyGrid,
  KeySize,
  LanguageSettings,
  LayoutMode,
  Look,
  LooksDto,
  MotionMode,
  MovingPictures,
  NavIntent,
  NavTransition,
  NotSaved,
  OpenApplication,
  PageDto,
  Picked,
  PartFailure,
  PartValue,
  Picture,
  PluginDto,
  BarSide,
  SidebarSide,
  TemplateChoice,
  Reason,
  Saved,
  TemplateError,
  TemplateImages,
  TemplateList,
  TemplateQuestion,
  ThemeVars,
  WidgetCardDto,
  WidgetCheck,
  WidgetDto,
} from "../src/adapters/panelApi";
import { NO_LOOK } from "../src/look";
import pluginsFixture from "../src/testing/fixtures/plugins.json" with { type: "json" };
import editorFixture from "../src/testing/fixtures/editor.json" with { type: "json" };
import arteTheme from "../src/testing/fixtures/themes/arte.json" with { type: "json" };
import continuoTheme from "../src/testing/fixtures/themes/continuo.json" with { type: "json" };
import cristalTheme from "../src/testing/fixtures/themes/cristal.json" with { type: "json" };
import defaultTheme from "../src/testing/fixtures/themes/default.json" with { type: "json" };
import mosaicoTheme from "../src/testing/fixtures/themes/mosaico.json" with { type: "json" };
import neonTheme from "../src/testing/fixtures/themes/neon.json" with { type: "json" };
import widgetCards from "../src/testing/fixtures/widget-cards.json" with { type: "json" };

/** A game button in the cell `row`, `col`. */
export function game(id: string, label: string, row: number, col: number): ComponentDto {
  return { id, row, col, label, actionKind: "game", appAction: null, enabled: true };
}

/** `component` over `rowSpan` rows and `colSpan` columns from its cell, sent only when more than 1, as Rust does. */
export function spanning(component: ComponentDto, rowSpan: number, colSpan: number): ComponentDto {
  return { ...component, ...(rowSpan > 1 && { rowSpan }), ...(colSpan > 1 && { colSpan }) };
}

/** An app button in the cell `row`, `col`: column 0, the sidebar's, when absent. */
export function app(id: string, label: string, appAction: string, row: number, col = 0): ComponentDto {
  const button: ComponentDto = { id, row, col, label, actionKind: "app", appAction, enabled: true };
  // Rust sends the one that quits in its red.
  return appAction === "quit" ? { ...button, style: defaultTheme.quit } : button;
}

/** A button of literal keys in the cell `row`, `col`. */
export function keys(id: string, label: string, row: number, col: number): ComponentDto {
  return { id, row, col, label, actionKind: "keys", appAction: null, enabled: true };
}

/** A button whose tap starts a loop, in the cell `row`, `col`: its body is steps to the view. */
export function loopButton(id: string, label: string, row: number, col: number): ComponentDto {
  return { id, row, col, label, actionKind: "steps", appAction: null, enabled: true };
}

/** A button that repeats its keys while the pointer stays on it, in the cell `row`, `col`. */
export function repeatButton(id: string, label: string, row: number, col: number): ComponentDto {
  return { id, row, col, label, actionKind: "keys", appAction: null, enabled: true, repeats: true };
}

/** A button that opens a launcher, in the cell `row`, `col`: which one, `FakeOptions.launches` says. */
export function launcher(id: string, label: string, row: number, col: number): ComponentDto {
  return app(id, label, "launch", row, col);
}

/** A button that holds a key, in the cell `row`, `col`. */
export function hold(id: string, label: string, row: number, col: number): ComponentDto {
  return { id, row, col, label, actionKind: "hold", appAction: null, enabled: true };
}

/**
 * A button with no tap that only shows a value, in the cell `row`, `col`: `label` is the value
 * Rust has read, an en dash before any reading. Never `enabled`, as Rust sends it.
 */
export function readout(id: string, label: string, row: number, col: number): ComponentDto {
  return { id, row, col, label, actionKind: "none", appAction: null, enabled: false };
}

/** `component` with a widget that says `shown`. Its taps and its other gestures stay as they are. */
export function withWidget(component: ComponentDto, shown: WidgetDto): ComponentDto {
  return { ...component, widget: shown };
}

/**
 * The style Rust sends for a button with `tone: danger` in the default theme: the seven colours
 * of the tone and its text again for the sublabel, copied by hand from the contract, not
 * computed here.
 */
export const DANGER_STYLE: ThemeVars = {
  "--plinth-color-button-background-rest": "#491d20",
  "--plinth-color-button-text-rest": "#f7e3e5",
  "--plinth-color-button-border": "#e23645",
  "--plinth-color-button-background-pressed": "#63272c",
  "--plinth-color-button-icon-rest": "#f7e3e5",
  "--plinth-color-button-halo-rest": "#00000000",
  "--plinth-color-button-chip-background-rest": "#00000000",
  "--plinth-color-button-secondary-text-rest": "#f7e3e5",
};

/**
 * Three pages of two buttons side by side, the last with a clock after them: a copy, by hand,
 * of the pages of `crates/plinth-tauri/tests/fixtures/view-contract.yaml`, the template of the
 * contract. The clock is not read there, so it shows an en dash. `Media` names an icon of
 * Plinth, `lucide:swords`, the template's only image: `t1i0`, drawn as a mask. `Volume down` has
 * `tone: danger`, so it carries the tone's style.
 */
const DEFAULT_PAGES: ComponentDto[][] = [
  [game("volume_up", "Volume up", 0, 0), { ...game("volume_down", "Volume down", 0, 1), style: DANGER_STYLE }],
  [game("browser", "Browser", 0, 0), game("apps", "Apps", 0, 1)],
  [
    game("games", "Games", 0, 0),
    { ...game("media", "Media", 0, 1), iconId: "t1i0", iconMask: true },
    readout("clock", "\u2013", 0, 2),
  ],
];

/** The ids of `DEFAULT_PAGES`, as `crates/plinth-tauri/tests/fixtures/view-contract.yaml` declares them. */
const DEFAULT_PAGE_IDS: string[] = ["world", "gear", "progress"];

/** The sidebar of `crates/plinth-tauri/tests/fixtures/view-contract.yaml`, copied by hand. */
const SIDEBAR: ComponentDto[] = [
  app("lock", "Lock", "toggle_lock", 0),
  app("switch_side", "Switch side", "switch_sidebar", 1),
  app("quit", "Quit", "quit", 2),
];

/**
 * A page with its grid size, as Rust computes it: the largest `row + rowSpan`
 * and `col + colSpan`, and its `backgroundId` only when it has one.
 */
function withGrid(components: ComponentDto[], backgroundId?: string): PageDto {
  const end = (pick: (c: ComponentDto) => number) => Math.max(0, ...components.map(pick));
  const grid = {
    components,
    rows: end((c) => c.row + (c.rowSpan ?? 1)),
    cols: end((c) => c.col + (c.colSpan ?? 1)),
  };
  return backgroundId === undefined ? grid : { ...grid, backgroundId };
}

/** What a folder does after a key of its pages is sent: close, go home or stay open. */
export type AfterPress = "close" | "home" | "stay";

/**
 * A folder of the template: its id, `after_press` and its pages, as `FakeOptions.pages`, and
 * the `name` of the folder and of each page, by index, when they have one.
 */
export type FakeFolder = {
  id: string;
  name?: string;
  afterPress: AfterPress;
  pages: ComponentDto[][];
  pageIds: string[];
  pageNames?: (string | null)[];
  /** The rows and columns of each page, by index, when its `grid` has more than its buttons reach. */
  grids?: { rows: number; cols: number }[];
};

/** A saved choice of display: `set_display_settings`'s arguments. */
export type SavedPlace = Pick<DisplaySettings, "monitor" | "fullScreen">;

/** The saved settings the fake can start from: where the panel goes, the key size chosen, the layout and whether it is on this computer. */
export type SavedSettings = SavedPlace & Pick<DisplaySettings, "keySize" | "layout" | "onScreen">;

export type FakeOptions = {
  /** Also over or under the page, as on a device held upright, which the settings do not offer. */
  sidebarSide?: BarSide;
  /** The pages the backend sends, one list of components per page; three pages of two when absent. */
  pages?: ComponentDto[][];
  /**
   * The id of each page, by index, which the view key carries (`root/<id>`). When absent, `world`,
   * `gear` and `progress` for the default pages, and `p0`, `p1`… for the spec's own `pages`.
   */
  pageIds?: string[];
  /** The sidebar buttons, in the order the backend sends them; Lock, Switch side and Quit when absent. */
  sidebar?: ComponentDto[];
  /** The resolved theme the backend sends; the default theme when absent. */
  theme?: ThemeVars;
  /** A component whose press the backend refuses with this error text. */
  failPress?: { componentId: string; error: string };
  /** What `template_images` answers: image id → `data:` URI, each `-balanced` only while that is chosen. None when absent. */
  images?: TemplateImages;
  /** What `widget_looks` answers: the SVG of each drawing, by its name, `performance-meter/radar`. None when absent. */
  looks?: Record<string, string>;
  /** The `backgroundId` of each page, by index, already resolved as Rust does; no background when absent. */
  backgrounds?: (string | undefined)[];
  /**
   * The key of `images` behind the whole panel, which the view carries as `panelBackgroundId`, as
   * Rust sends it for a template with `panel_background`; none when absent.
   */
  panelBackgroundId?: string;
  /** The template's effects; each one absent is its default, `slide`, `lighten`, `fill`, `glow` and `pulse`, as Rust resolves it. */
  effects?: Partial<Effects>;
  /** The template's gesture times; each one absent is its default, 400 and 300 ms, as Rust resolves it. */
  gestures?: Partial<Gestures>;
  /** What `list_displays` answers; DISPLAY1, the primary, and DISPLAY2 when absent. */
  displays?: Display[];
  /**
   * What was saved before Plinth settings opens: where the panel goes, the window on the primary
   * display when absent; the key size, `medium` when absent; the layout, `fill` when absent; and
   * whether the panel is on this computer, which it is when absent.
   */
  saved?: Partial<SavedSettings>;
  /** Which of the times icons are asked for fail, the first one being 1. */
  failIcons?: number[];
  /** Whether `display_settings` always fails, as when what is saved cannot be read; it does not when absent. */
  failSettings?: boolean;
  /** Why `set_display_settings` refuses every change, as Rust does when the template does not fit; it accepts when absent. */
  refuse?: string;
  /**
   * The square keys of the page area, whatever the settings say. When absent, the ones that fit the
   * panel where it is, with the key size in use, its layout and the template's theme, as Rust counts them:
   * `DEFAULT_GRID` until something changes.
   */
  grid?: KeyGrid;
  /** The template's folders, in the order it declares them; none when absent. */
  folders?: FakeFolder[];
  /**
   * Button id → id of the folder it opens. A button's `appAction` is only
   * `open_folder`, as Rust sends it, so the fake is told which folder.
   */
  opens?: Record<string, string>;
  /**
   * Whether a swipe changes page with the lock on, as a template with
   * `swipe_disabled_when_locked: false`; `false` when absent, as Rust's default.
   */
  swipeWhenLocked?: boolean;
  /**
   * Button id → the `every_ms` of the loop its tap starts. A loop's button is a `steps` one
   * to the view, as Rust sends it, so the fake is told which buttons loop. None when absent.
   */
  loops?: Record<string, number>;
  /**
   * Button id → the `every_ms` of the repeat it sends while the pointer stays on it, for the
   * buttons made with `repeatButton`. None when absent.
   */
  repeats?: Record<string, number>;
  /**
   * Button id → the `disabled_when_locked` its template writes. A button not named here follows
   * the default of its action, as Rust's `LockRule::default_for`: a move and quitting stop with the
   * lock, the rest does not, and the lock itself always works.
   */
  lockRules?: Record<string, boolean>;
  /**
   * Button id → what the lock or the mouse button has while it is on, over what it has while it is off, as Rust
   * sends it: its colours by the names of what is toggled (`asToggled`). None when absent, as a template that
   * writes no state for it: only the colours of the theme change then.
   */
  on?: Record<string, Partial<ComponentDto>>;
  /** How the panel moves, as the user chose it in the settings; `always`, Rust's default, when absent. */
  motion?: MotionMode;
  /** How much the pictures move, as the user chose it in the settings; `quality`, Rust's default, when absent. */
  movingPictures?: MovingPictures;
  /**
   * Button id → the launcher it opens. A button's `appAction` is only `launch`, as Rust sends it,
   * so the fake is told which launcher. None when absent.
   */
  launches?: Record<string, string>;
  /** What `template_checks` answers for the template: the pairs of its colours that fall short. None when absent. */
  contrast?: ContrastFailure[];
  /** The languages `template_checks` says the template is in, and what each lacks. None when absent. */
  languages?: LanguageCheck[];
  /** What `template_checks` says of the widgets of the template. Nothing when absent. */
  widgetChecks?: WidgetCheck[];
  /** The language the template is shown in; `null`, as for one that does not say it, when absent. */
  templateLanguage?: string | null;
  /** What `import_summary` answers, for the import window; `DEFAULT_IMPORT_SUMMARY` when absent. */
  importSummary?: ImportSummary;
  /**
   * What `import_accept` and `import_save_report` answer; `DEFAULT_IMPORT_DONE`, a template written
   * to My templates, when absent.
   */
  importDone?: ImportDone;
  /** What `startup_errors` answers the first time, in order; `[]` when absent, and always after. */
  startupErrors?: TemplateError[];
  /** The templates of `list_templates`; each part absent is the one of `DEFAULT_TEMPLATES`. */
  templates?: Partial<FakeTemplates>;
  /** The applications with a template, and the programs that are open; each part absent is the one of `DEFAULT_APPLICATIONS`. */
  applications?: Partial<FakeApplications>;
  /** Whether the panel starts locked; it does not when absent. */
  locked?: boolean;
  /** The key of a template already picked when the page loads, whose question waits for its answer; none when absent. */
  asked?: string;
  /** The language of Plinth: each part absent is the one of `DEFAULT_LANGUAGE`, English alone. */
  language?: Partial<LanguageSettings>;
  /**
   * What the section of the buttons opens: `DEFAULT_EDITOR` when absent. `own` false makes it one of
   * Plinth's, and `readOnly` one that can only be looked at.
   */
  editor?: FakeEditor;
  /** What is written on the keys, by their names in the format; nothing when absent, and each key keeps its name. */
  keyLabels?: Record<string, string>;
  /** Where what is deleted goes; `works` when absent. */
  bin?: FakeBin;
  /** What `list_plugins` answers: Performance Meter as it comes, and on no template, when absent. */
  plugins?: FakePlugins;
  /** The commands whose answers are kept from the start, as `holdAnswers` does later. None when absent. */
  hold?: HeldCommand[];
};

/** The language of a Plinth that only offers English, on a Windows in it. */
export const DEFAULT_LANGUAGE: LanguageSettings = {
  chosen: null,
  system: "en",
  offered: [{ tag: "en", name: "English" }],
};

/** The ten languages, as a Plinth that has them all offers them. */
export const TEN_LANGUAGES: LanguageSettings["offered"] = [
  { tag: "en", name: "English" },
  { tag: "es", name: "Español" },
  { tag: "pt-BR", name: "Português (Brasil)" },
  { tag: "fr", name: "Français" },
  { tag: "de", name: "Deutsch" },
  { tag: "pl", name: "Polski" },
  { tag: "ru", name: "Русский" },
  { tag: "zh-Hans", name: "简体中文" },
  { tag: "ja", name: "日本語" },
  { tag: "ko", name: "한국어" },
];

/** A command whose answers a test can keep until it lets each go. */
export type HeldCommand =
  | "display_settings"
  | "template_checks"
  | "language_settings"
  | "list_templates"
  | "set_template"
  | "duplicate_template"
  | "delete_template"
  | "list_applications"
  | "open_applications"
  | "choose_application_file"
  | "set_application"
  | "remove_application"
  | "copy_name"
  | "open_editor"
  | "check_edit"
  | "slowed_pictures"
  | "still_pictures"
  | "find_icons"
  | "look_edit"
  | "pick_picture"
  | "save_edit"
  | "list_plugins"
  | "set_plugin_on"
  | "set_plugin_setting";

/** Why a plugin stopped, as `plugins.json` of the fixtures names what Rust says of it. */
export type FakeStop = "outOfTime" | "outOfMemory" | "failed";

/** What was chosen of Performance Meter before the page loads, and what the templates have of it. Each part absent is nothing. */
export type FakePlugins = {
  /** The user's own numbers, by their settings. */
  mine?: Record<string, number>;
  off?: boolean;
  stopped?: FakeStop;
  /** It stopped and nobody was told: the panel is, once, as it asks. */
  untold?: boolean;
  /** The numbers each template has, by its key. */
  templates?: Record<string, Record<string, number>>;
  usedBy?: PluginDto["usedBy"];
  /** Why nothing can be kept, in Rust's words. */
  fail?: string;
  /** Why what was chosen could not be read, in Rust's words: until something is kept, it is as it comes. */
  unread?: string;
};

/**
 * What the Recycle Bin does with a template: takes it, there is `none` for its disk, Windows asks first and the user
 * says no (`kept`), or fails, with what the system says.
 */
export type FakeBin = "works" | "none" | "kept" | { fails: string };

/** What `delete_template` answers, as Rust's `DeletedDto`; `still`, the applications that go on with it, and why. */
export type FakeDeleted = { kind: "done"; still: Saved["still"] } | { kind: "noBin" } | { kind: "kept" };

/** A template by its name alone, as the list gives the one on the panel and the one that waits. */
export type NamedTemplate = Pick<TemplateChoice, "key" | "label">;

/**
 * A template of a folder, as the list gives it, `(invalid)` included. `refuse` is why it does not
 * load: `set_template` refuses it with that, and its original in English if it has one. Otherwise `shows` is what the panel gets with it; when
 * absent, the panel keeps its buttons.
 */
export type FakeTemplate = NamedTemplate & {
  /** What it says it is for; nothing when absent. */
  game?: string;
  refuse?: string | Reason;
  shows?: FakeOptions;
  /** What the section of the buttons opens with it on the panel; without it, the default template under its key. */
  editor?: Pick<FakeEditor, "template" | "own"> & { label?: string };
};

/** The templates of the two folders, the one on the panel, null for the embedded one, the application in use if that one is its own, and the one that waits. */
export type FakeTemplates = {
  active: NamedTemplate | null;
  app?: string | null;
  waiting: NamedTemplate | null;
  builtin: FakeTemplate[];
  user: FakeTemplate[];
  /** The title of the one compiled into Plinth, in the language of Plinth. */
  embedded: string;
};

/**
 * What `create_template` answers, as Rust's `CreatedDto`: the key and the title of the new one, whether it is on
 * the panel and, `refused`, why it cannot be.
 */
export type FakeCreated = { key: string; title: string; put: "put" | "asked" | "locked" | "refused"; why: Reason | null };

/** An application of the list as it is saved: its template by its key alone. */
export type FakeApplication = Pick<Application, "program" | "name"> & { template: string };

/** The applications with a template, and what Windows has open. */
export type FakeApplications = Pick<Applications, "supported" | "error"> & {
  /** Those with a template, in the order they were added. */
  saved: FakeApplication[];
  /** Every program that is open, those of `saved` too: `open_applications` leaves them out. */
  open: OpenApplication[];
  /** The program picked with `choose_application_file`, or null when the dialog is closed without one. */
  file: OpenApplication | null;
  /** The program in use, whose template rules on the panel; null for none. */
  inUse: string | null;
  /** Program → the key of the template the user changed to while it was in use; none when absent. No program closes here. */
  kept?: Record<string, string>;
  /** Why the list cannot be saved: every change is refused with it. */
  refuse?: string;
};

/** Windows, with no application in the list and nothing open. */
export const DEFAULT_APPLICATIONS: FakeApplications = {
  supported: true,
  error: null,
  saved: [],
  open: [],
  file: null,
  inUse: null,
};

/** Plinth's own, by their titles, with `Night Shift` on the panel, and none of the user's. */
export const DEFAULT_TEMPLATES: FakeTemplates = {
  active: { key: "builtin:desktop/", label: "Night Shift" },
  waiting: null,
  builtin: [
    { key: "builtin:desktop/", label: "Night Shift" },
    { key: "builtin:features.yaml", label: "Features" },
  ],
  user: [],
  embedded: "Desktop",
};

/**
 * A profile whose import left out a plugin's key and changed a shortcut's Cmd to Ctrl, and whose
 * keys open a link and a program the user has no launcher for.
 */
export const DEFAULT_IMPORT_SUMMARY: ImportSummary = {
  profile: "MESH",
  folderName: "MESH",
  title: "MESH",
  pages: 2,
  buttons: 16,
  notes: [
    {
      kind: "lost",
      page: "page_2",
      position: "0,1",
      title: "Sky",
      reason: "An action of the plugin Weather (com.example.weather.now): Plinth does not run plugins.",
    },
    {
      kind: "changed",
      page: "page_1",
      position: "0,0",
      title: "Copy",
      reason: "Its Cmd became Ctrl (it was cmd+c): a shortcut of a macOS app may do something else here.",
    },
  ],
  launchers: [
    { name: "example-com", target: "https://example.com", kind: "link" },
    { name: "notepad", target: "C:\\Windows\\notepad.exe", kind: "program" },
  ],
  contrast: [],
  reportOnly: false,
  error: null,
};

/** The template written to the user's templates folder. */
export const DEFAULT_IMPORT_DONE: ImportDone = {
  path: "%APPDATA%\\plinth\\templates\\MESH",
  inMyTemplates: true,
  launchersError: null,
};

/**
 * The template `lock-rules` of the contract, copied by hand from `lock_rules_template` in
 * `crates/plinth-tauri/tests/view_contract.rs`: the default pages with a `Prev` button on `gear`
 * that keeps the default rule, Switch side stopped by the lock, a `Quiet` key the lock stops and
 * a `Next` button it does not, in the sidebar, and the swipe let through the lock.
 */
export const LOCK_RULES_TEMPLATE: FakeOptions = {
  pages: [DEFAULT_PAGES[0], [...DEFAULT_PAGES[1], app("prev", "Prev", "prev_page", 0, 2)], DEFAULT_PAGES[2]],
  pageIds: DEFAULT_PAGE_IDS,
  sidebar: [
    ...SIDEBAR,
    keys("quiet", "Quiet", 3, 0),
    app("next", "Next", "next_page", 4),
  ],
  lockRules: { switch_side: true, quiet: true, next: false },
  swipeWhenLocked: true,
};

/**
 * The template `hold` of the contract, copied by hand from `hold_template` in
 * `crates/plinth-tauri/tests/view_contract.rs`: the default pages with an `Autorun` button on
 * `world` that holds a key.
 */
export const HOLD_TEMPLATE: FakeOptions = {
  pages: [[...DEFAULT_PAGES[0], hold("autorun", "Autorun", 0, 2)], DEFAULT_PAGES[1], DEFAULT_PAGES[2]],
  pageIds: DEFAULT_PAGE_IDS,
};

/** The colours `style` as Rust sends them for what is on: each in its `-toggled`, and without the one of being touched. */
export function asToggled(style: ThemeVars): ThemeVars {
  const all = Object.entries(style).filter(([name]) => name !== "--plinth-color-button-background-pressed");
  return Object.fromEntries(all.map(([name, colour]) => [name.replace(/-rest$/, "-toggled"), colour])) as ThemeVars;
}

/**
 * The template `toggles` of the contract, copied by hand from `toggles_template` in
 * `crates/plinth-tauri/tests/view_contract.rs`: the default pages with a lock and a mouse button that have a look of
 * their own while they are on, and another mouse button that has none.
 */
export const TOGGLES_TEMPLATE: FakeOptions = {
  pages: [[...DEFAULT_PAGES[0], app("page_mouse", "Mouse", "toggle_mouse_guard", 0, 2)], DEFAULT_PAGES[1], DEFAULT_PAGES[2]],
  pageIds: DEFAULT_PAGE_IDS,
  sidebar: [
    { ...SIDEBAR[0], style: defaultTheme.tones.danger },
    ...SIDEBAR.slice(1),
    { ...app("mouse", "Mouse", "toggle_mouse_guard", 3), style: defaultTheme.tones.danger },
  ],
  on: {
    lock: { label: "Locked", style: { ...asToggled(defaultTheme.tones.success), "--plinth-color-button-border": "#ffffff" } },
    page_mouse: {
      label: "Kept off",
      style: Object.fromEntries(
        ["text", "icon", "secondary-text"].map((part) => [`--plinth-color-button-${part}-toggled`, "#102030"]),
      ) as ThemeVars,
    },
  },
};

/**
 * The default pages with a `Notes` button on `world` that opens the launcher `notes`, as
 * `action: "app.launch:notes"` gives it when the user's launchers show it.
 */
export const LAUNCH_TEMPLATE: FakeOptions = {
  pages: [[...DEFAULT_PAGES[0], launcher("notes", "Notes", 0, 2)], DEFAULT_PAGES[1], DEFAULT_PAGES[2]],
  pageIds: DEFAULT_PAGE_IDS,
  launches: { notes: "notes" },
};

/**
 * The default pages with a `Farm` button on `world` whose tap starts a loop of a round every
 * 100 ms, as `loop: { keys: "f", every_ms: 100 }` gives it.
 */
export const LOOP_TEMPLATE: FakeOptions = {
  pages: [[...DEFAULT_PAGES[0], loopButton("farm", "Farm", 0, 2)], DEFAULT_PAGES[1], DEFAULT_PAGES[2]],
  pageIds: DEFAULT_PAGE_IDS,
  loops: { farm: 100 },
};

/**
 * The default pages with a `Zoom` button on `world` that repeats every 100 ms while the pointer
 * stays on it, as `repeat: { keys: "z", every_ms: 100 }` gives it.
 */
export const REPEAT_TEMPLATE: FakeOptions = {
  pages: [[...DEFAULT_PAGES[0], repeatButton("zoom", "Zoom", 0, 2)], DEFAULT_PAGES[1], DEFAULT_PAGES[2]],
  pageIds: DEFAULT_PAGE_IDS,
  repeats: { zoom: 100 },
};

/**
 * The template `folders` of the contract, copied by hand from `folders_template` in
 * `crates/plinth-tauri/tests/view_contract.rs`: the default pages with a `Tools`
 * button on `world`, and the folders `tools` (`close`), which opens `marks`
 * (`home`, two pages) and `bag` (`stay`). Only `tools` and its page have a name.
 */
export const FOLDERS_TEMPLATE: FakeOptions = {
  pages: [[...DEFAULT_PAGES[0], app("open_tools", "Tools", "open_folder", 0, 2)], DEFAULT_PAGES[1], DEFAULT_PAGES[2]],
  pageIds: DEFAULT_PAGE_IDS,
  folders: [
    {
      id: "tools",
      name: "Tools",
      afterPress: "close",
      pages: [
        [
          keys("raid_key", "Ready", 0, 0),
          app("open_marks", "Marks", "open_folder", 0, 1),
          app("open_bag", "Bag", "open_folder", 0, 2),
          app("raid_back", "Back", "back", 1, 0),
        ],
      ],
      pageIds: ["p0"],
      pageNames: ["Calls"],
    },
    {
      id: "marks",
      afterPress: "home",
      pages: [
        [keys("mark_1", "Mark 1", 0, 0), app("marks_home_0", "Home", "home", 0, 1)],
        [keys("mark_2", "Mark 2", 0, 0), app("marks_home_1", "Home", "home", 0, 1)],
      ],
      pageIds: ["p0", "p1"],
    },
    {
      id: "bag",
      afterPress: "stay",
      pages: [[keys("bag_key", "Loot", 0, 0), app("bag_back", "Back", "back", 0, 1)]],
      pageIds: ["p0"],
    },
  ],
  opens: { open_tools: "tools", open_marks: "marks", open_bag: "bag" },
};

/** What Rust sends in the 900×300 window with `Fill screen`, whatever the key size chosen: the grid of `Small` keys, 64px. */
export const DEFAULT_GRID: KeyGrid = { cols: 10, rows: 4, keySize: 64, mode: "fill" };

/** Two displays, as `list_displays` names them on Windows. */
const DEFAULT_DISPLAYS: Display[] = [
  { id: "\\\\.\\DISPLAY1", name: "DISPLAY1", x: 0, y: 0, width: 1920, height: 1080, scale: 1, primary: true },
  { id: "\\\\.\\DISPLAY2", name: "DISPLAY2", x: 1920, y: 0, width: 2560, height: 1440, scale: 1, primary: false },
];

/** Three displays: a very wide primary one, one above it and a low touch screen under it. */
export const THREE_DISPLAYS: Display[] = [
  { id: "\\\\.\\DISPLAY1", name: "DISPLAY1", x: 0, y: 0, width: 5120, height: 1440, scale: 1, primary: true },
  { id: "\\\\.\\DISPLAY6", name: "DISPLAY6", x: 0, y: -1080, width: 1920, height: 1080, scale: 1, primary: false },
  { id: "\\\\.\\DISPLAY2", name: "DISPLAY2", x: 1528, y: 1440, width: 1920, height: 480, scale: 1, primary: false },
];

/** One of each thing `template_checks` can say of a widget, for a template whose author wrote it badly. */
export const WIDGET_CHECKS: WidgetCheck[] = [
  { widget: "performance-meter", kind: "notRead" },
  { widget: "performance-meter", kind: "notYaml" },
  { widget: "performance-meter", kind: "tooLarge" },
  { widget: "performance-meter", kind: "unknownVersion" },
  { widget: "performance-meter", kind: "tooMany" },
  { widget: "performance-meter", kind: "unknownKey", at: "colours" },
  { widget: "performance-meter", kind: "unknownLook", look: "sonar" },
  { widget: "performance-meter", kind: "unknownPart", look: "radar", part: "sinal" },
  { widget: "performance-meter", kind: "unknownSetting", setting: "cpu_wran" },
  { widget: "performance-meter", kind: "wrongKind", at: "radar.signal" },
  { widget: "performance-meter", kind: "outOfRange", at: "radar.turn" },
  { widget: "performance-meter", kind: "imageNotRead", at: "radar.glass" },
  { widget: "performance-meter", kind: "crossed", at: "cpu_warn" },
  { widget: "my-clock", kind: "missing", button: "time" },
  { widget: "performance-meter", kind: "contrast", look: "gauge", part: "fill", level: "ok", ratio: 1.04, required: 3 },
  { widget: "performance-meter", kind: "overImage", look: "bar" },
];

/** `count` pairs of colours that fall short of their contrast, each of its own button: `key_1`, `key_2`… */
export function contrastProblems(count: number): ContrastFailure[] {
  return Array.from({ length: count }, (_, index) => ({
    component: `key_${index + 1}`,
    tone: null,
    foreground: "color.button.text.rest",
    background: "color.button.background.rest",
    ratio: 2.08,
    required: 4.5,
  }));
}

/** What the backend holds of its template, and changes on `emitPanelChanged`. */
type TemplateData = {
  pages: PageDto[];
  /** The id of each page, by index. */
  pageIds: string[];
  sidebar: ComponentDto[];
  theme: ThemeVars;
  images: TemplateImages;
  /** The SVG of each drawing of a widget, by its name. */
  looks: Record<string, string>;
  effects: Effects;
  gestures: Gestures;
  /** The folders, their pages with their grids as the root's, and their names and their pages' names, if any. */
  folders: {
    id: string;
    name?: string;
    afterPress: AfterPress;
    pages: PageDto[];
    pageIds: string[];
    pageNames?: (string | null)[];
  }[];
  /** Button id → id of the folder it opens. */
  opens: Record<string, string>;
  /** Whether a swipe changes page with the lock on. */
  swipeWhenLocked: boolean;
  /** Button id → the `every_ms` of the loop its tap starts. */
  loops: Record<string, number>;
  /** Button id → the `every_ms` of its repeat. */
  repeats: Record<string, number>;
  /** Button id → the `disabled_when_locked` its template writes. */
  lockRules: Record<string, boolean>;
  /** Button id → the launcher it opens. */
  launches: Record<string, string>;
  /** Button id → what it has while what it turns is on. */
  on: Record<string, Partial<ComponentDto>>;
  /** The pairs of its colours that fall short of their contrast. */
  contrast: ContrastFailure[];
  /** The languages it is in, and what each lacks. */
  languages: LanguageCheck[];
  /** What is wrong with what it says of its widgets. */
  widgetChecks: WidgetCheck[];
  /** The language it is shown in, if it says it. */
  language: string | null;
  /** The key of `images` behind the whole panel, if any. */
  panelBackgroundId?: string;
};

/** `options` as the page gets them, with the defaults filled in and the grids computed. */
function templateData(options: FakeOptions): TemplateData {
  return {
    pages: (options.pages ?? DEFAULT_PAGES).map((components, i) => withGrid(components, options.backgrounds?.[i])),
    pageIds: options.pageIds ?? options.pages?.map((_, i) => `p${i}`) ?? DEFAULT_PAGE_IDS,
    sidebar: options.sidebar ?? SIDEBAR,
    theme: options.theme ?? defaultTheme.vars,
    images: options.images ?? {},
    looks: options.looks ?? {},
    effects: { pageTransition: "slide", press: "lighten", longPress: "fill", hold: "glow", loop: "pulse", ...options.effects },
    gestures: { longPressMs: 400, doubleTapMs: 300, ...options.gestures },
    folders: (options.folders ?? []).map(({ grids, ...folder }) => ({
      ...folder,
      pages: folder.pages.map((components, i) => ({ ...withGrid(components), ...grids?.[i] })),
    })),
    opens: options.opens ?? {},
    swipeWhenLocked: options.swipeWhenLocked ?? false,
    lockRules: options.lockRules ?? {},
    loops: options.loops ?? {},
    repeats: options.repeats ?? {},
    launches: options.launches ?? {},
    on: options.on ?? {},
    contrast: options.contrast ?? [],
    languages: options.languages ?? [],
    widgetChecks: options.widgetChecks ?? [],
    language: options.templateLanguage ?? null,
    ...(options.panelBackgroundId !== undefined && { panelBackgroundId: options.panelBackgroundId }),
  };
}

/** A template of the list as the page gets it: what it shows, with the defaults filled in. */
type TemplateEntry = Omit<FakeTemplate, "shows"> & { data?: TemplateData };

/** `templates` as the page gets them. */
function templateEntries(templates: FakeTemplate[]): TemplateEntry[] {
  return templates.map(({ shows, ...template }) => ({
    ...template,
    ...(shows !== undefined && { data: templateData(shows) }),
  }));
}

/** The template the section of the buttons opens, and whether it can be changed. */
export type FakeEditor = {
  template?: EditTemplate;
  own?: boolean;
  readOnly?: boolean;
  /** What a button can open; those of `DEFAULT_EDITOR` when absent. */
  launchers?: Editor["launchers"];
  /** How much fits the panel, its window and the sidebar; that of `DEFAULT_EDITOR` when absent. */
  limits?: Partial<Pick<Editor, "maxRows" | "maxCols" | "windowRows" | "windowCols" | "maxSidebar">>;
  /** What `check_edit` says of a draft that no longer has the button `id`. */
  without?: { id: string; problem: EditProblem }[];
  /** What `check_edit` says is wrong with every draft. */
  problem?: EditProblem;
  /** Why `save_edit` refuses every draft. */
  refuse?: Reason;
  /** The file changed outside: `save_edit` says so, in these words if given, until it is opened again, or saved in a copy. */
  changed?: boolean | string;
  /** Why the panel cannot show what is saved while it shows another template. */
  notShown?: Reason;
  /** The applications that go on with the original once a copy is saved, and why. */
  still?: Saved["still"];
  /** Pictures more than those of `DEFAULT_EDITOR`, by what the template writes. */
  images?: Record<string, EditorImage & FakeCopies>;
  /** The values the template has over its theme, by the custom properties of the panel: they count while its draft keeps them. */
  ownValues?: Record<string, string>;
  /**
   * What `look_edit` says reads badly of the button `id`, always or only while its look has the `style` or the draft is
   * on the `theme` of that name; in all of
   * its states, or only in `face`, null for the button itself. The fake measures nothing: it is Rust that does,
   * and leaves out what the button does not show.
   */
  badly?: { id: string; face?: number | null; style?: Record<string, string>; theme?: string; failures: ContrastFailure[] }[];
  /** Which of the times it is asked how the buttons look fail, the first one being 1. */
  failLooks?: number[];
  /** What is chosen each time a picture is asked for, in order: one, why it is not put, or null for none. */
  picks?: (FakePick | { refuse: Reason } | null)[];
  /** What the folder a template of a single file would be is called each time it is saved; the last one from then on. */
  folders?: string[];
  /** Why the file of a template that is a folder now is still there. */
  left?: Reason;
  /** Why the preferences do not say that a template that is a folder now is the one chosen: its file is still there. */
  unchosen?: Reason;
  /** How much fits once the template has no values of its own over its theme, if it is not as `limits` says. */
  roomWithoutOwn?: FakeEditor["limits"];
  /** The widgets there are, in any language; those Plinth comes with, in its language, when absent. */
  widgets?: WidgetCardDto[];
  /** Whether the user has the widgets of Plinth off. */
  widgetsOff?: boolean;
  /** What the template changes of the drawings, by the look and its part; a `glass`, by its name in `images`. Over its `widgetLooks`. */
  widgetParts?: Record<string, Record<string, string>>;
  /** Why what the template changes of the widgets can only be changed by hand. */
  widgetByHand?: Reason;
  /** What a part is painted with while the template writes nothing for it, by the look: Rust moves a colour that is not seen. */
  movedParts?: Record<string, Record<string, string>>;
  /** What `look_edit` says of a part while it is that `colour`: that it is not told from its key. The fake measures nothing. */
  badParts?: (PartFailure & { look: string; colour: string })[];
};

/** A theme as its fixture has it: every colour, those of each tone, and the red of a button that quits. */
export type FakeTheme = {
  vars: Record<string, string>;
  tones: Record<string, Record<string, string>>;
  /** What a button that quits has before anything of its own. */
  quit: Record<string, string>;
};

/** A picture of the user: `uri` tells it apart from others. `weighed`, what it had and has in bytes, when it is only that. */
export type FakePick = {
  name: string;
  uri: string;
  width: number;
  height: number;
  was?: [number, number];
  weighed?: [number, number];
} & FakeCopies;

/** What `still_pictures` and `slowed_pictures` answer of a picture: with either, it moves, which is all that is said of it before. */
export type FakeCopies = { still?: string; balanced?: string };

/** What Rust answers for `crates/plinth-tauri/tests/fixtures/templates/editor.yaml`. */
export const DEFAULT_EDITOR = editorFixture as Editor;

/** The widgets Plinth comes with, as Rust says them in `tag`, each look with its drawing. */
export function widgetCardsIn(tag: string): WidgetCardDto[] {
  const { cards, drawings } = widgetCards as unknown as { cards: Record<string, WidgetCardDto[]>; drawings: Record<string, string> };
  const all = cards[tag] ?? cards.en;
  return all.map((card) => ({ ...card, looks: card.looks.map((look) => ({ ...look, drawing: drawings[`${card.id}/${look.id}`] })) }));
}

/** A button of `BLANK_EDITOR`, the one of the lock with what is its own. */
const blankButton = (own: Partial<EditTemplate["buttons"][number]>): EditTemplate["buttons"][number] => {
  const lock = DEFAULT_EDITOR.template.buttons.find(({ id }) => id === "lock");
  if (lock === undefined) throw new Error("the editor has no lock");
  return { ...lock, ...own };
};
const BLANK_PAGE = { kind: "page", folder: null, page: "page_1" } as const;

/** What the section of the buttons opens for a blank template, as `blank_template.rs` writes it, in English. */
export const BLANK_EDITOR: EditTemplate = {
  ...DEFAULT_EDITOR.template,
  pages: [{ place: BLANK_PAGE, name: "Home", nameLanguage: null, rows: 2, cols: 5, minRows: 2, minCols: 5, background: null }],
  folders: [],
  buttons: [
    blankButton({ id: "clock", place: BLANK_PAGE, label: "{value}", tap: null, shows: true, look: NO_LOOK }),
    blankButton({ id: "back", label: "Back", tap: { kind: "app", action: "app.back" }, row: 0 }),
    blankButton({ id: "lock", row: 1 }),
    blankButton({ id: "mouse", label: "Mouse", tap: { kind: "app", action: "app.toggle_mouse_guard" }, row: 2 }),
    blankButton({ id: "quit", label: "Quit", tap: { kind: "app", action: "app.quit" }, row: 3, look: NO_LOOK }),
  ],
};

/** The icons of the fake, in the order of Rust: a few of each collection by their real names, and as many more as make three batches. */
export const FAKE_ICONS: string[] = [
  "lucide:map",
  "lucide:hammer",
  "lucide:heart-pulse",
  "lucide:lock",
  "lucide:sword",
  "lucide:swords",
  ...Array.from({ length: 200 }, (_, at) => `lucide:shape-${at + 1}`),
  "game:lorc/broadsword",
  "game:lorc/crossed-swords",
  ...Array.from({ length: 40 }, (_, at) => `game:delapouite/thing-${at + 1}`),
];

/** What Rust answers to `find_icons` at a time. */
export const ICON_BATCH = 96;

/** Why a template with anchors or aliases is only to be looked at, as Rust says it. */
const SHORTCUTS: Reason = {
  message: "`editor` uses YAML shortcuts, the signs & and *. It can only be edited by hand, in its file.",
  original: null,
};

/** What Rust says of a file that is not as it was opened. */
const CHANGED = {
  message: "The file of `editor` changed since you opened it, so nothing was saved.",
  original: null,
  changed: true,
  becomesFolder: null,
} satisfies NotSaved;

/** What the fake recorded, read back with `calls(page)`. */
export type FakeCall = { cmd: string; args: unknown };

/**
 * Installs a stand-in for the Tauri backend before the page loads: the same
 * `window.__TAURI_INTERNALS__` shape `mockIPC` in `@tauri-apps/api/mocks`
 * (2.12.5) fills. It answers the panel commands with its pages (three by
 * default), its folders (none by default), a lock and a sidebar, like `Panel`
 * in crates/plinth-tauri/src/panel.rs: a refused swipe or press answers with
 * the unchanged view and the transition `"none"`. The lock stops a swipe
 * unless `options.swipeWhenLocked` lets it through, and a button by its rule:
 * the one `options.lockRules` writes for it, or the default of its action. A press seen on a view that
 * is no longer on screen (its `viewKey`) is refused; one on the view on screen
 * acts by the button's `appAction`, and only on the page shown or the
 * sidebar; a long press or a double tap (`gesture`) answers the view
 * unchanged, as the fake does not know what it does. Folders open from the buttons `options.opens` names, and a key of
 * a folder page is followed by the folder's `after_press`. A button that
 * holds a key (`actionKind` `hold`) is `active` from one press to the next,
 * which any gesture makes; the lock going on and a new template let it go.
 * A button `options.loops` names starts its loop with a tap and is `active`
 * with its `everyMs` until its next gesture, the lock or a new template. A
 * button that `repeats` starts its repeat with the `down` gesture and is
 * `active` with its `everyMs` until `release_press`, `touch_ended`, the lock
 * or a new template; a tap on it only sends its keys. A button that opens a
 * launcher (`appAction` `launch`) answers the view unchanged and takes note of
 * the launcher `options.launches` names for it, read back with `launched(page)`.
 * A new template is a new `generation`, with no folder open. A unit test replays
 * Rust's recorded answers against it. The pages, the sidebar and the
 * theme are built here, in Node, and handed to the page as an argument.
 * `widget_looks` answers with `options.looks`, and `emitWidgets` gives a button what its widget says
 * now, with the colours and the image of its key, and fires `panel-readings`: the fake works nothing out.
 * `template_images` answers with `options.images`, and every view carries
 * `options.panelBackgroundId`, when given, as the image behind the panel. `list_displays` answers
 * with `options.displays`, and the settings start on `options.saved`; `placed`, where the panel is,
 * is the saved display while it is among them, and otherwise the window on the primary one, as
 * Rust's `placement` does. With `options.refuse`, a display is refused with that
 * text and nothing changes; without it, `set_display_settings`, `set_key_size`,
 * `set_layout`, `set_motion`, `set_keep_mouse_off`, `set_keep_windows_off`, `set_panel_on_screen` and `set_sidebar_side`
 * keep what they get, fire `panel-changed`, as Rust does before it answers,
 * and answer with all the settings, `Medium` keys and `fill`, unless `options.saved` says
 * others, and `options.motion` at first, as `display_settings` does after, with the
 * size of the panel, its display's when it is full screen and 900×300 as a
 * window, the key size in use (`keyInUse`): with `fill`, `small`, and with `fixed` the largest
 * up to the chosen one with which every page and folder of the template fits, as Rust's
 * `key_in_use`; the sizes with which it fits (`keysThatFit`) and whether its theme asks for keys
 * as large as the largest (`templateSetsKeys`), the same in both layouts, as Rust's `fits_key` and
 * `template_sets_keys`; and the grid that fits it with that size; every view carries the
 * grid of that size too, unless `options.grid` gives one, and the
 * motion, how much the pictures move, and whether the mouse is kept off the panel (`mouseGuard`), on at
 * first, which a tap on a mouse button (`appAction` `toggle_mouse_guard`) and
 * `set_keep_mouse_off` change, as the side is the view's and the settings'. Whether the windows are
 * kept off it, on at first too, is only of the settings. With the panel off this computer
 * (`set_panel_on_screen`) the application in use is not followed and a pick asks nothing: it is put
 * at once, as the user's own; and the lock goes off. On again, the template of the application in use comes back.
 * `set_moving_pictures` does as those, but fires `panel-readings`: only the view is asked for again. With
 * `balanced`, and an image that has a slowed one, it then fires `panel-changed`, as Rust once it is made. `options.movingPictures` is the one at first, and a name Rust does not know is refused.
 * `emitSettingsChanged` changes either and fires `settings-changed`, as a
 * press on the panel does, and `emitDisplaysChanged` changes the displays and
 * fires it too. Every listener is kept
 * with its event, so `emitPanelChanged` can change the template and fire
 * `panel-changed`, and `emitTemplateError` fire `template-error`, as the
 * tray does, and `emitReadings` give buttons new labels and fire
 * `panel-readings`, as Rust's reading thread does. A button with no tap
 * (`actionKind` `none`) is never `enabled`, and every press on it answers the
 * view unchanged. `template_checks` answers with the template's `options.contrast`, `options.languages` and `options.widgetChecks`, and
 * `default_theme` with the default theme, whatever the template's. `fit_settings_window` answers
 * with nothing, and the page keeps its size, unless it has the window of `giveWindow`. The import window's `import_summary` answers with
 * `options.importSummary`, `import_accept` and `import_save_report` with
 * `options.importDone`, and `import_cancel` with nothing.
 * `list_templates` answers with `options.templates`. `set_template` puts one of them on the panel,
 * with none waiting, and fires `panel-changed` before it answers, as Rust does; one that is not
 * in the list, or that does not load (`refuse`), is refused with Rust's words, and nothing changes
 * or is fired. While the application in use has its own on the panel, a pick of another one that
 * loads changes nothing: it leaves a question, of a new `id`, in place of the one there was, and
 * fires `template-question` with it and `settings-changed`; a pick of the one on the panel only
 * takes the question away. `template_question` answers with the one that waits, `options.asked` at
 * first, and `answer_template_question` takes it away, with the template asked put on the panel if
 * it says so, and that program brings it from then on; an old `id` does nothing. Another application that rules,
 * or another template for this one, takes it away too. Whatever takes it away fires both events,
 * with null. With the lock on, which `options.locked` turns on from the start, `set_template` is
 * refused with Rust's words, a pick in the tray does nothing, and the template that rules waits
 * until the lock goes off; the lock fires `settings-changed`. `emitTemplatePicked` picks one as the tray does, `changeTemplates` changes what is in
 * the folders and says nothing, and `holdAnswers` keeps the answers of a command until
 * `letAnswerGo`.
 * `create_template` adds one to the user's, blank or from another, with the first title that is free, and picks it as
 * `set_template` does: with the lock on, or an application in use, it is made all the same, and the answer says so.
 * `list_applications` answers with `options.applications`, each with why its template does not
 * reach the panel, and `open_applications` with the programs that are open and not in that list.
 * `set_application` and `remove_application` change the list, put on the panel the template that
 * rules then for the program in use, with `panel-changed` fired only if it is another, fire
 * `settings-changed` and answer with the list, as Rust does; a refused one changes and fires
 * nothing. `choose_application_file` answers with `file`, or refuses one already in the list.
 * `pick_picture` gives what `options.editor.picks` has, with a number for each picture, the same one for the same
 * picture; saved, each one is a file of `images`, and a template of a single file is a folder from then on, once the
 * name `options.editor.folders` says is accepted.
 * `open_editor` answers with `options.editor`; `save_edit` keeps the draft, fires `panel-changed` and
 * answers with its new number, and `check_edit` finds nothing wrong, unless `options.editor` says so.
 * A page of a draft without buttons is always wrong, and so are a folder without the name it had, or new, and one that
 * nothing opens, as they are for Rust.
 * `look_edit` answers with the colours of the theme of the draft, with `options.editor.ownValues` over it while it has any and
 * the text it is made of too,
 * and what `options.editor.badly` says.
 * A press on a button that quits closes nothing without `confirmed`; with it, `hasQuit` gives its id.
 * `language_settings` answers with `options.language`, and `set_language` keeps the one chosen, fires
 * `language-changed` with the tag of the one Plinth speaks then, `panel-changed` and
 * `settings-changed`, and answers with the settings; one that is not offered is refused.
 * `emitLanguageChanged` chooses one as another window does.
 * `list_plugins` answers with Performance Meter in the language of now, with what `options.plugins` says was chosen of it
 * and what the template on the panel has. `set_plugin_on` and `set_plugin_setting` change it, fire `panel-readings` and
 * answer with the list; with `keep` false what is shown changes and is not kept, until the next change. With
 * `options.plugins.fail` nothing is kept: it is refused, and what is shown is what was kept. `emitPluginStopped` stops it
 * as Rust does at its third failure, and `take_plugin_stops` answers it once, as what `options.plugins.untold` says. A unit test compares its numbers with those of Rust.
 * `changeApplications` changes any of it and says nothing, `emitInUse` brings another program to the
 * front, `emitLocked` turns the lock and `emitAnswered` answers the question as the panel's own window does.
 */
export async function installFakeBackend(page: Page, options: FakeOptions = {}): Promise<void> {
  await page.addInitScript(fakeWindow, fakeSetup(options));
}

/** What the fake backend starts from: `options` with the defaults filled in, as the page gets them. */
export type FakeSetup = Pick<FakeOptions, "sidebarSide" | "failPress" | "motion" | "movingPictures" | "refuse" | "locked" | "asked" | "failSettings"> & {
  data: TemplateData;
  /** What `default_theme` answers: Plinth's default theme. */
  defaultTheme: ThemeVars;
  displays: Display[];
  saved: SavedSettings;
  /** The grid of every view, when the test gives one. */
  grid?: KeyGrid;
  importSummary: ImportSummary;
  importDone: ImportDone;
  startupErrors: TemplateError[];
  templates: Pick<FakeTemplates, "active" | "app" | "waiting" | "embedded"> & { builtin: TemplateEntry[]; user: TemplateEntry[] };
  applications: FakeApplications;
  language: LanguageSettings;
  editor: Editor;
  /** The widgets there are, by the language of Plinth, and what the template changes of their drawings. */
  widgets: {
    cards: Record<string, WidgetCardDto[]>;
    moved: NonNullable<FakeEditor["movedParts"]>;
    bad: NonNullable<FakeEditor["badParts"]>;
  };
  /** What the section of the buttons opens for a blank template. */
  blank: EditTemplate;
  /** What the colours of a draft come from: each theme with its tones, the values of the template, and what is said that reads badly. */
  looks: {
    themes: Record<string, FakeTheme>;
    ownValues: Record<string, string>;
    badly: NonNullable<FakeEditor["badly"]>;
    fail: number[];
  } & Pick<FakeEditor, "roomWithoutOwn">;
  editorSays: Pick<FakeEditor, "problem" | "without" | "refuse" | "changed" | "still" | "notShown" | "left" | "unchosen"> &
    Required<Pick<FakeEditor, "picks" | "folders">>;
  editorChangedSays: NotSaved;
  /** The icons there are, how many are given at a time, and the drawings of those the template has. */
  icons: { names: string[]; batch: number; known: Editor["images"]; fail: number[] };
  /** What is said of a draft made of a text that is not there. */
  originalGone: EditProblem & NotSaved;
  keyLabels: Record<string, string>;
  bin: FakeBin;
  hold: HeldCommand[];
  plugins: FakePlugins & { asItComes: Record<string, PluginDto>; says: Record<string, Record<FakeStop, string>> };
};

/** `template` with `parts`, as `FakeEditor.widgetParts` says them, as what it changes of the widget of Plinth. */
function changing(template: EditTemplate, parts: FakeEditor["widgetParts"]): EditTemplate {
  if (parts === undefined) return template;
  const { widgetLooks: _, ...rest } = template;
  const value = (raw: string): PartValue => {
    if (raw.startsWith("#")) return { kind: "colour", colour: raw };
    return /^\d+ms$/.test(raw) ? { kind: "time", ms: parseInt(raw) } : { kind: "image", image: { kind: "file", path: raw } };
  };
  const looks = Object.entries(parts).map(([look, its]) => [look, Object.fromEntries(Object.entries(its).map(([part, raw]) => [part, value(raw)]))]);
  return looks.length === 0 ? rest : { ...rest, widgetLooks: { "performance-meter": Object.fromEntries(looks) } };
}

/** The setup of a fake backend for `options`. */
export function fakeSetup(options: FakeOptions = {}): FakeSetup {
  const templates = { ...DEFAULT_TEMPLATES, ...options.templates };
  return {
    sidebarSide: options.sidebarSide,
    failPress: options.failPress,
    data: templateData(options),
    defaultTheme: defaultTheme.vars,
    displays: options.displays ?? DEFAULT_DISPLAYS,
    saved: { monitor: null, fullScreen: false, keySize: "medium", layout: "fill", onScreen: true, ...options.saved },
    refuse: options.refuse,
    locked: options.locked,
    asked: options.asked,
    failSettings: options.failSettings,
    grid: options.grid,
    motion: options.motion ?? "always",
    movingPictures: options.movingPictures,
    importSummary: options.importSummary ?? DEFAULT_IMPORT_SUMMARY,
    importDone: options.importDone ?? DEFAULT_IMPORT_DONE,
    startupErrors: [...(options.startupErrors ?? [])],
    templates: {
      ...templates,
      builtin: templateEntries(templates.builtin),
      user: templateEntries(templates.user),
    },
    applications: { ...DEFAULT_APPLICATIONS, ...options.applications },
    language: { ...DEFAULT_LANGUAGE, ...options.language },
    editor: {
      ...DEFAULT_EDITOR,
      template: changing(options.editor?.template ?? DEFAULT_EDITOR.template, options.editor?.widgetParts),
      ...(options.editor?.own === false && { own: false, key: "builtin:editor.yaml", copyName: "editor 2" }),
      ...options.editor?.limits,
      images: { ...DEFAULT_EDITOR.images, ...options.editor?.images },
      launchers: options.editor?.launchers ?? DEFAULT_EDITOR.launchers,
      readOnly: options.editor?.readOnly === true ? SHORTCUTS : null,
    },
    widgets: {
      cards: Object.fromEntries(
        TEN_LANGUAGES.map(({ tag }) => {
          const byHand = options.editor?.widgetByHand;
          const cards = options.editor?.widgets ?? widgetCardsIn(tag);
          return [tag, byHand === undefined ? cards : cards.map((card) => ({ ...card, byHand }))];
        }),
      ),
      moved: options.editor?.movedParts ?? {},
      bad: options.editor?.badParts ?? [],
    },
    blank: BLANK_EDITOR,
    looks: {
      themes: { default: defaultTheme, neon: neonTheme, mosaico: mosaicoTheme, continuo: continuoTheme, arte: arteTheme, cristal: cristalTheme },
      ownValues: options.editor?.ownValues ?? {},
      badly: options.editor?.badly ?? [],
      roomWithoutOwn: options.editor?.roomWithoutOwn,
      fail: options.editor?.failLooks ?? [],
    },
    editorSays: {
      problem: options.editor?.problem,
      without: options.editor?.without,
      refuse: options.editor?.refuse,
      changed: options.editor?.changed,
      still: options.editor?.still,
      notShown: options.editor?.notShown,
      unchosen: options.editor?.unchosen,
      left: options.editor?.left,
      picks: options.editor?.picks ?? [],
      folders: options.editor?.folders ?? ["editor"],
    },
    originalGone: {
      message:
        "Plinth no longer has what this goes back to, so something would be missing. Nothing was saved: discard the changes.",
      original: null,
      changed: false,
      becomesFolder: null,
      reason: "original-gone",
      button: null,
      face: null,
      gesture: null,
      step: null,
      place: null,
      folder: null,
    },
    editorChangedSays: typeof options.editor?.changed === "string" ? { ...CHANGED, message: options.editor.changed } : CHANGED,
    keyLabels: options.keyLabels ?? {},
    bin: options.bin ?? "works",
    icons: { names: FAKE_ICONS, batch: ICON_BATCH, known: DEFAULT_EDITOR.images, fail: options.failIcons ?? [] },
    hold: options.hold ?? [],
    plugins: { ...options.plugins, off: options.plugins?.off ?? options.editor?.widgetsOff, asItComes: pluginsFixture.asItComes as Record<string, PluginDto>, says: pluginsFixture.stopped },
  };
}

/**
 * Puts the fake backend for `setup` on `w`, the page's `window` by default:
 * `__TAURI_INTERNALS__` and the hooks `emitPanelChanged`, `emitTemplateError`
 * and `calls` use. Self-contained: Playwright sends its source to the page, so
 * it may only use its arguments and globals.
 */
export function fakeWindow(
  setup: FakeSetup,
  w: Record<string, unknown> = window as unknown as Record<string, unknown>,
): void {
  let data = setup.data;
  /**
   * The root's page and the folders open over it, outermost first, each with
   * the page it shows: Rust's `NavState`, by positions.
   */
  const state = {
    generation: 1,
    page: 0,
    stack: [] as { folder: string; page: number }[],
    locked: setup.locked ?? false,
    sidebarSide: setup.sidebarSide ?? "right",
    motion: setup.motion ?? "always",
    movingPictures: setup.movingPictures ?? "quality",
    /** Whether the mouse is kept off the panel, as Rust's `keep_mouse_off`: on before the user chooses. */
    mouseGuard: true,
    /** The ids of the buttons whose key is held down, as Rust's `RuntimeState::active`. */
    held: new Set<string>(),
    /** The buttons whose loop runs, each with its `every_ms`, as Rust's `RuntimeState::active`. */
    looping: new Map<string, number>(),
    /** The buttons whose repeat runs, each with its `every_ms`, as Rust's `RuntimeState::active`. */
    repeating: new Map<string, number>(),
    /** The label each button shows for its last reading, by its id, as Rust's `RuntimeState::readings`. */
    values: new Map<string, string>(),
    /** What each widget says since its last reading, and how its key is then, by the id of its button. */
    widgets: new Map<string, FakeWidgetReading>(),
  };
  const calls: { cmd: string; args: unknown }[] = [];
  /** The launchers Rust would open once a press answers, in order. */
  const launched: string[] = [];
  /** The buttons that closed Plinth, in order: the page stays, to look at it. */
  const quits: string[] = [];
  /** The side of a key of each size, in pixels, as Rust's `KeySize::px`. */
  const KEY_PX: Record<KeySize, number> = { small: 64, medium: 80, large: 96 };
  /**
   * The settings the view does not hold too: whether the mouse is kept off and the side are
   * `state`'s. Where the panel is comes from these and the displays.
   */
  let displaySettings: Pick<DisplaySettings, "monitor" | "fullScreen" | "keySize" | "layout" | "motion" | "onScreen"> = {
    ...setup.saved,
    motion: state.motion,
  };
  /** The displays connected now. */
  let displays = setup.displays;
  /** The templates in the folders now, the one on the panel and the one that waits. */
  let templates = setup.templates;
  /**
   * What the section of the buttons opens for each template that has been on the panel, by its key, as it
   * is saved: `options.editor` for the one there is at first.
   */
  const editors = new Map<string | null, Editor>();
  /** The texts that have values of their own over their theme, by their numbers. */
  const withOwn = new Set<number>();
  let revisions = setup.editor.revision;
  /** What the section opens now, for the template on the panel. */
  const editorNow = (): Editor => {
    const key = templates.active?.key ?? null;
    const known = editors.get(key);
    if (known !== undefined) return known;
    const isFirst = editors.size === 0;
    const { editor: its, label } = [...templates.builtin, ...templates.user].find((one) => one.key === key) ?? {};
    const own = isFirst ? setup.editor.own : (its?.own ?? !(key ?? "builtin:").startsWith("builtin:"));
    revisions += 1;
    const opened: Editor = {
      ...setup.editor,
      key,
      label: isFirst ? setup.editor.label : (its?.label ?? label ?? ""),
      own,
      copyName: own ? null : "editor 2",
      template: (isFirst ? undefined : its?.template) ?? setup.editor.template,
      revision: revisions,
      bases: [revisions],
    };
    editors.set(key, opened);
    if (opened.template.theme.own > 0) withOwn.add(revisions);
    return opened;
  };
  /** How much fits the panel, its window and the sidebar with the theme of `draft`. */
  const roomOf = ({ theme }: EditTemplate) => {
    const { maxRows, maxCols, windowRows, windowCols, maxSidebar } = { ...setup.editor, ...(theme.own === 0 && setup.looks.roomWithoutOwn) };
    return { maxRows, maxCols, windowRows, windowCols, maxSidebar };
  };
  /** How many times icons were asked for. */
  let iconsAsked = 0;
  const isSamePlace = (a: EditPlace, b: EditPlace) =>
    a.kind === "page" && b.kind === "page" ? a.folder === b.folder && a.page === b.page : a.kind === b.kind;
  /** Whether `button` opens the folder `id`, with what it does in its other languages too if `inOthers`. */
  const opensFolder = ({ tap, longPress, doubleTap, apart = [] }: EditTemplate["buttons"][number], id: string, inOthers = false) =>
    [tap, longPress, doubleTap, ...(inOthers ? apart.map(({ action }) => action) : [])].some((action) => {
      const wanted = `app.open_folder:${id}`;
      if (action?.kind === "steps") return action.steps.some((step) => step.kind === "app" && step.action === wanted);
      return action?.kind === "app" && action.action === wanted;
    });
  /** The first folder of `draft` with no way to it from the root or the sidebar, going through the others. */
  const lostFolder = ({ folders, buttons }: EditTemplate) => {
    const there = new Set<string>();
    const isSeen = ({ place }: EditTemplate["buttons"][number]) =>
      place.kind === "sidebar" || place.folder === null || there.has(place.folder);
    for (let before = -1; before !== there.size; ) {
      before = there.size;
      const seen = buttons.filter(isSeen);
      for (const { id } of folders) if (seen.some((button) => opensFolder(button, id, true))) there.add(id);
    }
    return folders.find(({ id }) => !there.has(id));
  };
  /**
   * `draft`, made of `was`, as Rust reads it once it is in its file: a page that is new, or of another size than the one
   * its buttons and what it said give it, says its own, the buttons come page by page, and a folder is in the first one that opens it, or in none if the root does.
   */
  const readAgain = (draft: EditTemplate, was: EditTemplate): EditTemplate => {
    const pages = draft.pages.map((page) => {
      const old = was.pages.find(({ place }) => isSamePlace(place, page.place));
      const { rows, cols } = page;
      const on = draft.buttons.filter(({ place }) => isSamePlace(place, page.place));
      const ends = { rows: on.map(({ row, rowSpan }) => row + rowSpan), cols: on.map(({ col, colSpan }) => col + colSpan) };
      const isAsLarge = Math.max(old?.minRows ?? 0, ...ends.rows) === rows && Math.max(old?.minCols ?? 0, ...ends.cols) === cols;
      return old !== undefined && isAsLarge ? page : { ...page, minRows: rows, minCols: cols };
    });
    const places: EditPlace[] = [...pages.map(({ place }) => place), { kind: "sidebar" }];
    const buttons = places.flatMap((place) => draft.buttons.filter((button) => isSamePlace(button.place, place)));
    const folders = draft.folders.map((folder) => {
      const from = buttons
        .filter((button) => opensFolder(button, folder.id))
        .map(({ place }) => (place.kind === "page" ? place.folder : null))
        .filter((one) => one !== folder.id);
      return { ...folder, parent: from.includes(null) ? null : (from.at(0) ?? null) };
    });
    // Plinth's own is not written: it is what there is without a theme. One that writes it goes on writing it.
    const isDefault = (base: string | null) => (base ?? "default") === "default";
    const { base, own } = draft.theme;
    const stays = own === was.theme.own && isDefault(base) && isDefault(was.theme.base);
    const theme = stays ? was.theme : { base: isDefault(base) && own === 0 ? null : base, own };
    // A look without parts is not written, nor a widget without looks; and all of them come in the order of their names.
    const inOrder = <T>(all: Record<string, T>, isEmpty: (one: T) => boolean) =>
      Object.fromEntries(Object.entries(all).filter(([, one]) => !isEmpty(one)).sort(([a], [b]) => (a < b ? -1 : 1)));
    const isBare = (one: object) => Object.keys(one).length === 0;
    const { widgetLooks = {}, ...rest } = draft;
    const looks = Object.entries(widgetLooks).map(([widget, all]) => [widget, inOrder(Object.fromEntries(Object.entries(all).map(([look, parts]) => [look, inOrder(parts, () => false)])), isBare)] as const);
    const changed = inOrder(Object.fromEntries(looks), isBare);
    return { ...rest, ...(!isBare(changed) && { widgetLooks: changed }), theme, pages, folders, buttons: buttons.map((button) => ({ ...button, copyOf: null })) };
  };
  /** `picture` as Rust says it: its copies are asked for apart. */
  const withoutCopies = <T extends FakeCopies>({ still, balanced, ...picture }: T) => ({
    ...picture,
    ...((still ?? balanced) !== undefined && { moves: true }),
  });
  const saidOf = (editor: Editor): Editor => {
    const images = Object.entries(editor.images as Record<string, EditorImage & FakeCopies>);
    return { ...editor, images: Object.fromEntries(images.map(([name, image]) => [name, withoutCopies(image)])) };
  };
  /** How many times it was asked how the buttons look. */
  let looksAsked = 0;
  /** What is chosen the next times, and the pictures there are, each with its number less one. */
  const picks = [...setup.editorSays.picks];
  const picked: FakePick[] = [];
  /** What the folder is called the next times it is said. */
  const folderNames = [...setup.editorSays.folders];
  /** `template` with each new picture as `file` says, by its number. */
  const withFiles = (template: EditTemplate, file: (id: number, widget?: string) => string): EditTemplate => {
    const one = (picture: Picture | null): Picture | null =>
      picture?.kind === "new" ? { kind: "file", path: file(picture.id) } : picture;
    const look = (its: Look): Look => ({ ...its, icon: one(its.icon), image: one(its.image) });
    // Those of the widgets go first: one of a button can be in the folder of a widget, and not the other way round.
    const part = (widget: string, value: PartValue): PartValue =>
      value.kind === "image" && value.image.kind === "new" ? { kind: "image", image: { kind: "file", path: file(value.image.id, widget) } } : value;
    const inEach = <T, U>(all: Record<string, T>, to: (one: T, name: string) => U) => Object.fromEntries(Object.entries(all).map(([name, one]) => [name, to(one, name)]));
    const widgetLooks = template.widgetLooks && inEach(template.widgetLooks, (looks, widget) => inEach(looks, (parts) => inEach(parts, (value) => part(widget, value))));
    return {
      ...template,
      ...(widgetLooks !== undefined && { widgetLooks }),
      pages: template.pages.map((page) => ({ ...page, background: one(page.background) })),
      background: one(template.background),
      panelBackground: one(template.panelBackground),
      buttons: template.buttons.map((button) => ({
        ...button,
        look: look(button.look),
        faces: button.faces.map((face) => ({ ...face, look: look(face.look) })),
      })),
    };
  };
  /** The drawing of an icon: a square of its own size for each, so that no two are the same. */
  const drawingOf = (name: string): string => {
    const known = setup.icons.known[name];
    if (known !== undefined) return known.uri;
    const size = 200 + setup.icons.names.indexOf(name);
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"><path d="M0 0h${size}v${size}H0z"/></svg>`;
    return `data:image/svg+xml;base64,${btoa(svg)}`;
  };
  /** Whether its file is not as it was opened: once it has been said, opening it again reads it as it is. */
  let editorChanged: "no" | "yes" | "said" = setup.editorSays.changed ? "yes" : "no";
  /** The applications with a template now, and what is open. */
  let applications = setup.applications;
  /** Where the last change of the displays left the panel, when it said so, until another display is chosen. */
  let placedByChange: DisplaySettings["placed"] | undefined;
  /** Where the panel is for the saved choice: on its display, or the window on the primary one. */
  const placedNow = (): DisplaySettings["placed"] => {
    if (placedByChange !== undefined) return placedByChange;
    const { monitor, fullScreen } = displaySettings;
    if (monitor !== null && displays.some((display) => display.id === monitor)) return { monitor, fullScreen };
    const main = displays.find((display) => display.primary) ?? displays[0];
    return { monitor: main?.id ?? null, fullScreen: false };
  };
  /** The size of the panel where it is: its display's in full screen, and otherwise the window's, as Rust's `panel_size`. */
  const panelSize = (): { width: number; height: number } => {
    const { monitor, fullScreen } = placedNow();
    const on = fullScreen ? displays.find((display) => display.id === monitor) : undefined;
    return on === undefined ? { width: 900, height: 300 } : { width: on.width, height: on.height };
  };
  /** The keys of the size `key` that fit the panel with the layout tokens of `theme`, as Rust's `key_capacity_with` counts them. */
  const capacity = (theme: ThemeVars, key: KeySize): { rows: number; cols: number; keySize: number } => {
    const px = (token: string) => Number.parseFloat((theme as Record<string, string>)[`--plinth-size-${token}`] ?? "0");
    const { width, height } = panelSize();
    const keySize = Math.max(px("button-min"), KEY_PX[key]);
    const count = (length: number) =>
      Math.floor((Math.max(0, length - 2 * px("page-padding")) + px("page-gap")) / (keySize + px("page-gap")));
    return { rows: count(height), cols: count(width - px("sidebar-width")), keySize };
  };
  /** Whether the largest page of the template, those of its folders included, fits the panel with keys of the size `key`. */
  const fitsKey = (key: KeySize): boolean => {
    const pages = [...data.pages, ...data.folders.flatMap((folder) => folder.pages)];
    const fit = capacity(data.theme, key);
    return pages.every((page) => page.rows <= fit.rows && page.cols <= fit.cols);
  };
  /** Whether the keys of the template are as large as `large` with any size, as Rust's `template_sets_keys`. */
  const templateSetsKeys = (): boolean => capacity(data.theme, "small").keySize >= KEY_PX.large;
  /** The key size the panel uses, as Rust's `key_in_use`: it is not saved, so the chosen one comes back where it fits. */
  const keyInUse = (): KeySize => {
    if (displaySettings.layout === "fill") return "small";
    const upToChosen = (["large", "medium"] as const).filter((key) => KEY_PX[key] <= KEY_PX[displaySettings.keySize]);
    return upToChosen.find(fitsKey) ?? "small";
  };
  /** Why something failed, as Rust sends it: a text alone is in English already. */
  const reason = (why: string | Reason): Reason => (typeof why === "string" ? { message: why, original: null } : why);
  /** Refuses a change when the setup says so, as Rust does. */
  const refuseIfTold = () => {
    if (setup.refuse !== undefined) throw reason(setup.refuse);
  };
  /** Whether the windows of other applications are kept off the panel. */
  let keepWindowsOff = true;
  /** All the settings, as `display_settings` answers them. */
  const settingsNow = (): DisplaySettings => {
    const fit = capacity(setup.defaultTheme, keyInUse());
    const size = panelSize();
    return {
      ...displaySettings,
      keyInUse: keyInUse(),
      keysThatFit: (["small", "medium", "large"] as const).filter(fitsKey),
      templateSetsKeys: templateSetsKeys(),
      keepMouseOff: state.mouseGuard,
      keepWindowsOff,
      movingPictures: state.movingPictures,
      // The settings only have the two sides.
      sidebarSide: state.sidebarSide as SidebarSide,
      fitRows: fit.rows,
      fitCols: fit.cols,
      panelWidth: size.width,
      panelHeight: size.height,
      placed: placedNow(),
    };
  };

  /** The folder of `id`, if the template has it. */
  const folderOf = (id: string | undefined) => data.folders.find((f) => f.id === id);
  /** The open folder on top, if any. */
  const top = () => state.stack.at(-1);
  /**
   * The deck on screen: its name in the view key, its pages, their ids and their names (the
   * root's pages have none here), and the page shown.
   */
  const deck = () => {
    const frame = top();
    const folder = folderOf(frame?.folder);
    if (frame && folder) {
      const { id, pages, pageIds, pageNames = [] } = folder;
      return { name: id, pages, pageIds, pageNames, page: frame.page };
    }
    return { name: "root", pages: data.pages, pageIds: data.pageIds, pageNames: [] as (string | null)[], page: state.page };
  };
  /** The open folders, outermost first, each by its `name` or its id, as Rust's `Crumb`. */
  const trail = () =>
    state.stack.map(({ folder }) => ({ id: folder, name: folderOf(folder)?.name ?? folder }));
  /** The page shown, in the deck on screen. */
  const showing = (page: number) => {
    const frame = top();
    if (frame) frame.page = page;
    else state.page = page;
  };

  /** The key of the view on screen: `<deck>/<page>`, the deck `root` or a folder's id. */
  const key = () => {
    const shown = deck();
    return `${shown.name}/${shown.pageIds[shown.page]}`;
  };

  /**
   * Whether the lock stops `c`, as Rust's `Component::lock_rule`: the lock itself never, whatever
   * the template writes; otherwise what the template writes, or the default of its action, which
   * stops every move, quitting and opening a launcher, and nothing else.
   */
  const disabledWhenLocked = (c: ComponentDto): boolean => {
    if (c.appAction === "toggle_lock") return false;
    const written = data.lockRules[c.id];
    if (written !== undefined) return written;
    switch (c.appAction) {
      case "next_page":
      case "prev_page":
      case "go_to_page":
      case "open_folder":
      case "back":
      case "home":
      case "quit":
      case "launch":
        return true;
      default:
        return false;
    }
  };
  /** Whether the lock lets `c` work now, as Rust's `lock_allows`: always unlocked, and locked only if its rule allows it. */
  const lockAllows = (c: ComponentDto): boolean => !state.locked || !disabledWhenLocked(c);
  /**
   * Whether a press on `c` now would do what it says, as Rust's gate decides:
   * the lock must let it work; then a page forward needs a page there, a page
   * back one there or a folder to close, back and home an open folder, and
   * opening a folder a folder of that id. The rest is always available.
   */
  const available = (c: ComponentDto): boolean => {
    // A button with no tap has nothing to make available.
    if (c.actionKind === "none") return false;
    if (!lockAllows(c)) return false;
    switch (c.appAction) {
      case "next_page":
        return deck().page < deck().pages.length - 1;
      case "prev_page":
        return deck().page > 0 || top() !== undefined;
      case "back":
      case "home":
        return top() !== undefined;
      case "open_folder":
        return folderOf(data.opens[c.id]) !== undefined;
      default:
        return true;
    }
  };
  /** Whether a swipe now would change page, as Rust's `canSwipe`: always unlocked, and locked only if the template lets it. */
  const canSwipe = () => !state.locked || data.swipeWhenLocked;
  /**
   * `components` with `enabled` as the state on screen gives it, `active` on those that hold their
   * key, and the label of their last reading on those that were read.
   */
  const isOn = (c: ComponentDto): boolean =>
    (c.appAction === "toggle_lock" && state.locked) || (c.appAction === "toggle_mouse_guard" && state.mouseGuard);
  const gated = (components: ComponentDto[]) =>
    components.map((c) => ({
      ...c,
      // What is on is of the panel, however it was turned: Rust counts no taps for it.
      ...(isOn(c) && data.on[c.id]),
      ...(state.values.has(c.id) && { label: state.values.get(c.id) ?? null }),
      ...state.widgets.get(c.id),
      enabled: available(c),
      ...(state.held.has(c.id) && { active: { kind: "hold" as const } }),
      ...(state.looping.has(c.id) && { active: { kind: "loop" as const, everyMs: state.looping.get(c.id) ?? 0 } }),
      ...(state.repeating.has(c.id) && { active: { kind: "repeat" as const, everyMs: state.repeating.get(c.id) ?? 0 } }),
    }));
  const gatedPage = (page: PageDto) => ({ ...page, components: gated(page.components) });

  const view = (transition: NavTransition = "none") => ({
    generation: state.generation,
    language: data.language,
    view: {
      key: key(),
      location: {
        deck: deck().name,
        pageIndex: deck().page,
        pageCount: deck().pages.length,
        trail: trail(),
        pageName: deck().pageNames[deck().page] ?? null,
      },
      page: gatedPage(deck().pages[deck().page]),
    },
    transition,
    locked: state.locked,
    canSwipe: canSwipe(),
    sidebar: gated(data.sidebar),
    // As Rust decides it, on the template and not on what the launchers leave of it.
    sidebarIndicator: data.pages.length > 1 || data.folders.length > 0,
    sidebarSide: state.sidebarSide,
    // What Rust sends for a template that names no theme; `theme` may still carry its own values.
    themeName: "default",
    theme: data.theme,
    // `motion.page-transition.duration` of the default theme.
    pageTransitionMs: 200,
    effects: data.effects,
    gestures: data.gestures,
    grid: setup.grid ?? { ...capacity(data.theme, keyInUse()), mode: displaySettings.layout },
    motion: state.motion,
    movingPictures: state.movingPictures,
    mouseGuard: state.mouseGuard,
    // Left out without one, as Rust leaves it out for a template without `panel_background`.
    ...(data.panelBackgroundId !== undefined && { panelBackgroundId: data.panelBackgroundId }),
  });

  const callbacks = new Map<number, (payload: unknown) => void>();
  let nextId = 1;
  /** Callback id → event name of the listeners still registered, and the window each hears for: any without one. */
  const listeners = new Map<number, { event: string; window: string | null }>();

  /**
   * Fires `event` with `payload` at its listeners, and only at them. With `to`, only at those that hear for that
   * window or for any, as Tauri does: one that does not say which hears what is told to another.
   */
  const emit = (event: string, payload: unknown, to?: string) => {
    for (const [id, on] of listeners) {
      const hears = to === undefined || on.window === null || on.window === to;
      if (on.event === event && hears) callbacks.get(id)?.({ event, id, payload });
    }
  };

  /** What a `set_*` answers once it has changed something: the settings, after telling every window that the panel changed. */
  const changed = (): DisplaySettings => {
    emit("panel-changed", null);
    return settingsNow();
  };

  /**
   * A move by a swipe (`navigate`), as Rust's `NavState::apply` makes it: the
   * transition, or `"none"` when the lock stops the swipe (`canSwipe`) or there
   * is nowhere to go, and then nothing changes. A button's move is stopped
   * before, by its own rule, in `press`.
   */
  const swipe = (to: () => NavTransition): NavTransition => (canSwipe() ? to() : "none");

  /** Closes the top folder: `"pop"`, or `"none"` at the root. */
  const closeTop = (): NavTransition => {
    if (state.stack.length === 0) return "none";
    state.stack.pop();
    return "pop";
  };

  /**
   * A page forward (`1`) or back (`-1`) in the deck on screen. Back on the
   * first page of a folder closes it; the last page, or the root's first,
   * goes nowhere.
   */
  const turnPage = (step: 1 | -1): NavTransition => {
    const target = deck().page + step;
    if (target < 0) return closeTop();
    if (target >= deck().pages.length) return "none";
    showing(target);
    return step === 1 ? "next" : "prev";
  };

  /**
   * Opens the folder `id` on its first page; one already open is shown again
   * on the page it kept, closing those over it. `"none"` for no such folder,
   * or the one on top.
   */
  const openFolder = (id: string | undefined): NavTransition => {
    const folder = folderOf(id);
    if (!folder) return "none";
    const at = state.stack.findIndex((frame) => frame.folder === folder.id);
    if (at === -1) {
      state.stack.push({ folder: folder.id, page: 0 });
      return "push";
    }
    if (at === state.stack.length - 1) return "none";
    state.stack.length = at + 1;
    return "pop";
  };

  /** Closes every folder: `"pop"`, or `"none"` at the root. */
  const goHome = (): NavTransition => {
    if (state.stack.length === 0) return "none";
    state.stack = [];
    return "pop";
  };

  /**
   * After a key of the page shown was sent, unless the lock is on: what its
   * folder's `after_press` says, `close` and `home` as back and home do.
   * Nothing at the root.
   */
  const afterPress = (): NavTransition => {
    const folder = folderOf(top()?.folder);
    if (!folder || state.locked) return "none";
    if (folder.afterPress === "close") return closeTop();
    if (folder.afterPress === "home") return goHome();
    return "none";
  };

  /**
   * Whether somebody could take the lock off once `draft` is on the panel, as Rust's `can_unlock`: from the
   * view on screen, or the first one if it is gone, wherever the lock lets a swipe or a button lead.
   */
  const canUnlock = (draft: EditTemplate): boolean => {
    type Place = { page: string; stack: { folder: string; page: string }[] };
    type Action = NonNullable<EditTemplate["buttons"][number]["tap"]>;
    const pagesOf = (folder: string | null) =>
      draft.pages.flatMap(({ place }) => (place.kind === "page" && place.folder === folder ? [place.page] : []));
    const at = ({ page, stack }: Place) => stack.at(-1) ?? { folder: null, page };
    const showing = ({ page, stack }: Place, to: string): Place =>
      stack.length === 0 ? { page: to, stack } : { page, stack: [...stack.slice(0, -1), { ...stack[stack.length - 1], page: to }] };
    const closed = ({ page, stack }: Place): Place | null => (stack.length === 0 ? null : { page, stack: stack.slice(0, -1) });
    /** Where the action `app.…` leads from `place`: null if it is refused, and the same place if it does not move. */
    const moved = (place: Place, action: string): Place | null => {
      const [name, target = ""] = action.replace(/^app\./, "").split(":");
      const { folder, page } = at(place);
      const pages = pagesOf(folder);
      const now = pages.indexOf(page);
      if (name === "next_page") return now + 1 < pages.length ? showing(place, pages[now + 1]) : null;
      if (name === "prev_page") return now > 0 ? showing(place, pages[now - 1]) : closed(place);
      if (name === "back") return closed(place);
      if (name === "home") return place.stack.length === 0 ? null : { page: place.page, stack: [] };
      if (name === "go_to_page") return pagesOf(null).includes(target) ? { page: target, stack: [] } : null;
      if (name !== "open_folder") return place;
      const [first] = pagesOf(target);
      if (first === undefined) return null;
      const open = place.stack.findIndex((frame) => frame.folder === target);
      const stack = open === -1 ? [...place.stack, { folder: target, page: first }] : place.stack.slice(0, open + 1);
      return { page: place.page, stack };
    };
    const moves = (action: string) => /^app\.(next_page|prev_page|back|home|go_to_page:|open_folder:)/.test(action);
    const appsOf = (action: Action): string[] => {
      if (action.kind === "app") return [action.action];
      return action.kind === "steps" ? action.steps.flatMap((step) => (step.kind === "app" ? [step.action] : [])) : [];
    };

    const start: Place = {
      page: data.pageIds[state.page],
      stack: state.stack.map(({ folder, page }) => ({ folder, page: folderOf(folder)?.pageIds[page] ?? "" })),
    };
    const isThere = pagesOf(null).includes(start.page) && start.stack.every(({ folder, page }) => pagesOf(folder).includes(page));
    const places = [isThere ? start : { page: pagesOf(null)[0], stack: [] }];
    const seen = new Set(places.map((place) => JSON.stringify(place)));
    // It grows as it goes, up to as many as Rust looks at.
    for (let n = 0; n < places.length && n < 500; n += 1) {
      const here = places[n];
      const { folder, page } = at(here);
      const ledTo = data.swipeWhenLocked ? [moved(here, "app.next_page"), moved(here, "app.prev_page")] : [];
      for (const { id, place, tap, longPress, doubleTap, faces, onPanel } of draft.buttons) {
        const isSeen = place.kind === "sidebar" || (place.folder === folder && place.page === page);
        if (!isSeen || onPanel.kind !== "shown") continue;
        const steady = faces.some((face) => face.tap !== null) ? null : tap;
        for (const action of [steady, longPress, doubleTap]) {
          if (action === null) continue;
          const apps = appsOf(action);
          if (apps.includes("app.toggle_lock")) return true;
          if (data.lockRules[id] ?? apps.some(moves)) continue;
          ledTo.push(apps.reduce<Place | null>((from, app) => from && moved(from, app), here));
        }
      }
      for (const there of ledTo) {
        if (there === null || seen.has(JSON.stringify(there))) continue;
        seen.add(JSON.stringify(there));
        places.push(there);
      }
    }
    return false;
  };

  /** A new template on the panel, a new generation on page 0 of the root and unlocked, as Rust's `put_template`. */
  const putTemplate = (next: TemplateData) => {
    data = next;
    state.generation += 1;
    state.page = 0;
    state.stack = [];
    state.locked = false;
    // The template before let its held keys go.
    state.held.clear();
    state.looping.clear();
    state.repeating.clear();
    // Nothing of the new template has been read.
    state.values.clear();
    state.widgets.clear();
  };

  /** What people call the template `key`: its label or, once it is not in its folder, the name it had there, as Rust's `title_of`. */
  const labelOf = (key: string): string => {
    const entry = [...templates.builtin, ...templates.user].find((one) => one.key === key);
    if (entry === undefined) return key.replace(/^builtin:/, "").replace(/\.yaml$/, "");
    // One that does not load is marked, in the language of Plinth.
    return entry.refuse === undefined ? entry.label : entry.label.replace(/ \([^()]*\)$/, "");
  };
  /** Whether another template than `key` is called `title`, whatever its capitals; one of Plinth's only with `all`. */
  const isTaken = (title: string, all: boolean, key?: string) =>
    [...(all ? templates.builtin : []), ...templates.user].some(
      (one) => one.key !== key && labelOf(one.key).replace(/\/$/, "").toLowerCase() === title.toLowerCase(),
    );
  /** A template by its name alone, as Rust's `TemplateChoiceDto::named`. */
  const named = ({ key, label }: NamedTemplate): TemplateChoice => ({
    key,
    label,
    game: "",
    applications: [],
    problem: null,
  });
  /** The template `key` of the folders, if it is there. */
  const entryOf = (key: string) => [...templates.builtin, ...templates.user].find((template) => template.key === key);

  /** The question that waits for its answer, with the key of the template it asks for. */
  let question: (TemplateQuestion & { key: string }) | null = null;
  let questions = 0;
  /** The question as the panel gets it. */
  const questionNow = (): TemplateQuestion | null => {
    if (question === null) return null;
    const { id, app, uses, onPanel, asked } = question;
    return { id, app, uses, onPanel, asked };
  };
  /** Tells both windows of the question, or that there is none. */
  const tellQuestion = () => {
    emit("template-question", questionNow());
    emit("settings-changed", null);
  };
  /** Leaves the question of whether to change to the template `key`, in place of any other. */
  const ask = (key: string) => {
    const uses = applications.saved.find(({ program }) => program === applications.inUse)?.template;
    questions += 1;
    question = {
      id: questions,
      app: templates.app ?? "",
      uses: uses === undefined ? (templates.active?.label ?? "") : labelOf(uses),
      onPanel: templates.active?.label ?? "",
      asked: labelOf(key),
      key,
    };
  };
  /** Takes the question away, if there is one, and says so. */
  const dropQuestion = () => {
    if (question === null) return;
    question = null;
    tellQuestion();
  };

  /** Answers the question `id`: with `change`, what it asks for stays until the program in use closes. */
  const answerQuestion = (id: number, change: boolean) => {
    if (question === null || question.id !== id) return;
    const { key } = question;
    question = null;
    if (change) {
      applications = { ...applications, kept: { ...applications.kept, [applications.inUse ?? ""]: key } };
      const own = ownNow();
      const waiting = hasNoChoice || own?.key === key ? null : own;
      templates = { ...templates, active: { key, label: labelOf(key) }, waiting };
      putTemplate(entryOf(key)?.data ?? data);
      emit("panel-changed", null);
    }
    tellQuestion();
  };

  /**
   * Puts the template `key` of the list on the panel, as the user's choice, asks whether to while
   * an application has its own there, or throws why not, as Rust says it.
   */
  const pickTemplate = (key: string) => {
    if (state.locked) throw reason("The panel is locked: unlock it to change its template");
    const label = labelOf(key);
    const picked = entryOf(key);
    if (picked === undefined) throw reason(`\`${label}\` is no longer in its folder`);
    if (picked.refuse !== undefined) {
      // One with an original is said in Spanish, and the original has only what is wrong.
      const { message, original } = reason(picked.refuse);
      const refused = original === null ? "did not load" : "no se cargó";
      throw { message: `\`${label}\` ${refused}: ${message}`, original };
    }
    if (displaySettings.onScreen && (templates.app ?? null) !== null) {
      if (key === templates.active?.key) return dropQuestion();
      ask(key);
      return tellQuestion();
    }
    // Whatever was asked was about another one.
    dropQuestion();
    hasNoChoice = false;
    templates = { ...templates, active: { key, label }, app: null, waiting: null };
    putTemplate(picked.data ?? data);
    emit("panel-changed", null);
  };

  /** The applications with a template, as `list_applications` answers them: none when their file cannot be read. */
  const applicationsNow = (): Applications => ({
    supported: applications.supported,
    error: applications.error,
    applications: (applications.error === null ? applications.saved : []).map(({ program, name, template }) => {
      const entry = entryOf(template);
      const label = labelOf(template);
      const why = entry === undefined ? `\`${label}\` is no longer in its folder` : entry.refuse;
      const problem = why === undefined ? null : reason(why);
      return { program, name, template: named({ key: template, label }), problem };
    }),
  });

  /** Whether the template the user chose was deleted, and no other has been chosen: Rust's `last_template` is none. */
  let hasNoChoice = false;
  /** The template that comes back once no application has its own on the panel: the user's, or `Night Shift`. */
  const ownNow = (): NamedTemplate | null => {
    if (!hasNoChoice) return templates.waiting ?? templates.active;
    const desktop = entryOf("builtin:desktop/");
    return desktop === undefined ? null : { key: desktop.key, label: labelOf(desktop.key) };
  };
  /** Whether the lock keeps another template on the panel than the one that rules. */
  let behind = false;
  /**
   * Leaves on the panel the template of the program in use, if it has one that loads, and otherwise
   * the user's own, which waits meanwhile, as Rust's `settle`: the same one stays as it is. With
   * the lock on it waits for the lock to go off. Off this computer nothing changes it, but the one
   * there `isGone`: then it is the user's own, whatever is in use.
   */
  const settle = (isGone = false) => {
    behind = state.locked;
    const isOn = displaySettings.onScreen;
    if (behind || (!isOn && !isGone)) return;
    const own = ownNow();
    const inUse = applications.saved.find(({ program }) => isOn && program === applications.inUse);
    const wanted = inUse && (applications.kept?.[inUse.program] ?? inUse.template);
    const entry = wanted === undefined ? undefined : entryOf(wanted);
    const rules = inUse !== undefined && entry !== undefined && entry.refuse === undefined;
    const active = rules ? { key: entry.key, label: labelOf(entry.key) } : own;
    const changes = active?.key !== templates.active?.key;
    templates = {
      ...templates,
      active,
      app: rules ? inUse.name : null,
      waiting: hasNoChoice || active?.key === own?.key ? null : own,
    };
    if (!changes) return;
    putTemplate((active && entryOf(active.key)?.data) ?? setup.data);
    emit("panel-changed", null);
  };

  /** Saves the list of applications as `change` leaves it and answers with it, or throws why not with nothing changed. */
  const saveApplications = (change: (saved: FakeApplication[]) => FakeApplication[]): Applications => {
    const why = applications.error ?? applications.refuse;
    if (why !== undefined) throw reason(why);
    const ofInUse = () => applications.saved.find(({ program }) => program === applications.inUse)?.template;
    const before = ofInUse();
    applications = { ...applications, saved: change(applications.saved) };
    if (ofInUse() !== before) {
      const { [applications.inUse ?? ""]: _, ...kept } = applications.kept ?? {};
      applications = { ...applications, kept };
      dropQuestion();
    }
    settle();
    emit("settings-changed", null);
    return applicationsNow();
  };

  /** What the lock going on or off brings: off, the template that rules now; and the settings are told. */
  const lockTurned = () => {
    if (!state.locked && behind) settle();
    emit("settings-changed", null);
  };

  let language = setup.language;
  /** The widgets there are, in the language Plinth speaks now, and whether each is on. */
  const cardsNow = (): WidgetCardDto[] => {
    const cards = setup.widgets.cards[language.chosen ?? language.system] ?? setup.widgets.cards.en;
    const off = pluginsNow().filter(({ on }) => !on);
    return cards.map((card) => ({ ...card, on: card.on && !off.some(({ id }) => id === card.id) }));
  };
  /** Another language chosen, or the one of the system with null, announced as Rust does. */
  const chooseLanguage = (tag: string | null): LanguageSettings => {
    if (tag !== null && !language.offered.some((one) => one.tag === tag)) throw reason(`Plinth does not speak \`${tag}\``);
    language = { ...language, chosen: tag };
    emit("language-changed", tag ?? language.system);
    emit("panel-changed", "language");
    emit("settings-changed", null);
    return language;
  };

  if (setup.asked !== undefined) ask(setup.asked);

  /** What is kept of Performance Meter, and what the panel has, which is another while a button is held down. */
  let keptPlugin = { mine: setup.plugins.mine ?? {}, off: setup.plugins.off ?? false, stopped: setup.plugins.stopped ?? null, untold: setup.plugins.untold ?? false };
  let shownPlugin = keptPlugin;
  let unreadPlugins = setup.plugins.unread;
  /** The numbers as Rust's `resolve` leaves them, in the language of now. */
  const pluginsNow = (): PluginDto[] => {
    const tag = language.chosen ?? language.system;
    const card = setup.plugins.asItComes[tag];
    const key = templates.active?.key;
    const ofTemplate = (key !== undefined && setup.plugins.templates?.[key]) || {};
    const { mine, off, stopped } = shownPlugin;
    const settings = card.settings.map((one) => {
      const said = (by: Record<string, number>) => {
        const n = by[one.id];
        return n !== undefined && n >= (one.min ?? n) && n <= (one.max ?? n) ? n : undefined;
      };
      const back = said(ofTemplate) ?? one.back;
      const own = said(mine);
      const from = own !== undefined ? ("user" as const) : said(ofTemplate) !== undefined ? ("template" as const) : ("builtIn" as const);
      const fromTitle = from === "template" && key !== undefined ? labelOf(key) : null;
      return { ...one, value: own ?? back, back, from, fromTitle, moved: false };
    });
    for (const low of settings) {
      const high = settings.find(({ id }) => id === low.below);
      if (high === undefined || low.value < high.value) continue;
      const isHigh = low.from === "user" && high.from !== "user";
      const moves = isHigh ? high : low;
      moves.value = isHigh ? Number(low.value) + 1 : Number(high.value) - 1;
      moves.moved = true;
    }
    const why = stopped === null ? null : setup.plugins.says[tag][stopped];
    const unread = unreadPlugins === undefined ? {} : { unread: unreadPlugins };
    return [{ ...card, on: !off && stopped === null, stopped: why, ...unread, settings, usedBy: setup.plugins.usedBy ?? [] }];
  };
  /** Changes what was chosen of it, and keeps it unless it is only held. */
  const changePlugin = (next: typeof keptPlugin, keep = true): PluginDto[] => {
    const fails = keep && setup.plugins.fail !== undefined;
    if (keep && !fails) [keptPlugin, unreadPlugins] = [next, undefined];
    shownPlugin = fails ? keptPlugin : next;
    emit("panel-readings", null);
    if (fails) throw reason(setup.plugins.fail ?? "");
    return pluginsNow();
  };

  /** The answers kept, each to be let go, by the command they are of: only of those a test holds. */
  const held = new Map<string, (() => void)[]>(setup.hold.map((cmd) => [cmd, []]));
  /** Waits, when the answers of `cmd` are held, until this one is let go. */
  const whileHeld = (cmd: string) =>
    new Promise<void>((letGo) => {
      const waiting = held.get(cmd);
      if (waiting === undefined) letGo();
      else waiting.push(letGo);
    });

  const internals = {
    transformCallback(callback: (payload: unknown) => void) {
      const id = nextId++;
      callbacks.set(id, callback);
      return id;
    },
    unregisterCallback(id: number) {
      callbacks.delete(id);
    },
    async invoke(cmd: string, args: Record<string, unknown> = {}) {
      calls.push({ cmd, args });
      switch (cmd) {
        case "render_state":
          return view();
        case "startup_errors":
          return setup.startupErrors.splice(0);
        case "template_images":
          return Object.fromEntries(
            Object.entries(data.images).filter(([id]) => state.movingPictures === "balanced" || !id.endsWith("-balanced")),
          );
        case "widget_looks":
          return data.looks;
        case "navigate": {
          const intent = args.intent as NavIntent;
          switch (intent.kind) {
            case "nextPage":
              return view(swipe(() => turnPage(1)));
            case "prevPage":
              return view(swipe(() => turnPage(-1)));
            case "openFolder":
              return view(swipe(() => openFolder(intent.folder)));
            case "back":
              return view(swipe(closeTop));
            case "home":
              return view(swipe(goHome));
            default:
              throw new Error(`the fake does not support ${intent.kind}`);
          }
        }
        case "press": {
          // Whether a finger made it (`args.touch`) changes nothing in the answer.
          // A press seen on a view that has gone changes nothing, as Rust checks it first.
          if (args.viewKey !== key()) return view();
          if (setup.failPress && args.componentId === setup.failPress.componentId) {
            throw setup.failPress.error;
          }
          // Only what is on screen can be pressed: the page shown and the sidebar.
          const onPage = deck().pages[deck().page]?.components ?? [];
          const pressed = [...onPage, ...data.sidebar].find((c) => c.id === args.componentId);
          // A button with no tap has no gesture: Rust refuses every press on it.
          if (pressed?.actionKind === "none") return view();
          // The pointer going down on a button that repeats starts it, or starts it over, through
          // the lock as keys go; Rust sends its keys until `release_press`. Any other button has
          // nothing for it, and Rust refuses it.
          if (args.gesture === "down") {
            if (pressed?.repeats === true && lockAllows(pressed)) {
              state.repeating.set(pressed.id, data.repeats[pressed.id] ?? 0);
            }
            return view();
          }
          // A button that holds its key lets it go with any gesture, through the lock too.
          if (pressed && state.held.has(pressed.id)) {
            state.held.delete(pressed.id);
            return view();
          }
          // So does a button whose loop runs: it stops.
          if (pressed && state.looping.has(pressed.id)) {
            state.looping.delete(pressed.id);
            return view();
          }
          // Any other gesture stops a repeat that runs.
          if (pressed && state.repeating.has(pressed.id)) {
            state.repeating.delete(pressed.id);
            return view();
          }
          // A gesture other than the tap (`args.gesture`) answers the view unchanged: Rust refuses
          // one the button lacks, and the view does not say what a long press or a double tap does.
          if (args.gesture !== undefined) return view();
          // A button the lock stops sends nothing and changes nothing, as Rust checks it before
          // anything is sent.
          if (pressed && !lockAllows(pressed)) return view();
          // A hold puts its key down and leaves it there: no `after_press`.
          if (pressed?.actionKind === "hold") {
            state.held.add(pressed.id);
            return view();
          }
          // A loop starts, and runs in Rust's background: no `after_press`.
          const every = pressed === undefined ? undefined : data.loops[pressed.id];
          if (pressed && every !== undefined) {
            state.looping.set(pressed.id, every);
            return view();
          }
          // A tap on a button that repeats sends its keys once: no `after_press`.
          if (pressed?.repeats === true) return view();
          // A key of the page sent (a game, keys or steps button): then its folder's
          // `after_press`, never for the sidebar's.
          if (pressed && pressed.actionKind !== "app") {
            return view(onPage.includes(pressed) ? afterPress() : "none");
          }
          switch (pressed?.appAction) {
            case "toggle_lock":
              state.locked = !state.locked;
              // The lock going on lets every held key go.
              if (state.locked) {
                state.held.clear();
                state.looping.clear();
                state.repeating.clear();
              }
              lockTurned();
              break;
            case "switch_sidebar":
              state.sidebarSide = state.sidebarSide === "left" ? "right" : "left";
              break;
            case "toggle_mouse_guard":
              state.mouseGuard = !state.mouseGuard;
              break;
            case "next_page":
              return view(turnPage(1));
            case "prev_page":
              return view(turnPage(-1));
            case "open_folder":
              return view(openFolder(data.opens[pressed.id]));
            case "back":
              return view(closeTop());
            case "home":
              return view(goHome());
            case "go_to_page":
              // The view does not say which page the button goes to.
              throw new Error("the fake cannot press go_to_page");
            case "quit":
              // Without the answer to the question Rust closes nothing, and says nothing of it.
              if (args.confirmed === true) quits.push(pressed.id);
              break;
            case "launch":
              // Rust answers the view unchanged and opens the launcher once the panel is let go.
              launched.push(data.launches[pressed.id] ?? "");
              break;
          }
          return view();
        }
        case "release_press":
          // Only a repeat stops: a hold or a loop waits for a gesture.
          state.repeating.delete(args.componentId as string);
          return view();
        case "touch_ended":
          // Rust would put the mouse pointer back: there is none to move here. Every repeat
          // stops, and the UI is told if one ran.
          if (state.repeating.size > 0) {
            state.repeating.clear();
            emit("panel-changed", null);
          }
          return null;
        case "list_displays":
          return displays;
        case "display_settings":
          await whileHeld(cmd);
          if (setup.failSettings) throw "the settings could not be read";
          return settingsNow();
        case "set_display_settings": {
          refuseIfTold();
          const { monitor, fullScreen } = args as Pick<DisplaySettings, "monitor" | "fullScreen">;
          displaySettings = { ...displaySettings, monitor, fullScreen };
          placedByChange = undefined;
          return changed();
        }
        case "set_key_size": {
          const keySize = (args as { keySize: KeySize }).keySize;
          displaySettings = { ...displaySettings, keySize };
          return changed();
        }
        case "set_layout":
          displaySettings = { ...displaySettings, layout: (args as { layout: LayoutMode }).layout };
          return changed();
        case "set_motion":
          state.motion = (args as { motion: MotionMode }).motion;
          displaySettings = { ...displaySettings, motion: state.motion };
          return changed();
        case "set_moving_pictures": {
          // Tauri refuses the call without its argument, and Rust a name it does not know.
          const { movingPictures } = args as { movingPictures?: MovingPictures };
          if (movingPictures === undefined) {
            throw "invalid args `movingPictures` for command `set_moving_pictures`: command set_moving_pictures missing required key movingPictures";
          }
          if (!["quality", "balanced", "performance"].includes(movingPictures)) {
            throw `unknown moving pictures \`${movingPictures}\``;
          }
          const isNew = movingPictures !== state.movingPictures;
          state.movingPictures = movingPictures;
          // The template is the same: only the view is asked for again, and the images if there are slowed ones now.
          emit("panel-readings", null);
          if (isNew && movingPictures === "balanced" && Object.keys(data.images).some((id) => id.endsWith("-balanced"))) {
            emit("panel-changed", null);
          }
          return settingsNow();
        }
        case "set_keep_mouse_off":
          state.mouseGuard = (args as { on: boolean }).on;
          return changed();
        case "set_keep_windows_off":
          keepWindowsOff = (args as { on: boolean }).on;
          return changed();
        case "set_panel_on_screen":
          displaySettings = { ...displaySettings, onScreen: (args as { on: boolean }).on };
          if (displaySettings.onScreen) settle();
          else if (state.locked) {
            // Nothing in sight would unlock it.
            state.locked = false;
            emit("settings-changed", null);
          }
          return changed();
        case "set_sidebar_side":
          state.sidebarSide = (args as { side: SidebarSide }).side;
          return changed();
        case "language_settings":
          await whileHeld(cmd);
          return language;
        case "set_language":
          return chooseLanguage((args as { tag: string | null }).tag);
        case "fit_settings_window":
          // Rust would make the window larger: a page has none to change, but that of `giveWindow` in `windowSize.ts`.
          (window as unknown as { plinthFitWindow?: (size: unknown) => void }).plinthFitWindow?.(args);
          return null;
        case "template_checks":
          await whileHeld(cmd);
          return { contrast: data.contrast, languages: data.languages, widgets: data.widgetChecks };
        case "default_theme":
          return setup.defaultTheme;
        case "list_templates": {
          const saved = applications.error === null ? applications.saved : [];
          const choices = (entries: TemplateEntry[]) =>
            entries.map(
              ({ key, label, game, refuse }): TemplateChoice => ({
                key,
                label,
                game: game ?? "",
                applications: saved.filter(({ template }) => template === key).map(({ name }) => name),
                problem: refuse === undefined ? null : reason(refuse),
              }),
            );
          const list: TemplateList = {
            active: templates.active && named(templates.active),
            app: templates.app ?? null,
            waiting: templates.waiting && named(templates.waiting),
            locked: state.locked,
            panelOff: !displaySettings.onScreen,
            question: question && named({ key: question.key, label: question.asked }),
            builtin: choices(templates.builtin),
            user: choices(templates.user),
            embedded: templates.embedded,
          };
          // Held, it still says what there was when it was asked for.
          await whileHeld(cmd);
          return list;
        }
        case "set_template":
          // Held, nothing has changed yet: Rust reads and checks the template first.
          await whileHeld(cmd);
          pickTemplate(args.key as string);
          return null;
        case "duplicate_template": {
          const key = args.key as string;
          const original = entryOf(key);
          if (original === undefined) throw reason(`\`${labelOf(key)}\` is no longer in its folder`);
          await whileHeld(cmd);
          // Its title and its folder, with the first number that is free.
          const base = labelOf(key).replace(/\/$/, "");
          let name = base;
          for (let number = 2; isTaken(name, true); number += 1) name = `${base} ${number}`;
          const copy = { ...original, key: `${name}/`, label: original.label.replace(labelOf(key), name) };
          templates = { ...templates, user: [...templates.user, copy] };
          emit("settings-changed", null);
          return copy.key;
        }
        case "create_template": {
          const { title: asked, game, from } = args as { title: string; game: string; from: string | null };
          const base = asked.trim();
          if (base === "") throw reason("The title is empty.");
          if ([...base].length > 40) throw reason("The title is longer than 40 characters.");
          const original = from === null ? undefined : entryOf(from);
          if (from !== null && original === undefined) throw reason(`\`${labelOf(from)}\` is no longer in its folder`);
          // The one on the panel is opened first: what the section opens for it is its own, and not of the new one.
          editorNow();
          let title = base;
          for (let number = 2; isTaken(title, true); number += 1) title = `${base} ${number}`;
          const key = `${title}/`;
          const made: TemplateEntry = {
            ...original,
            key,
            label: original?.refuse === undefined ? title : `${title} (invalid)`,
            // Of another, its own unless one was written.
            game: game === "" ? original?.game : game,
            editor: { template: original === undefined ? setup.blank : original.editor?.template },
          };
          templates = { ...templates, user: [...templates.user, made] };
          emit("settings-changed", null);
          // Then it is picked, as from the list: not being put there undoes nothing.
          const answer = (put: FakeCreated["put"], why: Reason | null = null): FakeCreated => ({ key, title, put, why });
          if (state.locked) return answer("locked");
          try {
            pickTemplate(key);
          } catch (why) {
            return answer("refused", why as Reason);
          }
          return answer(templates.active?.key === key ? "put" : "asked");
        }
        case "rename_template": {
          const { key, title: asked, game } = args as { key: string; title: string | null; game: string | null };
          const label = labelOf(key);
          // What is null was not touched.
          const title = asked ?? label;
          if (key.startsWith("builtin:")) {
            throw reason(`\`${label}\` comes with Plinth, so it does not change: duplicate it and change the copy.`);
          }
          if (entryOf(key) === undefined) throw reason(`\`${label}\` is no longer in its folder`);
          if (asked !== null && title.trim() === "") throw reason("The title is empty.");
          if (asked !== null && [...title].length > 40) throw reason("The title is longer than 40 characters.");
          if (asked !== null && isTaken(title, false, key)) throw reason(`Another of your templates is already called \`${title}\`.`);
          const called = <T extends NamedTemplate>(one: T): T =>
            one.key === key ? { ...one, label: one.label.replace(label, () => title) } : one;
          templates = {
            ...templates,
            active: templates.active && called(templates.active),
            waiting: templates.waiting && called(templates.waiting),
            user: templates.user.map((one) => (one.key === key ? { ...called(one), game: game ?? one.game } : one)),
          };
          // What was opened to edit it goes on from the file as it is now, under the same number.
          const opened = editors.get(key);
          if (opened !== undefined) editors.set(key, { ...opened, label: title });
          emit("settings-changed", null);
          return null;
        }
        case "delete_template": {
          const { key, forGood } = args as { key: string; forGood: boolean };
          const label = labelOf(key);
          if (entryOf(key) === undefined) throw reason(`\`${label}\` is no longer in its folder`);
          if (key.startsWith("builtin:")) {
            throw reason(`\`${label}\` comes with Plinth, so it does not change: duplicate it and change the copy.`);
          }
          if (state.locked && templates.active?.key === key) {
            throw reason(`\`${label}\` is on the panel, which is locked: unlock it to delete it.`);
          }
          // Held, the bin is busy with it, and it is still there.
          await whileHeld(cmd);
          if (!forGood) {
            if (setup.bin === "none") return { kind: "noBin" } satisfies FakeDeleted;
            if (setup.bin === "kept") return { kind: "kept" } satisfies FakeDeleted;
            if (setup.bin !== "works") throw reason(`\`${label}\` could not be deleted: ${setup.bin.fails}`);
          }
          // Once it is gone, nothing goes back to it.
          const having = applications.saved.filter(({ template }) => template === key);
          const uses = applications.saved.find(({ program }) => program === applications.inUse)?.template;
          const why = applications.error ?? applications.refuse;
          const isLeft = having.length > 0 && why !== undefined;
          const kept = Object.entries(applications.kept ?? {}).filter(([, template]) => template !== key);
          applications = {
            ...applications,
            saved: isLeft ? applications.saved : applications.saved.filter(({ template }) => template !== key),
            kept: Object.fromEntries(kept),
          };
          const wasShown = templates.active?.key === key;
          if (question !== null && (question.key === key || uses === key || wasShown)) question = null;
          if (ownNow()?.key === key) {
            hasNoChoice = true;
            templates = { ...templates, waiting: null };
          }
          templates = { ...templates, user: templates.user.filter((one) => one.key !== key) };
          editors.delete(key);
          if (wasShown) {
            // A lock that came on meanwhile does not keep one that is not there.
            state.locked = false;
            settle(true);
          }
          emit("template-question", questionNow());
          emit("settings-changed", null);
          const still = isLeft ? { applications: having.map(({ name }) => name), reason: reason(why) } : null;
          return { kind: "done", still } satisfies FakeDeleted;
        }
        case "reload_library":
          // The menu of the tray is made again, and the window is told, whatever was read.
          emit("settings-changed", null);
          return null;
        case "import_profile":
        case "open_library_folder":
          // The dialog, and the folder, are windows of the system.
          return null;
        case "template_question":
          return questionNow();
        case "answer_template_question":
          answerQuestion(args.id as number, args.change as boolean);
          return null;
        case "list_applications": {
          const list = applicationsNow();
          // Held, it still says what there was when it was asked for.
          await whileHeld(cmd);
          return list;
        }
        case "open_applications": {
          const { open, saved } = applications;
          const others = open.filter(({ program }) => !saved.some((one) => one.program === program));
          await whileHeld(cmd);
          return others;
        }
        case "choose_application_file": {
          await whileHeld(cmd);
          const { file, saved } = applications;
          const known = saved.find(({ program }) => program === file?.program);
          if (known !== undefined) throw reason(`\`${known.name}\` is already in the list`);
          return file;
        }
        case "set_application": {
          // Held, nothing has changed yet, as with `set_template`.
          await whileHeld(cmd);
          const { program, name, template } = args as FakeApplication;
          if (entryOf(template) === undefined) throw reason(`\`${labelOf(template)}\` is no longer in its folder`);
          // One already there keeps its name and its place.
          return saveApplications((saved) =>
            saved.some((one) => one.program === program)
              ? saved.map((one) => (one.program === program ? { ...one, template } : one))
              : [...saved, { program, name, template }],
          );
        }
        case "remove_application":
          await whileHeld(cmd);
          return saveApplications((saved) => saved.filter(({ program }) => program !== args.program));
        case "list_plugins": {
          const list = pluginsNow();
          await whileHeld(cmd);
          return list;
        }
        case "take_plugin_stops": {
          const stops = keptPlugin.untold ? pluginsNow().map(({ name, stopped }) => ({ name, reason: stopped })) : [];
          keptPlugin = { ...keptPlugin, untold: false };
          return stops;
        }
        case "set_plugin_on": {
          const list = changePlugin({ ...keptPlugin, off: !(args as { on: boolean }).on, stopped: null, untold: false });
          await whileHeld(cmd);
          return list;
        }
        case "set_plugin_setting": {
          const { id, setting, value, keep } = args as { id: string; setting: string; value: number | null; keep: boolean };
          const its = pluginsNow().find((one) => one.id === id)?.settings.find((one) => one.id === setting);
          const isTaken = value === null || (Number.isInteger(value) && value >= (its?.min ?? value) && value <= (its?.max ?? value));
          if (its === undefined || !isTaken) throw reason(`\`${setting}\` cannot be ${value}`);
          const { [setting]: _, ...rest } = keptPlugin.mine;
          // Held, the answer is of when it was asked for.
          const list = changePlugin({ ...keptPlugin, mine: value === null ? rest : { ...rest, [setting]: value } }, keep);
          await whileHeld(cmd);
          return list;
        }
        case "copy_name":
          return args.key === "builtin:editor.yaml" ? "editor 2" : null;
        case "open_editor":
          await whileHeld(cmd);
          if (editorChanged === "said") editorChanged = "no";
          return saidOf({ ...structuredClone(editorNow()), widgets: cardsNow() });
        case "still_pictures":
        case "slowed_pictures": {
          const { key, revision, pictures } = args as { key: string | null; revision: number; pictures: string[] };
          await whileHeld(cmd);
          const opened = editors.get(key);
          if (opened?.revision !== revision) throw "the template was opened again";
          const which = cmd === "still_pictures" ? "still" : "balanced";
          const copy = (name: string): string | undefined => {
            const its: FakeCopies | undefined = name.startsWith("new:") ? picked[Number(name.slice("new:".length)) - 1] : (opened.images[name] as FakeCopies | undefined);
            return its?.[which];
          };
          return Object.fromEntries(pictures.flatMap((name) => (copy(name) === undefined ? [] : [[name, copy(name)]])));
        }
        case "key_labels":
          return setup.keyLabels;
        case "find_icons": {
          const { query, from } = args as { query: string; from: number };
          iconsAsked += 1;
          const fails = setup.icons.fail.includes(iconsAsked);
          await whileHeld(cmd);
          if (fails) throw new Error("the icons cannot be read");
          const wanted = query.trim().toLowerCase().replace(/\s+/g, "-");
          const bare = (name: string) => name.split(/[:/]/).at(-1) ?? "";
          const starts = setup.icons.names.filter((name) => bare(name).startsWith(wanted));
          const has = setup.icons.names.filter((name) => bare(name).includes(wanted) && !starts.includes(name));
          const all = [...starts, ...has];
          const icons = all.slice(from, from + setup.icons.batch).map((name) => ({ name, uri: drawingOf(name) }));
          return { total: all.length, icons } satisfies FoundIcons;
        }
        case "look_edit": {
          const { key, base: from, draft } = structuredClone(args) as { key: string | null; base: number; draft: EditTemplate };
          looksAsked += 1;
          const fails = setup.looks.fail.includes(looksAsked);
          await whileHeld(cmd);
          if (fails) throw "the colours could not be read";
          if (editors.get(key)?.bases.includes(from) !== true) throw setup.originalGone;
          const { themes, ownValues, badly } = setup.looks;
          const themeName = draft.theme.base ?? "default";
          const base = themes[themeName];
          if (base === undefined) throw new Error(`there is no theme \`${themeName}\``);
          const theme = { ...base, vars: { ...base.vars, ...(draft.theme.own > 0 && withOwn.has(from) && ownValues) } };
          const panelImage = draft.panelBackground !== null;
          const property = (token: string) => `--plinth-${token.replaceAll(".", "-")}`;
          const tokens = [
            "color.button.background.rest",
            "color.button.text.rest",
            "color.button.border",
            "color.button.background.pressed",
            "color.button.icon.rest",
            "color.button.halo.rest",
            "color.button.shadow",
            "color.button.chip.background.rest",
          ].map(property);
          /** `style` as it is read: its icon follows its text, over that of what is under it too. */
          const followed = (style: Record<string, string>): Record<string, string> => {
            const text = style["color.button.text.rest"];
            return { ...(text !== undefined && { "color.button.icon.rest": text }), ...style };
          };
          /** The eight colours of a button with `tone` and `style`, over the red if it `quits`. */
          const varsOf = (tone: string | null, style: Record<string, string>, quits = false): Record<string, string> => {
            const own = Object.entries(style);
            const all: Record<string, string> = {
              ...theme.vars,
              ...(quits && theme.quit),
              ...(tone !== null && theme.tones[tone]),
              ...Object.fromEntries(own.map(([token, colour]) => [property(token), colour])),
            };
            return Object.fromEntries(tokens.map((token) => [token, all[token]]));
          };
          const buttons = draft.buttons.flatMap((button) => {
            const isOverImage = panelImage && button.place.kind === "sidebar";
            const quits = button.tap?.kind === "app" && button.tap.action === "app.quit";
            const toggles = button.tap?.kind === "app" && ["app.toggle_lock", "app.toggle_mouse_guard"].includes(button.tap.action);
            const values = button.faces.map(({ value }) => value);
            // The lock and the mouse have how they are while they are on before it is written: as the first state.
            // Nor has one with a widget, which has no states.
            const isBare = toggles && button.faces.length === 0 && button.widget == null;
            const isOn = (face: number | null): boolean =>
              toggles && (face === null ? values.includes("off") && !values.includes("on") : isBare || values[face] === "on");
            /** `vars` as they are painted on what is on, by the names of rest. */
            const onVars = (tone: string | null, style: Record<string, string>): Record<string, string> => {
              const at = (name: string) => name.replace(/-(rest|pressed)$/, "-toggled");
              const own = { ...(tone !== null && theme.tones[tone]), ...Object.fromEntries(Object.entries(style).map(([token, colour]) => [property(token), colour])) };
              const pressed = property("color.button.background.pressed");
              return Object.fromEntries(
                tokens.map((token) => {
                  // The border and the shadow have no other one. The rest is of the theme until a state is written.
                  const isOwn = (button.shows || at(token) === token) && token !== pressed;
                  const rest = token === pressed && button.shows ? own[property("color.button.background.rest")] : undefined;
                  return [token, (isOwn ? own[token] : rest) ?? theme.vars[at(token)]];
                }),
              );
            };
            const lookIn = (face: number | null) => {
              const over = face === null || isBare ? null : button.faces[face];
              const { look } = button;
              const tone = over?.look.tone ?? look.tone;
              const style = { ...followed(look.style), ...(over && followed(over.look.style)) };
              return {
                label: over?.label ?? button.label,
                sublabel: over?.look.sublabel ?? look.sublabel,
                icon: over?.look.icon ?? look.icon,
                image: over?.look.image ?? look.image,
                vars: isOn(face) ? onVars(tone, style) : varsOf(tone, style, quits),
              };
            };
            /** Whether nobody would tell that it is on, as Rust's `seem_the_same`. */
            const isSame = (face: number | null): boolean => {
              if (!isOn(face)) return false;
              const [off, on] = [lookIn(values.includes("off") ? values.indexOf("off") : null), lookIn(face)];
              if (off.image === null || on.image === null) return false;
              const { hideLabel } = button.look;
              const seen = ["border", "shadow", "halo.rest"];
              if (!hideLabel) seen.push("text.rest", ...(off.icon === null ? ["background.rest"] : []));
              if (off.icon?.kind === "named") seen.push("icon.rest");
              if (off.icon !== null) seen.push("chip.background.rest");
              const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
              return (
                same([off.image, off.icon], [on.image, on.icon]) &&
                (hideLabel || same([off.label, off.sublabel], [on.label, on.sublabel])) &&
                seen.map((part) => property(`color.button.${part}`)).every((name) => off.vars[name] === on.vars[name])
              );
            };
            return [null, ...(isBare ? [0] : button.faces.keys())].map((face) => {
              const over = face === null || isBare ? null : button.faces[face].look;
              const style = { ...followed(button.look.style), ...(over && followed(over.style)) };
              const bad = badly.filter(
                (one) =>
                  one.id === button.id &&
                  (one.face === undefined || one.face === face) &&
                  (one.theme === undefined || one.theme === themeName) &&
                  Object.entries(one.style ?? {}).every(([token, colour]) => style[token] === colour),
              );
              const tone = over?.tone ?? button.look.tone;
              const vars = isOn(face) ? onVars(tone, style) : varsOf(tone, style, quits);
              // As Rust: with something of its own, its border, or a background that lets things through.
              const own: Record<string, string> = {
                ...(quits && theme.quit),
                ...(tone !== null && theme.tones[tone]),
                ...Object.fromEntries(Object.entries(style).map(([token, colour]) => [property(token), colour])),
              };
              const grounds = ["color.button.background.rest", "color.button.background.pressed"].map(property);
              const isClear = grounds.some((name) => vars[name].length === 9 && !vars[name].endsWith("ff"));
              const needsTheGround = Object.keys(own).length > 0 && (property("color.button.border") in own || isClear);
              const failures = bad.flatMap(({ failures }) => failures);
              return {
                button: button.id,
                face,
                vars,
                // Over a picture neither its border nor what goes on a background that is not whole is measured.
                failures: isOverImage && isClear ? [] : failures.filter(({ foreground }) => !isOverImage || foreground !== "color.button.border"),
                overImage: isOverImage && needsTheGround,
                sameWhenOn: isSame(face),
              };
            });
          });
          // What each widget shows in small: always the same readings, with the limits the panel has. Rust moves a colour
          // that is not told from its key, and the fake measures nothing.
          const limits = new Map(pluginsNow().flatMap(({ settings }) => settings.map(({ id, value }) => [id, Number(value)] as const)));
          /** What the draft writes for a look, as the panel is sent it: a colour, a time or the name of a picture. */
          const writtenIn = (widget: string, look: string): Record<string, string> => {
            const parts = Object.entries(draft.widgetLooks?.[widget]?.[look] ?? {});
            const raw = (value: PartValue) => (value.kind === "colour" ? value.colour : value.kind === "time" ? `${value.ms}ms` : nameOf(value.image));
            return Object.fromEntries(parts.map(([part, value]) => [part, raw(value)]));
          };
          const nameOf = (picture: Picture) => (picture.kind === "new" ? `new:${picture.id}` : picture.kind === "file" ? picture.path : picture.name);
          const shown = draft.buttons.flatMap(({ id, look, widget, tap }): [string, WidgetDto][] => {
            if (widget == null) return [];
            const hideValue = widget.hideValue;
            const looks = cardsNow().find((card) => card.id === widget.name)?.looks ?? [];
            const drawn = looks.find((one) => one.id === widget.look) ?? looks.at(0);
            if (drawn === undefined) return [[id, { look: "", shape: "square", beats: false, level: "ok", numbers: {}, parts: {}, value: null, hideValue }]];
            const isMemory = widget.params.measure === "memory";
            const quits = tap?.kind === "app" && tap.action === "app.quit";
            const own = varsOf(look.tone, followed(look.style), quits);
            const [icon, border] = ["color.button.icon.rest", "color.button.border"].map(property);
            const ofDrawing: Record<string, string> = {
              signal: own[icon],
              signal_alarm: theme.tones.danger[border],
              mark: theme.tones.danger[border],
              fill: own[icon],
              fill_warn: theme.tones.warning[icon],
              fill_alarm: theme.tones.danger[icon],
            };
            const parts = drawn.parts.flatMap((part): [string, string][] => {
              const written = writtenIn(widget.name, drawn.id)[part.id] ?? setup.widgets.moved[drawn.id]?.[part.id];
              if (part.kind === "time") return [[part.id, written ?? `${part.default}ms`]];
              return part.id in ofDrawing ? [[part.id, written ?? ofDrawing[part.id]]] : [];
            });
            const [fill, of] = isMemory ? [61, "memory"] : [46, "cpu"];
            const [warn, alarm] = [limits.get(`${of}_warn`) ?? 0, limits.get(`${of}_alarm`) ?? 0];
            const level = fill >= alarm ? ("alarm" as const) : fill >= warn ? ("warn" as const) : ("ok" as const);
            const mark = level === "warn" ? Math.max(1, Math.floor(warn / 10)) : 0;
            const numbers = { fill, points: Math.floor(fill / 10), mark, warn, alarm };
            const inGigabytes = isMemory && widget.params.unit === "gb";
            const value = { text: inGigabytes ? "19.5" : String(numbers.fill), unit: inGigabytes ? ("gb" as const) : ("percent" as const) };
            const its = { look: `${widget.name}/${drawn.id}`, shape: drawn.shape, beats: drawn.id === "radar", level };
            return [[id, { ...its, numbers, parts: Object.fromEntries(parts), value, hideValue }]];
          });
          // The alarm changes the key, and the warning only where the look is not a radar: it has the colours of that tone then,
          // and no picture but the one of the alarm.
          const keys = Object.fromEntries(
            shown.flatMap(([id, { look, level }]) => {
              const name = look.split("/")[1] ?? "";
              const { glass, glass_alarm: red } = writtenIn(look.split("/")[0], name);
              const tone = level === "alarm" ? "danger" : level === "warn" && name !== "radar" ? "warning" : null;
              if (tone !== null) return [[id, { image: (level === "alarm" && red) || null, vars: theme.tones[tone] }]];
              return glass === undefined ? [] : [[id, { image: glass, vars: {} }]];
            }),
          );
          // Every colour of the look of each one, those of the key too; over a picture nothing is measured.
          const colours = Object.fromEntries(
            shown.flatMap(([id, { look, parts }]) => {
              const [widget, name = ""] = look.split("/");
              const card = cardsNow().find((one) => one.id === widget)?.looks.find((one) => one.id === name);
              if (card === undefined) return [];
              const written = writtenIn(widget, name);
              const tokens: Record<string, string> = { key: "background.rest", text: "text.rest", border: "border" };
              const all = card.parts.flatMap(({ id: part, kind }) => {
                if (kind !== "colour") return [];
                const [of, level = ""] = part.split("_");
                const tone = theme.tones[level === "warn" ? "warning" : "danger"];
                return [[part, written[part] ?? parts[part] ?? setup.widgets.moved[name]?.[part] ?? tone[property(`color.button.${tokens[of]}`)]] as const];
              });
              // Rust looks at each level, and at what is behind the page too: here, only at the key as it is.
              const isMine = card.parts.some(({ id: part, kind }) => kind === "colour" && written[part] !== undefined && !/_(warn|alarm)$/.test(part));
              const isOver = isMine && (written.glass !== undefined || draft.buttons.find((one) => one.id === id)?.look.image != null);
              const failures = written.glass !== undefined ? [] : setup.widgets.bad.filter((one) => one.look === name && written[one.part] === one.colour);
              return [[id, { colours: Object.fromEntries(all), failures: failures.map(({ part, ratio, required }) => ({ part, ratio, required })), ...(isOver && { overImage: true }) }] as const];
            }),
          );
          const off = cardsNow().flatMap(({ id, on }) => (on ? [] : [id]));
          // Those of the tones go apart.
          const ofTheme = Object.entries(theme.vars).filter(
            ([name]) => name === "--plinth-font-label-size" || (name.startsWith("--plinth-color-") && !name.startsWith("--plinth-color-tone-")),
          );
          return {
            panel: Object.fromEntries(ofTheme),
            tones: Object.fromEntries(Object.keys(theme.tones).map((tone) => [tone, varsOf(tone, {})])),
            buttons,
            ...(shown.length > 0 && { widgets: Object.fromEntries(shown) }),
            ...(Object.keys(keys).length > 0 && { widgetKeys: keys }),
            ...(off.length > 0 && { widgetsOff: off }),
            ...(Object.keys(colours).length > 0 && { widgetColours: colours }),
            room: roomOf(draft),
          } satisfies LooksDto & { room: ReturnType<typeof roomOf> };
        }
        case "pick_picture": {
          await whileHeld(cmd);
          const pick = picks.shift() ?? null;
          if (pick === null) return null;
          if ("refuse" in pick) throw pick.refuse;
          const known = picked.findIndex(({ uri }) => uri === pick.uri);
          const id = known === -1 ? picked.push(pick) : known + 1;
          // One that is kept already is called as its file will be.
          const { name } = picked[id - 1];
          return { ...withoutCopies(pick), id, name, was: pick.was ?? null, weighed: pick.weighed ?? null } satisfies Picked;
        }
        case "check_edit": {
          await whileHeld(cmd);
          if (setup.editorSays.problem !== undefined) return setup.editorSays.problem;
          const { key, base, draft } = args as { key: string | null; base: number; draft: EditTemplate };
          // The template the draft is of, as Rust: the panel may show another by the time it is asked.
          const opened = editors.get(key);
          if (!opened?.bases.includes(base)) return setup.originalGone;
          const of = (reason: string, message: string, { id }: { id: string }): EditProblem => ({
            reason,
            message,
            original: null,
            button: id,
            face: null,
            gesture: null,
            step: null,
            place: null,
            folder: null,
          });
          // A page with nothing on it goes before anything else that is wrong.
          const isOn = (place: EditPlace) => draft.buttons.some((button) => isSamePlace(button.place, place));
          const empty = draft.pages.find(({ place }) => !isOn(place));
          if (empty?.place.kind === "page") {
            return {
              reason: "empty-page",
              message: `The page \`${empty.name ?? empty.place.page}\` would have no buttons.`,
              original: null,
              button: null,
              face: null,
              gesture: null,
              step: null,
              place: empty.place,
              folder: null,
            } satisfies EditProblem;
          }
          // And after it a folder that is new without a name, or that has lost it.
          const old = (id: string) => opened.template.folders.find((folder) => folder.id === id);
          const unnamed = draft.folders.find(({ id, name }) => name === null && old(id)?.name !== null);
          if (unnamed !== undefined) {
            const its = of("no-folder-name", "The folder needs a name.", unnamed);
            return { ...its, button: null, folder: unnamed.id } satisfies EditProblem;
          }
          const isNew = (id: string) => !opened.template.buttons.some((button) => button.id === id);
          for (const button of draft.buttons) {
            // A widget that had none goes on without it. Rust says so of any button, and the fake only of these.
            const was = [button.id, button.copyOf].map((id) => opened.template.buttons.find((one) => one.id === id)).find((one) => one !== undefined);
            const hadNone = was?.widget != null && was.label === button.label;
            if (button.label.trim() === "" && !hadNone) return of("no-name", "The button needs a name.", button);
            if (isNew(button.id) && button.tap === null && !button.shows) {
              return of("no-action", "Choose what the button does.", button);
            }
            const tapped = button.faces.findIndex(({ tap }) => tap !== null);
            const action = button.tap?.kind === "app" ? button.tap.action : "";
            if (tapped !== -1 && ["app.toggle_lock", "app.toggle_mouse_guard"].includes(action)) {
              const message = `\`${button.id}\` has a state with a tap of its own; its tap is always the same (state ${tapped + 1})`;
              return { ...of("template", message, button), face: tapped };
            }
          }
          const cut = setup.editorSays.without?.find(({ id }) => !draft.buttons.some((button) => button.id === id));
          if (cut !== undefined) return cut.problem;
          const lost = lostFolder(draft);
          if (lost === undefined) return null;
          return { ...of("no-way-in", `Nothing would open the folder \`${lost.name ?? lost.id}\`.`, lost), button: null } satisfies EditProblem;
        }
        case "save_edit": {
          await whileHeld(cmd);
          if (setup.editorSays.refuse !== undefined) throw setup.editorSays.refuse;
          const { key: from, base, draft: sent, asCopy, folder } = structuredClone(args) as {
            key: string | null;
            base: number;
            draft: EditTemplate;
            asCopy: boolean;
            folder?: string | null;
          };
          if (editorChanged !== "no" && !asCopy) {
            editorChanged = "said";
            throw setup.editorChangedSays;
          }
          editorChanged = "no";
          const before = editors.get(from);
          if (before === undefined) throw reason("nothing was opened");
          if (!before.bases.includes(base)) throw setup.originalGone;
          const isCopy = asCopy || !before.own;
          const pictures: Record<string, string> = {};
          const draft = withFiles(sent, (id, widget) => {
            const picture = picked[id - 1];
            if (picture === undefined) throw setup.originalGone;
            return (pictures[id] ??= widget === undefined ? `images/${picture.name}` : `widgets/${widget}/${picture.name}`);
          });
          // The colours of a widget are in a file of its own, as the pictures: a template of a single file has no place for them.
          const isOther = JSON.stringify(readAgain(draft, before.template).widgetLooks) !== JSON.stringify(readAgain(before.template, before.template).widgetLooks);
          const isNewFolder = !isCopy && from?.endsWith(".yaml") === true && (Object.keys(pictures).length > 0 || isOther);
          const folderName = folderNames[0];
          if (isNewFolder && folder !== folderName) {
            // Somebody takes the name while it is being asked, if there is another one.
            if (folderNames.length > 1) folderNames.shift();
            throw {
              message: `To have pictures or colours of a widget the template has to be a folder, \`${folderName}\`. Nothing was saved.`,
              original: null,
              changed: false,
              becomesFolder: folderName,
            } satisfies NotSaved;
          }
          const files = Object.entries(pictures).map(([id, path]) => {
            const { uri, still, balanced } = picked[Number(id) - 1];
            return [path, { uri, mask: false, still, balanced }];
          });
          const isShown = (templates.active?.key ?? null) === from;
          revisions += 1;
          // Those of the icons that were put, as Rust reads them again.
          const looks = draft.buttons.flatMap(({ look, faces }) => [look, ...faces.map((face) => face.look)]);
          const put = looks.flatMap(({ icon }) => (icon?.kind === "named" ? [icon.name] : []));
          const after: Editor = {
            ...before,
            images: {
              ...before.images,
              ...Object.fromEntries(put.map((name) => [name, { uri: drawingOf(name), mask: true }])),
              ...Object.fromEntries(files),
            },
            // A copy is a button like any other once it is written.
            template: readAgain(draft, before.template),
            revision: revisions,
            bases: [...before.bases, revisions],
            ...(isCopy && { own: true, copyName: null, key: "editor 2/", label: "editor 2" }),
            // It is called as before: one without a title is given the one it was seen with.
            ...(isNewFolder && { key: `${folderName}/`, label: before.label }),
          };
          editors.set(after.key, after);
          if (after.template.theme.own > 0) withOwn.add(revisions);
          const { key, label, revision } = after;
          if (isCopy) {
            const copy = { key: key ?? "", label };
            templates = { ...templates, user: [...templates.user, copy], ...(isShown && { active: copy }) };
            emit("settings-changed", null);
          }
          if (isNewFolder) {
            const made = { ...templates.user.find((one) => one.key === from), key: key ?? "", label };
            // The file is gone, unless it could not be.
            const others = templates.user.filter((one) => one.key !== from || (setup.editorSays.left ?? setup.editorSays.unchosen) !== undefined);
            templates = { ...templates, user: [...others, made], ...(isShown && { active: made }) };
            emit("settings-changed", null);
          }
          emit("panel-changed", null);
          if (isShown && state.locked && !canUnlock(draft)) {
            state.locked = false;
            lockTurned();
          }
          const still = isCopy || isNewFolder ? (setup.editorSays.still ?? null) : null;
          const notShown = isShown ? null : (setup.editorSays.notShown ?? null);
          const left = isNewFolder ? (setup.editorSays.left ?? null) : null;
          const unchosen = isNewFolder ? (setup.editorSays.unchosen ?? null) : null;
          return { key: key ?? "", label, revision, notShown, still, pictures, left, unchosen } satisfies Saved;
        }
        case "editor_unsaved":
          return null;
        case "close_settings": {
          const { then } = args as { then: AfterClose };
          if (then.kind === "template") pickTemplate(then.key);
          return null;
        }
        case "import_summary":
          return setup.importSummary;
        case "import_accept":
        case "import_save_report":
          return setup.importDone;
        case "import_cancel":
          return null;
        // The event id is the handler's callback id, as `mockIPC` does.
        case "plugin:event|listen": {
          const { event, handler, target } = args as { event: string; handler: number; target?: { label?: string } };
          listeners.set(handler, { event, window: target?.label ?? null });
          return handler;
        }
        case "plugin:event|unlisten":
          listeners.delete((args as { eventId: number }).eventId);
          return null;
        default:
          throw new Error(`unexpected command ${cmd}`);
      }
    },
  };

  w.__TAURI_INTERNALS__ = internals;
  // `unlisten` in @tauri-apps/api/event drops the callback here first.
  w.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
    unregisterListener(_event: string, id: number) {
      callbacks.delete(id);
    },
  };
  w.__plinthCalls = calls;
  w.__plinthLaunched = launched;
  w.__plinthQuits = quits;
  /** The key of the view the backend has on screen. */
  w.__plinthViewKey = () => key();
  /** A new template on the backend, a new generation on page 0 of the root and unlocked, announced like the tray does. */
  w.__plinthChangeTemplate = (next: TemplateData) => {
    putTemplate(next);
    emit("panel-changed", null);
  };
  /** The template `key` of the list picked in the tray, which says nothing with the lock on. */
  w.__plinthPickTemplate = (key: string) => {
    if (!state.locked) pickTemplate(key);
  };
  /** The program in front, once it counts: another one that rules takes the question away. */
  w.__plinthInUse = (program: string | null) => {
    const another = program !== applications.inUse;
    applications = { ...applications, inUse: program };
    settle();
    if (another) question = null;
    tellQuestion();
  };
  /** Another language, chosen in another window. */
  w.__plinthLanguage = (tag: string | null) => void chooseLanguage(tag);
  /** The lock as a press on the panel turns it. */
  w.__plinthLocked = (locked: boolean) => {
    state.locked = locked;
    lockTurned();
    emit("panel-changed", null);
  };
  /** The question that waits, answered on the panel. */
  w.__plinthAnswered = (change: boolean) => {
    if (question !== null) answerQuestion(question.id, change);
  };
  /** Other templates in the folders: nobody is told. */
  w.__plinthChangeTemplates = (next: Partial<FakeSetup["templates"]>) => {
    templates = { ...templates, ...next };
  };
  /** Other applications in the list, or open: nobody is told. */
  w.__plinthChangeApplications = (next: Partial<FakeApplications>) => {
    applications = { ...applications, ...next };
  };
  /** Keeps the answers of `cmd` from now on. */
  w.__plinthHoldAnswers = (cmd: string) => held.set(cmd, held.get(cmd) ?? []);
  /** How many answers of `cmd` were kept, those let go included. */
  w.__plinthHeldAnswers = (cmd: string) => held.get(cmd)?.length ?? 0;
  /** Lets the answer `index` of `cmd` go. */
  w.__plinthLetAnswerGo = (cmd: string, index: number) => held.get(cmd)?.[index]?.();
  /** New readings: each button of `labels` shows its label, announced as Rust's reading thread does. */
  w.__plinthReadings = (labels: Record<string, string>) => {
    for (const [id, label] of Object.entries(labels)) state.values.set(id, label);
    emit("panel-readings", null);
  };
  /** New answers of the widgets of `readings`, by the id of their button, announced as Rust's reading thread does. */
  w.__plinthWidgets = (readings: Record<string, FakeWidgetReading>) => {
    for (const [id, reading] of Object.entries(readings)) state.widgets.set(id, reading);
    emit("panel-readings", null);
  };
  /** Performance Meter stops by itself, and both windows are told. */
  w.__plinthPluginStopped = (why: FakeStop) => {
    keptPlugin = { ...keptPlugin, stopped: why, untold: true };
    shownPlugin = keptPlugin;
    emit("panel-readings", null);
    emit("plugin-stopped", null);
    emit("settings-changed", null);
  };
  /** A press on the panel that changed `patch` of the settings, announced as Rust does. */
  w.__plinthSettingsChanged = (patch: Partial<Pick<DisplaySettings, "keepMouseOff" | "sidebarSide">>) => {
    if (patch.keepMouseOff !== undefined) state.mouseGuard = patch.keepMouseOff;
    if (patch.sidebarSide !== undefined) state.sidebarSide = patch.sidebarSide;
    emit("settings-changed", null);
  };
  /** The window of the settings may have more room, as Rust tells it alone. */
  w.__plinthSettingsRoom = () => emit("settings-room", null, "settings");
  /** Other displays, with the panel at `placed` when given: announced as Rust does, whether the panel moved or not. */
  w.__plinthDisplaysChanged = (next: Display[], placed?: DisplaySettings["placed"]) => {
    displays = next;
    placedByChange = placed;
    emit("settings-changed", null);
  };
  /** What would lose the changes that are not saved, asked as Rust does. */
  w.__plinthCloseAsked = (then: AfterClose) => emit("settings-close-asked", then);
  /** A template picked in the tray that did not load: the backend keeps its own. */
  w.__plinthTemplateError = (error: unknown, to?: string) => emit("template-error", error, to);
}

/**
 * Switches the fake backend to the template of `next` (its pages, sidebar,
 * theme, images and effects; the defaults for what it leaves out) and fires
 * `panel-changed`, as picking a template in the tray does.
 */
export async function emitPanelChanged(page: Page, next: FakeOptions = {}): Promise<void> {
  await page.evaluate(
    (data) => (window as unknown as { __plinthChangeTemplate: (d: TemplateData) => void }).__plinthChangeTemplate(data),
    templateData(next),
  );
}

/**
 * Picks the template `key` of the list, as the tray does: on the panel, with `panel-changed` fired,
 * or asked about there while an application has its own.
 */
export async function emitTemplatePicked(page: Page, key: string): Promise<void> {
  await page.evaluate(
    (picked) => (window as unknown as { __plinthPickTemplate: (k: string) => void }).__plinthPickTemplate(picked),
    key,
  );
}

/**
 * Brings `program` to the front, or none that counts with null, for long enough: its template goes on
 * the panel, or the user's own, any question goes, and both windows are told.
 */
export async function emitInUse(page: Page, program: string | null): Promise<void> {
  await page.evaluate(
    (next) => (window as unknown as { __plinthInUse: (p: string | null) => void }).__plinthInUse(next),
    program,
  );
}

/** Turns the lock of the panel on or off, as a press on it does, seen from another window. */
export async function emitLocked(page: Page, locked: boolean): Promise<void> {
  await page.evaluate((on) => (window as unknown as { __plinthLocked: (l: boolean) => void }).__plinthLocked(on), locked);
}

/** Answers the question that waits as a finger on the panel does, seen from another window. */
export async function emitAnswered(page: Page, change: boolean): Promise<void> {
  await page.evaluate(
    (yes) => (window as unknown as { __plinthAnswered: (c: boolean) => void }).__plinthAnswered(yes),
    change,
  );
}

/** Changes what `list_templates` answers from now on, and fires nothing: a file copied to the folder tells nobody. */
export async function changeTemplates(page: Page, next: Partial<FakeTemplates>): Promise<void> {
  const { builtin, user, ...rest } = next;
  await page.evaluate(
    (templates) =>
      (
        window as unknown as { __plinthChangeTemplates: (t: Partial<FakeSetup["templates"]>) => void }
      ).__plinthChangeTemplates(templates),
    {
      ...rest,
      ...(builtin !== undefined && { builtin: templateEntries(builtin) }),
      ...(user !== undefined && { user: templateEntries(user) }),
    },
  );
}

/** Changes the applications with a template, or what is open, from now on, and fires nothing: a program opened tells nobody. */
export async function changeApplications(page: Page, next: Partial<FakeApplications>): Promise<void> {
  await page.evaluate(
    (applications) =>
      (
        window as unknown as { __plinthChangeApplications: (a: Partial<FakeApplications>) => void }
      ).__plinthChangeApplications(applications),
    next,
  );
}

/** Keeps every answer of `cmd` from now on, until `letAnswerGo`. */
export async function holdAnswers(page: Page, cmd: HeldCommand): Promise<void> {
  await page.evaluate(
    (held) => void (window as unknown as { __plinthHoldAnswers: (c: string) => void }).__plinthHoldAnswers(held),
    cmd,
  );
}

/** How many answers of `cmd` have been kept, those let go included. */
export function heldAnswers(page: Page, cmd: string): Promise<number> {
  return page.evaluate(
    (held) => (window as unknown as { __plinthHeldAnswers: (c: string) => number }).__plinthHeldAnswers(held),
    cmd,
  );
}

/** Lets the answer `index` of `cmd` go, counting from 0 those kept, in the order they were asked for. */
export async function letAnswerGo(page: Page, cmd: string, index: number): Promise<void> {
  await page.evaluate(
    ([held, at]) =>
      (
        window as unknown as { __plinthLetAnswerGo: (c: string, i: number) => void }
      ).__plinthLetAnswerGo(held, at),
    [cmd, index] as const,
  );
}

/** Chooses the language `tag`, or the one of the system with null, as another window does. */
export async function emitLanguageChanged(page: Page, tag: string | null): Promise<void> {
  await page.evaluate(
    (t) => (window as unknown as { __plinthLanguage: (t: string | null) => void }).__plinthLanguage(t),
    tag,
  );
}

/**
 * Changes `patch` of the settings on the fake backend and fires
 * `settings-changed`, as a press on the panel's mouse or side button does.
 */
export async function emitSettingsChanged(
  page: Page,
  patch: Partial<Pick<DisplaySettings, "keepMouseOff" | "sidebarSide">>,
): Promise<void> {
  await page.evaluate(
    (p) =>
      (
        window as unknown as {
          __plinthSettingsChanged: (p: Partial<Pick<DisplaySettings, "keepMouseOff" | "sidebarSide">>) => void;
        }
      ).__plinthSettingsChanged(p),
    patch,
  );
}

/** Tells the settings that their window may have room it did not have, as Rust does when it is restored or on another display. */
export async function emitSettingsRoom(page: Page): Promise<void> {
  await page.evaluate(() => (window as unknown as { __plinthSettingsRoom: () => void }).__plinthSettingsRoom());
}

/**
 * Leaves the fake backend with `displays` and fires `settings-changed`, as Rust does when one is
 * connected, removed or changes its resolution. `placed` is where the panel is then; when absent,
 * where the saved choice puts it. The saved choice stays as it is. `panel-changed` is not fired:
 * Rust does not when the panel could not follow.
 */
export async function emitDisplaysChanged(
  page: Page,
  displays: Display[],
  placed?: DisplaySettings["placed"],
): Promise<void> {
  await page.evaluate(
    ([next, at]) =>
      (
        window as unknown as {
          __plinthDisplaysChanged: (d: Display[], p?: DisplaySettings["placed"]) => void;
        }
      ).__plinthDisplaysChanged(next, at),
    [displays, placed] as const,
  );
}

/** Fires `settings-close-asked`: closing the window, quitting or a pick in the tray, with changes that are not saved. */
export async function emitCloseAsked(page: Page, then: AfterClose): Promise<void> {
  await page.evaluate(
    (then) => (window as unknown as { __plinthCloseAsked(then: AfterClose): void }).__plinthCloseAsked(then),
    then,
  );
}

/**
 * Fires `template-error` with `error`, as picking a template in the tray that
 * does not load does: to the window `to`, or to all of them. The backend keeps its template.
 */
export async function emitTemplateError(page: Page, error: TemplateError, to?: "main" | "settings"): Promise<void> {
  await page.evaluate(
    ([payload, window_]) =>
      (window as unknown as { __plinthTemplateError: (e: TemplateError, to?: string) => void }).__plinthTemplateError(payload, window_),
    [error, to] as const,
  );
}

/**
 * Gives each button of `labels` that label, as a new reading of what it shows would, and fires
 * `panel-readings`, as Rust's reading thread does when a value on screen changes.
 */
export async function emitReadings(page: Page, labels: Record<string, string>): Promise<void> {
  await page.evaluate(
    (values) =>
      (window as unknown as { __plinthReadings: (v: Record<string, string>) => void }).__plinthReadings(values),
    labels,
  );
}

/** What a widget says after a reading, and what its key has then: with no `style` or `imageId`, those it had. */
export type FakeWidgetReading = { widget: WidgetDto } & Pick<ComponentDto, "style" | "imageId">;

/**
 * Gives the widget of each button of `readings` what it says now, and its key the colours and the image that go
 * with it, and fires `panel-readings`, as Rust's reading thread does. An `imageId` of `undefined` takes the image away.
 */
export async function emitWidgets(page: Page, readings: Record<string, FakeWidgetReading>): Promise<void> {
  await page.evaluate(
    (all) => (window as unknown as { __plinthWidgets: (r: Record<string, FakeWidgetReading>) => void }).__plinthWidgets(all),
    readings,
  );
}

/**
 * Stops Performance Meter as its third failure in a row does: it is off, both windows are told, and the panel says it
 * with what it asks for at `plugin-stopped`.
 */
export async function emitPluginStopped(page: Page, why: FakeStop): Promise<void> {
  await page.evaluate(
    (stop) => (window as unknown as { __plinthPluginStopped: (why: FakeStop) => void }).__plinthPluginStopped(stop),
    why,
  );
}

/** The key of the view on screen, as the backend holds it (`root/world`, `tools/p0`). */
export function viewKey(page: Page): Promise<string> {
  return page.evaluate(() => (window as unknown as { __plinthViewKey: () => string }).__plinthViewKey());
}

/** The buttons that closed Plinth, in order: none is one that only asked. */
export function hasQuit(page: Page): Promise<string[]> {
  return page.evaluate(() => (window as unknown as { __plinthQuits: string[] }).__plinthQuits);
}

/** The launchers the fake backend was asked to open, in order. */
export function launched(page: Page): Promise<string[]> {
  return page.evaluate(() => (window as unknown as { __plinthLaunched: string[] }).__plinthLaunched);
}

/** Everything the UI asked the fake backend, in order. */
export function calls(page: Page): Promise<FakeCall[]> {
  return page.evaluate(() => (window as unknown as { __plinthCalls: FakeCall[] }).__plinthCalls);
}
