import { describe, expect, test } from "vitest";

import {
  app,
  DEFAULT_GRID,
  fakeSetup,
  fakeWindow,
  FOLDERS_TEMPLATE,
  game,
  HOLD_TEMPLATE,
  LOCK_RULES_TEMPLATE,
  TEN_LANGUAGES,
  TOGGLES_TEMPLATE,
  type FakeOptions,
  widgetCardsIn,
} from "../../e2e/fakeBackend";
import type { Editor, EditProblem, EditTemplate, EditTheme, LooksDto, PluginDto, Room, WidgetDto } from "../adapters/panelApi";
import backgroundEdits from "./fixtures/backgrounds.json";
import themeEdits from "./fixtures/editor-theme.json";
import togglesFixture from "./fixtures/editor-toggles.json";
import pageEdits from "./fixtures/page-edits.json";
import lookEdits from "./fixtures/editor-widget-looks.json";
import widgetEdits from "./fixtures/editor-widgets.json";
import plugins from "./fixtures/plugins.json";
import unlocking from "./fixtures/unlocking.json";
import contract from "./fixtures/view-contract.json";
import defaultTheme from "./fixtures/themes/default.json";

/**
 * The e2e fake backend against what Rust answers. Every sequence of
 * `view-contract.json`, recorded by `crates/plinth-tauri/tests/view_contract.rs`,
 * is replayed against the fake, which must answer each call the same.
 */

/** The fake's options for each template the file names. */
const TEMPLATES: Record<string, FakeOptions> = {
  demo: {},
  "page-buttons": {
    sidebar: [
      app("lock", "Lock", "toggle_lock", 0),
      app("switch_side", "Switch side", "switch_sidebar", 1),
      app("quit", "Quit", "quit", 2),
      app("prev_page", "Prev", "prev_page", 3),
      app("next_page", "Next", "next_page", 4),
    ],
  },
  folders: FOLDERS_TEMPLATE,
  "lock-rules": LOCK_RULES_TEMPLATE,
  hold: HOLD_TEMPLATE,
  toggles: TOGGLES_TEMPLATE,
};

type CallStep = { call: string; args: Record<string, unknown>; answer: unknown };
type EventStep = { event: "templateChanged" };
type Sequence = { name: string; template: string; steps: (CallStep | EventStep)[] };

const sequences = contract.sequences as Sequence[];

/** The window the fake fills, as the tests call it. */
type FakeWindow = {
  __TAURI_INTERNALS__: { invoke(cmd: string, args: Record<string, unknown>): Promise<unknown> };
  __plinthChangeTemplate(data: unknown): void;
};

