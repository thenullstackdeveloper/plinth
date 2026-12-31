import { describe, expect, test } from "vitest";

import type { EditAction, EditStep, EditTemplate, Editor } from "./adapters/panelApi";
import { missingTarget } from "./editorRules";
import editorFixture from "./testing/fixtures/editor.json";

/** The pages `menus` and `combat` in the root, and the folder `raid` with the page `marks`. */
const HERE: EditTemplate = (editorFixture as Editor).template;

const app = (action: string): EditAction => ({ kind: "app", action });
const goes = (action: string): EditStep => ({ kind: "app", action });
const key: EditStep = { kind: "keys", keys: ["i"], holdMs: null };
const wait: EditStep = { kind: "wait", ms: 200 };
const once = (...steps: EditStep[]): EditAction => ({ kind: "steps", steps });
const loop = (...steps: EditStep[]): EditAction => ({ kind: "loop", steps, asKeys: false, everyMs: 1500 });

function check(rows: [what: string, action: EditAction, missing: string | null][]) {
  test.each(rows)("%s", (_, action, missing) => {
    expect(missingTarget(action, HERE)).toBe(missing);
  });
}

describe("a page or a folder", () => {
  check([
    ["a page of the root is here", app("app.go_to_page:combat"), null],
    ["a folder is here", app("app.open_folder:raid"), null],
    ["a page that is not here", app("app.go_to_page:professions"), "professions"],
    ["a folder that is not here", app("app.open_folder:dungeon"), "dungeon"],
    ["a page of a folder is not one of the root", app("app.go_to_page:marks"), "marks"],
    ["a folder is not a page", app("app.go_to_page:raid"), "raid"],
    ["a page is not a folder", app("app.open_folder:menus"), "menus"],
    ["a page by its name, and not its id", app("app.go_to_page:Combat"), "Combat"],
  ]);

  test("a folder inside another is here too", () => {
    const inside: EditTemplate = {
      ...HERE,
      folders: [...HERE.folders, { id: "bosses", name: null, nameLanguage: null, afterPress: "close", parent: "raid" }],
    };
    expect(missingTarget(app("app.open_folder:bosses"), HERE)).toBe("bosses");
    expect(missingTarget(app("app.open_folder:bosses"), inside)).toBeNull();
  });

  test("it is looked for in the template that is given", () => {
    const { pages, folders } = HERE;
    const without: EditTemplate = {
      ...HERE,
      pages: pages.filter(({ place }) => place.kind === "page" && place.page === "menus"),
      folders: folders.filter(({ id }) => id !== "raid"),
    };
    expect(missingTarget(app("app.go_to_page:menus"), without)).toBeNull();
    expect(missingTarget(app("app.go_to_page:combat"), without)).toBe("combat");
    expect(missingTarget(app("app.open_folder:raid"), without)).toBe("raid");
  });
});

describe("a macro", () => {
  check([
    ["every step is here", once(key, goes("app.go_to_page:combat"), wait, goes("app.open_folder:raid")), null],
    [
      "its last step goes to a page that is not here",
      once(key, wait, goes("app.go_to_page:professions")),
      "professions",
    ],
    ["a step opens a folder that is not here", once(goes("app.open_folder:dungeon"), key), "dungeon"],
    [
      "one that is here does not hide the one that is not",
      once(goes("app.open_folder:raid"), goes("app.go_to_page:professions")),
      "professions",
    ],
    ["on a loop its steps count too", loop(key, goes("app.go_to_page:professions")), "professions"],
    ["on a loop with only keys", loop(key, wait), null],
  ]);
});

describe("what goes to no page or folder of its own needs none", () => {
  check([
    ["keys", { kind: "keys", keys: ["m"] }, null],
    ["a key held", { kind: "hold", key: "w" }, null],
    ["a key repeated", { kind: "repeat", keys: ["z"], everyMs: 120 }, null],
    ["an application", app("app.launch:discord"), null],
    ...["app.next_page", "app.prev_page", "app.back", "app.home", "app.toggle_lock", "app.quit"].map(
      (action): [string, EditAction, null] => [action, app(action), null],
    ),
    ["an action Plinth does not know", { kind: "other", action: "demo.open_map:professions" }, null],
    ["a step Plinth does not know", once(key, { kind: "other", action: "demo.open_map:professions" }), null],
  ]);
});
