import { describe, expect, test } from "vitest";

import type { EditAction, EditButton, EditFolder, Editor, EditPage, EditPlace, EditStep, EditTemplate } from "./adapters/panelApi";
import { type Branch, freshPlaceId, type Gone, inTree, leaving, type Leaving, type Target } from "./pagePlaces";
import { placeKey } from "./store/editorStore";
import editorFixture from "./testing/fixtures/editor.json";
import shared from "./testing/fixtures/leaving.json";

const FIXTURE = editorFixture as Editor;
const [ANY] = FIXTURE.template.buttons;

const at = (page: string, folder: string | null = null): EditPlace => ({ kind: "page", folder, page });
const SIDEBAR: EditPlace = { kind: "sidebar" };

const keys = (...all: string[]): EditAction => ({ kind: "keys", keys: all });
const app = (action: string): EditAction => ({ kind: "app", action });
const goTo = (page: string) => app(`app.go_to_page:${page}`);
const open = (folder: string) => app(`app.open_folder:${folder}`);
const BACK = app("app.back");
const macro = (...steps: EditStep[]): EditAction => ({ kind: "steps", steps });
const key = (name: string): EditStep => ({ kind: "keys", keys: [name], holdMs: null });
const wait = (ms: number): EditStep => ({ kind: "wait", ms });
const goes = (page: string): EditStep => ({ kind: "app", action: `app.go_to_page:${page}` });

/** A button on `place`, each one in a column of its own. */
const button = (id: string, place: EditPlace, its: Partial<EditButton> = {}): EditButton => ({
  ...ANY,
  id,
  place,
  label: id,
  tap: keys("a"),
  ...its,
});

/** A template with those pages, in their order, those folders and those buttons; the columns are the order of the buttons. */
const templateOf = (pages: EditPlace[], folders: string[], ...buttons: EditButton[]): EditTemplate => ({
  ...FIXTURE.template,
  pages: pages.map((place): EditPage => ({ place, name: null, nameLanguage: null, rows: 1, cols: 9, minRows: 0, minCols: 0 })),
  folders: folders.map((id): EditFolder => ({ id, name: null, parent: null })),
  buttons: buttons.map((one, col) => ({ ...one, row: 0, col })),
});

/** What goes with `target`, which can go, once it is checked that what was given is as it was. */
function gone(template: EditTemplate, target: Target): Leaving {
  const asItWas = structuredClone(template);
  const result = leaving(template, target);
  expect(template, "the one it was given is not touched").toEqual(asItWas);
  if ("why" in result) throw new Error(`it stays: ${result.why}`);
  return result;
}

const ids = (all: { id: string }[]) => all.map(({ id }) => id).sort();
const linksOf = ({ links }: Leaving) => links.map(({ button: { id }, what }) => `${id}: ${what}`).sort();
const find = ({ template }: Leaving, id: string) => template.buttons.find((one) => one.id === id);

/** `home` and `maps`, with `buttons` on the first and one on the second. */
const twoPages = (...buttons: EditButton[]) => templateOf([at("home"), at("maps")], [], button("stays", at("home")), ...buttons, button("map", at("maps")));
const MAPS: Target = { page: at("maps") };