describe("the e2e fake backend", () => {
  test.each(sequences.map((sequence) => [sequence.name, sequence] as const))(
    "the fake answers %j as Rust does",
    async (name, sequence) => {
      const options = TEMPLATES[sequence.template];
      const w: Record<string, unknown> = {};
      fakeWindow(fakeSetup(options), w);
      const fake = w as unknown as FakeWindow;
      for (const [i, step] of sequence.steps.entries()) {
        if ("event" in step) {
          fake.__plinthChangeTemplate(fakeSetup(options).data);
          continue;
        }
        const answer = await fake.__TAURI_INTERNALS__.invoke(step.call, step.args);
        expect(JSON.parse(JSON.stringify(answer)), `${name} step ${i}`).toEqual(step.answer);
      }
    },
  );

  // `what_the_page_sends_of_its_pages_is_answered` of crates/plinth-tauri/src/editor.rs writes them, with the same template.
  const answers = pageEdits as { name: string; draft: EditTemplate; problem: EditProblem | null; after: EditTemplate | null }[];
  test.each(answers.map((one) => [one.name, one] as const))("the fake answers to %s as Rust does", async (_, { draft, problem, after }) => {
    const w: Record<string, unknown> = {};
    fakeWindow(fakeSetup({}), w);
    const { invoke } = (w as unknown as FakeWindow).__TAURI_INTERNALS__;
    const { key, revision } = (await invoke("open_editor", {})) as { key: string; revision: number };
    const sent = { key, revision, base: revision, draft };
    expect(await invoke("check_edit", sent)).toEqual(problem);
    if (after === null) return;
    await invoke("save_edit", { ...sent, asCopy: false, folder: null });
    expect(await invoke("open_editor", {})).toMatchObject({ template: after });
  });

  // `what_the_page_asks_of_the_theme_is_answered` of the same file.
  const { opened, own, asked } = themeEdits as unknown as {
    opened: EditTemplate;
    own: Record<string, string>;
    asked: { name: string; theme: EditTheme; looks: LooksDto; after: EditTheme }[];
  };
  test.each(asked.map((one) => [one.name, one] as const))("the fake answers of the theme as Rust does: %s", async (_, { theme, looks, after }) => {
    const w: Record<string, unknown> = {};
    // It does not measure what reads badly: it is told.
    const badly = looks.buttons.map(({ button, face, failures }) => ({ id: button, face, theme: theme.base ?? undefined, failures }));
    fakeWindow(fakeSetup({ editor: { template: opened, ownValues: own, badly } }), w);
    const { invoke } = (w as unknown as FakeWindow).__TAURI_INTERNALS__;
    const { key, revision } = (await invoke("open_editor", {})) as { key: string; revision: number };
    const sent = { key, revision, base: revision, draft: { ...opened, theme } };
    // What fits goes beside the colours, and is measured by Rust: here it is as it was opened.
    const { room, ...its } = (await invoke("look_edit", sent)) as LooksDto & { room: Room };
    expect(its).toEqual(looks);
    expect(await invoke("open_editor", {})).toMatchObject(room);
    expect(await invoke("check_edit", sent)).toBeNull();
    await invoke("save_edit", { ...sent, asCopy: false, folder: null });
    expect(await invoke("open_editor", {})).toMatchObject({ template: { theme: after } });
    // And undone: with the values it had, which the file has not any more.
    const saved = (await invoke("open_editor", {})) as { revision: number };
    const undone = (await invoke("look_edit", { key, revision: saved.revision, base: revision, draft: opened })) as LooksDto;
    const was = asked.find((one) => one.theme.base === opened.theme.base && one.theme.own === opened.theme.own);
    expect(undone.panel).toEqual(was?.looks.panel);
  });

  // `what_the_page_sends_of_its_backgrounds_is_answered` of the same file.
  const backgrounds = backgroundEdits as unknown as {
    bare: EditTemplate;
    backed: EditTemplate;
    asked: { name: string; backed: boolean; draft: EditTemplate; problem: EditProblem | null; becomesFolder: string | null; pictures: Record<string, string>; after: EditTemplate }[];
  };
  test.each(backgrounds.asked.map((one) => [one.name, one] as const))("the fake answers of the backgrounds as Rust does: %s", async (_, one) => {
    const w: Record<string, unknown> = {};
    const active = one.backed ? { key: "full/", label: "full/" } : { key: "mine.yaml", label: "mine" };
    const picks = ["fire.svg", "water.svg"].map((name) => ({ name, uri: `drawing of ${name}`, width: 8, height: 8 }));
    const editor = { template: one.backed ? backgrounds.backed : backgrounds.bare, picks, folders: ["mine"] };
    fakeWindow(fakeSetup({ templates: { active, user: [active] }, editor }), w);
    const { invoke } = (w as unknown as FakeWindow).__TAURI_INTERNALS__;
    for (const { name } of picks) expect(await invoke("pick_picture", { use: "background" })).toMatchObject({ name });
    const { key, revision } = (await invoke("open_editor", {})) as { key: string; revision: number };
    const sent = { key, revision, base: revision, draft: one.draft };
    expect(await invoke("check_edit", sent)).toEqual(one.problem);
    if (one.becomesFolder !== null) {
      await expect(invoke("save_edit", { ...sent, asCopy: false, folder: null })).rejects.toMatchObject({ becomesFolder: one.becomesFolder });
    }
    const saved = await invoke("save_edit", { ...sent, asCopy: false, folder: one.becomesFolder });
    expect(saved).toMatchObject({ key: one.backed ? "full/" : one.becomesFolder === null ? "mine.yaml" : "mine/", pictures: one.pictures });
    const { template, images } = (await invoke("open_editor", {})) as { template: EditTemplate; images: Record<string, unknown> };
    expect(template).toEqual(one.after);
    for (const path of Object.values(one.pictures)) expect(Object.keys(images)).toContain(path);
  });

  // `what_the_page_gets_is_what_its_tests_have` of crates/plinth-tauri/src/plugins.rs writes them.
  const choices = plugins.choices as unknown as {
    name: string;
    mine: Record<string, number>;
    template: Record<string, number>;
    settings: PluginDto["settings"];
  }[];
  const ofNight = (template: Record<string, number>, more: FakeOptions["plugins"] = {}): FakeOptions => ({
    templates: { active: { key: "night/", label: "Night" }, user: [{ key: "night/", label: "Night" }] },
    plugins: { templates: { "night/": template }, ...more },
  });
  const fakeOf = (options: FakeOptions) => {
    const w: Record<string, unknown> = {};
    fakeWindow(fakeSetup(options), w);
    return (w as unknown as FakeWindow).__TAURI_INTERNALS__;
  };

  test.each(choices.map((one) => [one.name, one] as const))("the fake has the numbers of a plugin as Rust does: %s", async (_, { mine, template, settings }) => {
    const [known] = (await fakeOf(ofNight(template, { mine })).invoke("list_plugins", {})) as PluginDto[];
    expect(known.settings).toEqual(settings);
    // The same when each is given by the page, those it can have.
    const { invoke } = fakeOf(ofNight(template));
    for (const [setting, value] of Object.entries(mine)) {
      await invoke("set_plugin_setting", { id: known.id, setting, value, keep: true }).catch(() => {});
    }
    expect(await invoke("list_plugins", {})).toEqual([known]);
  });

  test("the fake has a plugin as it comes as Rust does, in each language", async () => {
    for (const [tag, one] of Object.entries(plugins.asItComes)) {
      expect(await fakeOf({ language: { system: tag } }).invoke("list_plugins", {}), tag).toEqual([one]);
    }
  });

  test("the fake knows no theme that Plinth does not have", async () => {
    const w: Record<string, unknown> = {};
    fakeWindow(fakeSetup({ editor: { template: opened } }), w);
    const { invoke } = (w as unknown as FakeWindow).__TAURI_INTERNALS__;
    const { key, revision } = (await invoke("open_editor", {})) as { key: string; revision: number };
    const draft = { ...opened, theme: { base: "paper", own: 0 } };
    await expect(invoke("look_edit", { key, revision, base: revision, draft })).rejects.toThrow("paper");
  });

  // Recorded by `the_fake_backend_unlocks_as_the_panel_does` in crates/plinth-tauri/src/editor.rs.
  test.each(unlocking.map((one) => [one.name, one] as const))(
    "a save leaves the lock on, or takes it off, as Rust does: %s",
    async (_, { draft, moves, swipes, lockRules, stays }) => {
      const template = draft as unknown as EditTemplate;
      const inDeck = (folder: string | null) =>
        template.pages.flatMap(({ place }) => (place.kind === "page" && place.folder === folder ? [place.page] : []));
      const pages = (ids: string[]) => ids.map((id) => [game(id, id, 0, 0)]);
      const [root, folder] = [inDeck(null), inDeck("in")];
      const w: Record<string, unknown> = {};
      fakeWindow(
        fakeSetup({
          pages: pages(root),
          pageIds: root,
          folders: [{ id: "in", afterPress: "stay", pages: pages(folder), pageIds: folder }],
          swipeWhenLocked: swipes,
          lockRules: lockRules as unknown as Record<string, boolean>,
          editor: { template },
        }),
        w,
      );
      const { invoke } = (w as unknown as FakeWindow).__TAURI_INTERNALS__;
      for (const move of moves) {
        const intent = move === "open" ? { kind: "openFolder", folder: "in" } : { kind: "nextPage" };
        await invoke("navigate", { intent });
      }
      (w.__plinthLocked as (on: boolean) => void)(true);
      const { key, revision } = (await invoke("open_editor", {})) as { key: string | null; revision: number };
      await invoke("save_edit", { key, revision, base: revision, draft: template, asCopy: false, folder: null });
      expect(await invoke("render_state", {})).toMatchObject({ locked: stays });
    },
  );

  /** `count` keys in a row. */
  const inARow = (count: number) => Array.from({ length: count }, (_, col) => game(`k${col}`, `K${col}`, 0, col));
  const LARGE = { keySize: "large", layout: "fixed" } as const;

  // The same counts as the tests of `key_in_use` in crates/plinth-tauri/src/panel.rs.
  test.each<[string, FakeOptions, string, number]>([
    ["nine columns with Large", { pages: [inARow(9)], saved: LARGE }, "small", 64],
    ["eight columns with Large", { pages: [inARow(8)], saved: LARGE }, "medium", 80],
    ["seven columns with Large", { pages: [inARow(7)], saved: LARGE }, "large", 96],
    ["seven columns with Medium", { pages: [inARow(7)], saved: { ...LARGE, keySize: "medium" } }, "medium", 80],
    ["seven columns with Fill screen", { pages: [inARow(7)], saved: { ...LARGE, layout: "fill" } }, "small", 64],
    [
      "nine columns with Large on 1920×480",
      {
        pages: [inARow(9)],
        displays: [{ id: "TOUCH", name: "TOUCH", x: 0, y: 0, width: 1920, height: 480, scale: 1, primary: true }],
        saved: { ...LARGE, monitor: "TOUCH", fullScreen: true },
      },
      "large",
      96,
    ],
    [
      "a folder of nine columns with Large",
      {
        pages: [inARow(7)],
        folders: [{ id: "wide", afterPress: "stay", pages: [inARow(9)], pageIds: ["p0"] }],
        saved: LARGE,
      },
      "small",
      64,
    ],
  ])("the fake uses the key size Rust would: %s", async (_, options, keyInUse, px) => {
    const w: Record<string, unknown> = {};
    fakeWindow(fakeSetup(options), w);
    const { invoke } = (w as unknown as FakeWindow).__TAURI_INTERNALS__;
    const keySize = options.saved?.keySize;
    expect(await invoke("display_settings", {})).toMatchObject({ keySize, keyInUse });
    expect(await invoke("render_state", {})).toMatchObject({ grid: { keySize: px, mode: options.saved?.layout } });
  });

  const TOUCH = { id: "TOUCH", name: "TOUCH", x: 0, y: 0, width: 1920, height: 480, scale: 1, primary: true };
  /** Seven columns with a theme whose keys are `min` pixels at least. */
  const themed = (min: number): FakeOptions => ({
    pages: [inARow(7)],
    theme: { ...defaultTheme.vars, "--plinth-size-button-min": `${min}px` },
  });

  // The same counts as `the_settings_say_which_key_sizes_fit` and `a_theme_with_large_keys_sets_them`
  // in crates/plinth-tauri/src/commands.rs.
  test.each<[string, FakeOptions, string[], boolean]>([
    ["nine columns", { pages: [inARow(9)] }, ["small"], false],
    ["eight columns", { pages: [inARow(8)] }, ["small", "medium"], false],
    ["seven columns", { pages: [inARow(7)] }, ["small", "medium", "large"], false],
    [
      "nine columns on 1920×480",
      { pages: [inARow(9)], displays: [TOUCH], saved: { monitor: "TOUCH", fullScreen: true } },
      ["small", "medium", "large"],
      false,
    ],
    ["a theme of 96px", themed(96), ["small", "medium", "large"], true],
    ["a theme of 95px", themed(95), ["small", "medium", "large"], false],
    ["a theme of 80px", themed(80), ["small", "medium", "large"], false],
  ])("the fake says which key sizes fit as Rust would: %s", async (_, options, keysThatFit, templateSetsKeys) => {
    for (const layout of ["fill", "fixed"] as const) {
      const w: Record<string, unknown> = {};
      fakeWindow(fakeSetup({ ...options, saved: { ...options.saved, layout } }), w);
      const settings = await (w as unknown as FakeWindow).__TAURI_INTERNALS__.invoke("display_settings", {});
      expect(settings, layout).toMatchObject({ layout, keysThatFit, templateSetsKeys });
    }
  });

  test("the default grid is the one of the fake until something changes", async () => {
    const w: Record<string, unknown> = {};
    fakeWindow(fakeSetup(), w);
    expect(await (w as unknown as FakeWindow).__TAURI_INTERNALS__.invoke("render_state", {})).toMatchObject({
      grid: DEFAULT_GRID,
    });
  });

  /** What Rust answers to each draft with a lock or a mouse button the window makes. */
  const toggles = togglesFixture as unknown as { opened: EditTemplate; asked: { name: string; draft: EditTemplate; looks: LooksDto; problem: EditProblem | null }[] };

  test.each(toggles.asked.map((one) => [one.name, one] as const))(
    "the fake says how a lock looks and what is wrong with it as Rust does: %s",
    async (_, { draft, looks, problem }) => {
      // It does not measure what reads badly: it is told.
      const badly = looks.buttons.map(({ button, face, failures }) => ({ id: button, face, failures }));
      const w: Record<string, unknown> = {};
      fakeWindow(fakeSetup({ editor: { template: toggles.opened, badly } }), w);
      const { invoke } = (w as unknown as FakeWindow).__TAURI_INTERNALS__;
      const opened = (await invoke("open_editor", {})) as Editor;
      const { key, revision } = opened;
      const said = JSON.parse(JSON.stringify(await invoke("look_edit", { key, revision, base: revision, draft }))) as LooksDto;
      for (const [at, one] of looks.buttons.entries()) expect(said.buttons[at], `${one.button}, ${one.face}`).toEqual(one);
      expect(said.buttons).toHaveLength(looks.buttons.length);
      expect(await invoke("check_edit", { key, revision, base: revision, draft })).toEqual(problem);
    },
  );

  /** What Rust answers to each draft with a widget the window makes: `what_the_page_asks_of_a_widget_is_answered` of `editor/tests/widgets.rs`. */
  const widgets = widgetEdits as unknown as {
    opened: EditTemplate;
    asked: { name: string; draft: EditTemplate; widgets: Record<string, WidgetDto>; problem: EditProblem | null; after: EditTemplate | null }[];
  };
  /** As the `widget.yaml` of that template says, and how long is a turn of a radar. */
  const widgetParts = { radar: { signal: "#7dffa0", signal_alarm: "#ff7a5c", turn: "2000ms" }, gauge: { fill: "#33ccff" } };

  test.each(widgets.asked.map((one) => [one.name, one] as const))("the fake answers of the widgets as Rust does: %s", async (_, one) => {
    const w: Record<string, unknown> = {};
    fakeWindow(fakeSetup({ editor: { template: widgets.opened, widgetParts } }), w);
    const { invoke } = (w as unknown as FakeWindow).__TAURI_INTERNALS__;
    const { key, revision } = (await invoke("open_editor", {})) as Editor;
    const sent = { key, revision, base: revision, draft: one.draft };
    const said = JSON.parse(JSON.stringify(await invoke("look_edit", sent))) as LooksDto;
    // How many gigabytes there are is made up by each. And a colour that nobody writes is moved by Rust until it is told from
    // its key, which the fake does not measure: that it is there is all that is asked.
    const bare = (all: Record<string, WidgetDto> = {}) =>
      Object.fromEntries(
        Object.entries(all).map(([id, { parts, value, look, ...rest }]) => {
          const written: Record<string, string> = widgetParts[look.split("/")[1] as keyof typeof widgetParts] ?? {};
          const colours = Object.entries(parts).map(([part, colour]) => [part, part in written ? colour : /^#[0-9a-f]{6}$/i.test(colour)]);
          return [id, { ...rest, look, parts: Object.fromEntries(colours), value: value?.unit === "gb" ? { ...value, text: "" } : value }];
        }),
      );
    expect(bare(said.widgets)).toEqual(bare(one.widgets));
    expect(said.buttons.filter(({ button }) => button === "bar"), "one that locks has no look for being on").toHaveLength(1);
    expect(await invoke("check_edit", sent)).toEqual(one.problem);
    if (one.after === null) return;
    await invoke("save_edit", { ...sent, asCopy: false, folder: null });
    expect(await invoke("open_editor", {})).toMatchObject({ template: one.after });
  });

  /** What Rust answers to each draft with another look the window makes: `what_the_page_asks_of_a_look_is_answered` of `editor/tests/widgets/looks.rs`. */
  const looks = lookEdits as unknown as {
    opened: EditTemplate;
    asked: {
      name: string;
      draft: EditTemplate;
      widgets: Record<string, WidgetDto>;
      widgetKeys: LooksDto["widgetKeys"];
      widgetColours: NonNullable<LooksDto["widgetColours"]>;
      problem: EditProblem | null;
      after: EditTemplate;
    }[];
  };

  test.each(looks.asked.map((one) => [one.name, one] as const))("the fake answers of the looks of a widget as Rust does: %s", async (_, one) => {
    const w: Record<string, unknown> = {};
    // Its picture is the seventh that is chosen.
    const picks = Array.from({ length: 7 }, (_, at) => ({ name: at === 6 ? "fire.svg" : `${at}.svg`, uri: `data:${at}`, width: 8, height: 8 }));
    // It measures nothing: it is told.
    const badParts = Object.entries(one.widgetColours).flatMap(([id, { colours, failures }]) =>
      failures.map((failure) => ({ ...failure, look: one.widgets[id].look.split("/")[1], colour: colours[failure.part] })),
    );
    fakeWindow(fakeSetup({ editor: { template: looks.opened, picks, badParts } }), w);
    const { invoke } = (w as unknown as FakeWindow).__TAURI_INTERNALS__;
    for (const _ of picks) await invoke("pick_picture", { use: "image" });
    const { key, revision, template } = (await invoke("open_editor", {})) as Editor;
    expect(template).toEqual(looks.opened);
    const sent = { key, revision, base: revision, draft: one.draft };
    const said = JSON.parse(JSON.stringify(await invoke("look_edit", sent))) as LooksDto;
    // A colour that nobody writes is moved by Rust until it is told from its key: that it is there is all that is asked.
    const written = (look: string) => one.draft.widgetLooks?.["performance-meter"]?.[look] ?? {};
    const bare = (look: string, parts: Record<string, string>) =>
      Object.fromEntries(Object.entries(parts).map(([part, value]) => [part, part in written(look) || !value.startsWith("#") ? value : "#"]));
    for (const [id, { look, parts }] of Object.entries(one.widgets)) {
      const name = look.split("/")[1];
      expect(bare(name, said.widgets?.[id].parts ?? {}), id).toEqual(bare(name, parts));
      const { colours, failures } = one.widgetColours[id];
      expect(bare(name, said.widgetColours?.[id]?.colours ?? {}), id).toEqual(bare(name, colours));
      expect(said.widgetColours?.[id]?.failures, id).toEqual(failures);
    }
    expect(said.widgetKeys ?? {}).toEqual(one.widgetKeys);
    expect(await invoke("check_edit", sent)).toEqual(one.problem);
    await invoke("save_edit", { ...sent, asCopy: false, folder: null });
    expect(((await invoke("open_editor", {})) as Editor).template).toEqual(one.after);
  });

  test("the fake asks for a folder for a colour of a widget in a template of a single file, as Rust does", async () => {
    const active = { key: "editor.yaml", label: "editor" };
    const { widgetLooks: _, ...template } = looks.opened;
    const w: Record<string, unknown> = {};
    fakeWindow(fakeSetup({ templates: { active, user: [active] }, editor: { template } }), w);
    const { invoke } = (w as unknown as FakeWindow).__TAURI_INTERNALS__;
    const { key, revision } = (await invoke("open_editor", {})) as Editor;
    const save = (draft: EditTemplate, folder: string | null) => invoke("save_edit", { key, revision, base: revision, draft, asCopy: false, folder });
    expect(await save(template, null), "nothing of it changes").toMatchObject({ key: "editor.yaml" });
    await expect(save(looks.opened, null)).rejects.toMatchObject({ changed: false, becomesFolder: "editor" });
    expect(await save(looks.opened, "editor")).toMatchObject({ key: "editor/", pictures: {} });
  });

  test("the fake has the widgets of Plinth in the language it speaks, and off when the user has them so", async () => {
    const cardsOf = async (options: FakeOptions) => {
      const w: Record<string, unknown> = {};
      fakeWindow(fakeSetup(options), w);
      return ((await (w as unknown as FakeWindow).__TAURI_INTERNALS__.invoke("open_editor", {})) as Editor).widgets;
    };
    expect(await cardsOf({})).toEqual(widgetCardsIn("en"));
    expect((await cardsOf({ language: { system: "es", offered: TEN_LANGUAGES } }))[0].params[0].label).toBe("Mide");
    expect((await cardsOf({ editor: { widgetsOff: true } })).map(({ on }) => on)).toEqual([false]);
    expect(await cardsOf({ editor: { widgets: [] } })).toEqual([]);
  });

  test("the fixture is not empty and every template has its fake", () => {
    expect(sequences.length).toBeGreaterThanOrEqual(10);
    for (const sequence of sequences) {
      expect(sequence.steps.length, sequence.name).toBeGreaterThanOrEqual(2);
      expect(Object.keys(TEMPLATES), sequence.name).toContain(sequence.template);
    }
  });
});