describe("what goes with a page", () => {
  test("what_leads_there_goes_with_it", () => {
    const template = twoPages(
      button("to_maps", at("home"), { tap: goTo("maps") }),
      button("to_home", at("home"), { tap: goTo("home") }),
      // They only look like it.
      button("longer", at("home"), { tap: goTo("maps_2") }),
      button("folder", at("home"), { tap: open("maps") }),
      button("of_others", at("home"), { tap: { kind: "other", action: "app.go_to_page:maps" } }),
      button("side", SIDEBAR, { tap: goTo("maps") }),
    );
    const result = gone(template, MAPS);
    expect(ids(result.buttons), "those it has").toEqual(["map"]);
    expect(result.folders).toEqual([]);
    expect(linksOf(result)).toEqual(["side: all", "to_maps: all"]);
    expect(result.template).toEqual({
      ...template,
      pages: [template.pages[0]],
      buttons: template.buttons.filter(({ id }) => !["map", "to_maps", "side"].includes(id)),
    });
  });

  test("a_tap_that_leads_there_takes_the_whole_button", () => {
    const whole = button("whole", at("home"), { tap: goTo("maps"), longPress: keys("b"), doubleTap: keys("c") });
    const result = gone(twoPages(whole), MAPS);
    expect(linksOf(result), "said once").toEqual(["whole: all"]);
    expect(find(result, "whole")).toBeUndefined();
    // As it was, to say what it is called.
    expect(result.links[0].button).toMatchObject({ id: "whole", longPress: keys("b") });
  });

  test("a_long_press_goes_alone", () => {
    const template = twoPages(
      button("long", at("home"), { longPress: goTo("maps"), doubleTap: keys("c") }),
      button("double", at("home"), { longPress: keys("b"), doubleTap: goTo("maps") }),
      button("both", SIDEBAR, { longPress: goTo("maps"), doubleTap: goTo("maps") }),
    );
    const result = gone(template, MAPS);
    expect(linksOf(result)).toEqual(["both: doubleTap", "both: longPress", "double: doubleTap", "long: longPress"]);
    expect(find(result, "long")).toEqual({ ...template.buttons[1], longPress: null });
    expect(find(result, "double")).toEqual({ ...template.buttons[2], doubleTap: null });
    expect(find(result, "both")).toEqual({ ...template.buttons[3], longPress: null, doubleTap: null });
  });

  test("a_macro_loses_its_step_and_the_waits_at_the_end", () => {
    const cases: { steps: EditStep[]; left: EditStep[] }[] = [
      { steps: [key("a"), goes("maps")], left: [key("a")] },
      { steps: [key("a"), wait(100), wait(200), goes("maps")], left: [key("a")] },
      { steps: [goes("maps"), wait(100), key("a")], left: [wait(100), key("a")] },
      { steps: [key("a"), wait(100), goes("maps"), wait(200), key("b")], left: [key("a"), wait(100), wait(200), key("b")] },
      { steps: [goes("maps"), key("a"), goes("maps"), wait(50), goes("maps")], left: [key("a")] },
      { steps: [goes("maps"), goes("home"), wait(50), goes("maps")], left: [goes("home")] },
    ];
    for (const gesture of ["tap", "longPress", "doubleTap"] as const) {
      for (const { steps, left } of cases) {
        const template = twoPages(button("macro", at("home"), { [gesture]: macro(...steps) }));
        const result = gone(template, MAPS);
        expect(linksOf(result), gesture).toEqual(["macro: step"]);
        expect(find(result, "macro")).toEqual({ ...template.buttons[1], [gesture]: macro(...left) });
      }
    }
    // One that does not go there is not touched, not even its waits.
    const apart = button("apart", at("home"), { longPress: macro(key("a"), goes("home"), wait(100)) });
    const result = gone(twoPages(apart), MAPS);
    expect(result.links).toEqual([]);
    expect(find(result, "apart")?.longPress).toEqual(apart.longPress);
  });

  test("a_macro_with_nothing_left_goes", () => {
    const nothing = macro(wait(100), goes("maps"), wait(50), goes("maps"));
    const template = twoPages(
      button("tap", at("home"), { tap: nothing, longPress: keys("b") }),
      button("long", at("home"), { longPress: nothing }),
      button("double", at("home"), { doubleTap: nothing }),
    );
    const result = gone(template, MAPS);
    expect(linksOf(result)).toEqual(["double: doubleTap", "long: longPress", "tap: all"]);
    expect(find(result, "tap")).toBeUndefined();
    expect(find(result, "long")?.longPress).toBeNull();
    expect(find(result, "double")?.doubleTap).toBeNull();
  });

  test("only a page of the root is gone to by its name", () => {
    const template = templateOf(
      [at("home"), at("maps"), at("maps", "bag"), at("second", "bag")],
      ["bag"],
      button("open_bag", at("home"), { tap: open("bag") }),
      button("to_maps", at("home"), { tap: goTo("maps") }),
      button("map", at("maps")),
      button("bag_back", at("maps", "bag"), { tap: BACK }),
      button("second_back", at("second", "bag"), { tap: BACK }),
    );
    const inside = gone(template, { page: at("maps", "bag") });
    expect(inside.links).toEqual([]);
    expect(ids(inside.buttons)).toEqual(["bag_back"]);
    expect(inside.template.pages.map(({ place }) => placeKey(place))).toEqual(["/home", "/maps", "bag/second"]);
    const outside = gone(template, MAPS);
    expect(linksOf(outside)).toEqual(["to_maps: all"]);
    expect(outside.template.pages.map(({ place }) => placeKey(place))).toEqual(["/home", "bag/maps", "bag/second"]);
  });

  test("what a state sends is not looked at", () => {
    const face = { value: "on", label: null, tap: keys("m"), look: ANY.look };
    const shows = button("shows", at("home"), { shows: true, faces: [face], longPress: goTo("maps") });
    const result = gone(twoPages(shows), MAPS);
    expect(find(result, "shows")).toMatchObject({ faces: [face], shows: true, longPress: null });
  });
});

/**
 * `maps` opens `raid`, whose page opens `deep`, and `deep` opens `raid` again. `bag` is opened from `home` too, `tools`
 * from the sidebar, and `shop` from `maps` and from inside `bag`.
 */
const NESTED = templateOf(
  [at("home"), at("maps"), at("first", "deep"), at("first", "raid"), at("first", "bag"), at("first", "tools"), at("first", "shop")],
  ["deep", "raid", "bag", "tools", "shop"],
  button("home_bag", at("home"), { longPress: open("bag") }),
  button("maps_raid", at("maps"), { doubleTap: macro(key("a"), { kind: "app", action: "app.open_folder:raid" }) }),
  button("maps_bag", at("maps"), { tap: open("bag") }),
  button("maps_shop", at("maps"), { tap: open("shop") }),
  button("maps_tools", at("maps"), { tap: open("tools") }),
  button("raid_deep", at("first", "raid"), { tap: open("deep") }),
  button("raid_tools", at("first", "raid"), { tap: open("tools") }),
  button("deep_raid", at("first", "deep"), { tap: open("raid") }),
  button("bag_shop", at("first", "bag"), { tap: open("shop") }),
  button("hammer", at("first", "tools")),
  button("sword", at("first", "shop")),
  button("side_tools", SIDEBAR, { tap: open("tools") }),
);

describe("the folders that go with a page", () => {
  test("folders_only_reached_from_it_go_too", () => {
    const result = gone(NESTED, MAPS);
    expect(ids(result.folders)).toEqual(["deep", "raid"]);
    // Those of their pages too, which are inside what goes.
    expect(ids(result.buttons)).toEqual(["deep_raid", "maps_bag", "maps_raid", "maps_shop", "maps_tools", "raid_deep", "raid_tools"]);
    expect(result.links).toEqual([]);
    expect(result.template.pages.map(({ place }) => placeKey(place))).toEqual(["/home", "bag/first", "tools/first", "shop/first"]);
  });

  test("two_folders_that_open_each_other_go_together", () => {
    // Each has something that opens it, and there is no way to either.
    const template = templateOf(
      [at("home"), at("maps"), at("first", "a"), at("first", "b")],
      ["a", "b"],
      button("stays", at("home")),
      button("open_a", at("maps"), { tap: open("a") }),
      button("a_b", at("first", "a"), { tap: open("b") }),
      button("b_a", at("first", "b"), { tap: open("a") }),
    );
    const result = gone(template, MAPS);
    expect(ids(result.folders)).toEqual(["a", "b"]);
    expect(result.template.folders).toEqual([]);
    expect(result.template.pages).toEqual([template.pages[0]]);
    expect(ids(result.template.buttons)).toEqual(["stays"]);
  });

  test("a_folder_with_another_way_in_stays", () => {
    const { template } = gone(NESTED, MAPS);
    expect(ids(template.folders)).toEqual(["bag", "shop", "tools"]);
    // The way there is another one now, and it is said as it is read once saved.
    expect(template.folders.find(({ id }) => id === "shop")?.parent).toBe("bag");
    expect(template.folders.find(({ id }) => id === "bag")?.parent).toBeNull();
  });

  test("a folder nobody opened already is not of this", () => {
    const { buttons, ...rest } = NESTED;
    const cut = { ...rest, buttons: buttons.filter(({ id }) => id !== "side_tools" && id !== "maps_tools" && id !== "raid_tools") };
    const result = gone(cut, MAPS);
    expect(ids(result.folders)).toEqual(["deep", "raid"]);
    expect(ids(result.template.folders)).toContain("tools");
  });

  test("a folder goes with what opens it, wherever it is", () => {
    const result = gone(NESTED, { folder: "tools" });
    expect(linksOf(result)).toEqual(["maps_tools: all", "raid_tools: all", "side_tools: all"]);
    expect(ids(result.folders)).toEqual(["tools"]);
    const raid = gone(NESTED, { folder: "raid" });
    expect(linksOf(raid)).toEqual(["maps_raid: step"]);
    expect(ids(raid.folders)).toEqual(["deep", "raid"]);
  });
});

test("the_only_page_stays", () => {
  const one = templateOf([at("home"), at("first", "bag")], ["bag"], button("open", at("home"), { tap: open("bag") }), button("back", at("first", "bag"), { tap: BACK }));
  expect(leaving(one, { page: at("home") }), "of the template").toEqual({ why: "onlyPage" });
  expect(leaving(one, { page: at("first", "bag") }), "of its folder").toEqual({ why: "onlyPage" });
  // One of two is not, wherever the other pages are.
  expect(leaving(NESTED, { page: at("home") })).not.toHaveProperty("why");
});

/** What Rust says of each page and folder of some templates, as `leaving` of `crates/plinth-tauri/tests/generated.rs` writes it. */
type SharedCase = { target: Target; refused: string | null; after: EditTemplate | null; links: { button: string; what: Gone["what"] }[] };
type Shared = { name: string; template: EditTemplate; cases: SharedCase[] };

describe("it takes away what Rust refuses, and no more", () => {
  for (const { name, template, cases } of shared as Shared[]) {
    test.each(cases.map((one) => [JSON.stringify(one.target), one] as const))(`${name} without %s`, (_, { target, refused, after, links }) => {
      const result = leaving(template, target);
      if (after === null) {
        expect(refused).toBe("only-page");
        expect(result).toEqual({ why: "onlyPage" });
        return;
      }
      if ("why" in result) throw new Error(`it stays: ${result.why}`);
      expect(result.template).toEqual(after);
      expect(linksOf(result)).toEqual(links.map(({ button, what }) => `${button}: ${what}`).sort());
      const kept = new Set(ids(after.folders));
      expect(ids(result.folders)).toEqual(ids(template.folders).filter((id) => !kept.has(id)));
    });
  }
});

// --- The tree ---

/** The tree as text: a page by its key, with its folders after it, each with its pages. */
type Drawn = (string | Record<string, Drawn>)[];
const drawFolders = (folders: Branch["folders"]): Record<string, Drawn>[] =>
  folders.map(({ folder, pages }) => ({ [folder.id]: draw(pages) }));
const draw = (pages: Branch[]): Drawn => pages.flatMap(({ page, folders }) => [placeKey(page.place), ...drawFolders(folders)]);
const tree = (template: EditTemplate) => {
  const { pages, sidebar } = inTree(template);
  return { pages: draw(pages), sidebar: drawFolders(sidebar) };
};

/** Every page and folder of a tree, as many times as it is in it. */
const allIn = (template: EditTemplate): string[] => {
  const { pages, sidebar } = inTree(template);
  const ofPages = (all: Branch[]): string[] => all.flatMap(({ page, folders }) => [placeKey(page.place), ...ofFolders(folders)]);
  const ofFolders = (all: Branch["folders"]): string[] => all.flatMap(({ folder, pages }) => [`folder ${folder.id}`, ...ofPages(pages)]);
  return [...ofPages(pages), ...ofFolders(sidebar)].sort();
};
const allOf = ({ pages, folders }: EditTemplate): string[] =>
  [...pages.map(({ place }) => placeKey(place)), ...folders.map(({ id }) => `folder ${id}`)].sort();

describe("the tree of the pages", () => {
  test("each folder is under the page that opens it, with its pages in it", () => {
    expect(tree(FIXTURE.template)).toEqual({ pages: ["/menus", { raid: ["raid/marks"] }, "/combat"], sidebar: [] });
  });

  test("a_folder_of_the_sidebar_is_apart", () => {
    // Pages open it too, before and inside another one.
    expect(tree(NESTED)).toEqual({
      // `shop` is under `maps`, which goes before the pages of the folders, and not inside `bag`.
      pages: ["/home", { bag: ["bag/first"] }, "/maps", { raid: ["raid/first", { deep: ["deep/first"] }] }, { shop: ["shop/first"] }],
      sidebar: [{ tools: ["tools/first"] }],
    });
  });

  test("one_opened_from_two_places_is_there_once", () => {
    const template = templateOf(
      [at("one"), at("two"), at("three"), at("first", "bag"), at("second", "bag")],
      ["bag"],
      button("a", at("one")),
      // Twice in the same page, in a gesture and in a macro, and in the next one.
      button("b", at("two"), { doubleTap: open("bag") }),
      button("c", at("two"), { tap: macro(key("a"), { kind: "app", action: "app.open_folder:bag" }) }),
      button("d", at("three"), { tap: open("bag") }),
      button("e", at("first", "bag"), { tap: open("bag") }),
      button("f", at("second", "bag"), { tap: BACK }),
    );
    expect(tree(template)).toEqual({ pages: ["/one", "/two", { bag: ["bag/first", "bag/second"] }, "/three"], sidebar: [] });
  });

  test("every page and folder is there once, also when folders open each other in any order", () => {
    // From the last to the first: what opens `b` first, in the order of the template, is only reached through it.
    const template = templateOf(
      [at("home"), at("first", "c"), at("first", "b"), at("first", "a")],
      ["c", "b", "a"],
      button("open_a", at("home"), { tap: open("a") }),
      button("a_b", at("first", "a"), { tap: open("b") }),
      button("b_c", at("first", "b"), { tap: open("c") }),
      button("c_b", at("first", "c"), { tap: open("b") }),
    );
    expect(tree(template).pages).toEqual(["/home", { a: ["a/first", { b: ["b/first", { c: ["c/first"] }] }] }]);
    for (const one of [template, NESTED, ...(shared as Shared[]).map(({ template }) => template)]) expect(allIn(one)).toEqual(allOf(one));
  });

  test("a folder that nothing opens for now is not lost", () => {
    // Its button does something else in the draft: it cannot be saved so, and what is wrong has to be seen.
    const buttons = FIXTURE.template.buttons.map((one) => (one.id === "open_raid" ? { ...one, tap: keys("r") } : one));
    const template = { ...FIXTURE.template, buttons };
    expect(allIn(template)).toEqual(allOf(template));
    const missing = { ...FIXTURE.template, buttons: [...buttons, button("nowhere", at("combat"), { tap: open("nowhere") })] };
    expect(allIn(missing), "one that is not there is not made up").toEqual(allOf(missing));
  });
});

test("a new page or folder has an id that is nowhere", () => {
  const having = (...pages: EditPlace[]) => templateOf([at("home"), ...pages], ["bag"]);
  const none = having();
  expect(freshPlaceId("page", none, null)).toBe("page_1");
  expect(freshPlaceId("page", having(at("page_1"), at("page_2")), none)).toBe("page_3");
  expect(freshPlaceId("page", having(at("page_2")), having(at("page_1")))).toBe("page_3");
  expect(freshPlaceId("page", having(at("page_1", "bag"))), "wherever it is").toBe("page_2");
  expect(freshPlaceId("page", having(at("page_10"), at("my_page_1")))).toBe("page_1");
  // Each kind has its own.
  expect(freshPlaceId("folder", having(at("folder_1")))).toBe("folder_1");
  expect(freshPlaceId("folder", templateOf([at("home")], ["folder_1"]), null)).toBe("folder_2");
  expect(freshPlaceId("page", templateOf([at("home")], ["page_1"]))).toBe("page_1");
});
