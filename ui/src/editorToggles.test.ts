import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";

import {
  checkEdit,
  type EditAction,
  type EditButton,
  type EditFace,
  type EditProblem,
  type EditTemplate,
  type Look,
  lookEdit,
  type LooksDto,
  saveEdit,
} from "./adapters/panelApi";
import { changedFace, withTap } from "./buttonStates";
import { lookOf, NO_LOOK, withColour } from "./look";
import { changeButton } from "./store/editorStore";
import shared from "./testing/fixtures/editor-toggles.json" with { type: "json" };

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => null) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

/**
 * What the window sends of the lock and of the mouse button, and what Rust answers to it:
 * `what_the_page_asks_of_the_lock_is_answered_as_it_reads_it` in crates/plinth-tauri/src/editor.rs writes it, and
 * reads each draft as its commands do.
 */
type Asked = { name: string; draft: EditTemplate; looks: LooksDto; problem: EditProblem | null; written: unknown[] | null };
const { opened, asked } = shared as unknown as { opened: EditTemplate; asked: Asked[] };
const askedFor = (name: string): Asked => {
  const found = asked.find((one) => one.name === name);
  if (found === undefined) throw new Error(`nothing is asked as «${name}»`);
  return found;
};
const buttonOf = (template: EditTemplate, id: string): EditButton => {
  const found = template.buttons.find((button) => button.id === id);
  if (found === undefined) throw new Error(`there is no \`${id}\``);
  return found;
};

const [TEXT, REST, BORDER] = ["color.button.text.rest", "color.button.background.rest", "color.button.border"];
const app = (action: string): EditAction => ({ kind: "app", action });
const NEW = { kind: "new", id: 7 } as const;
/** The template that was opened, with `its` in the state `face` of the button `id`, and before that `look` in the button. */
const changed = (id: string, face: number, its: Partial<EditFace>, look: Partial<Look> = {}): EditTemplate =>
  changeButton(opened, id, (button) => changedFace({ ...button, look: { ...button.look, ...look } }, face, its));
const ONLY_ITS_IMAGE: Partial<Look> = { icon: null, image: NEW, hideLabel: true };

/** Each draft, as the card makes it. */
const MADE: Record<string, () => EditTemplate> = {
  "as it is": () => opened,
  "a picture when it is on": () => changed("lock", 0, { look: { ...NO_LOOK, image: NEW } }),
  "a tone and a colour when it is on, on a page": () =>
    changed("page_lock", 0, { look: withColour({ ...NO_LOOK, tone: "info" }, TEXT, "#101010") }),
  "an icon when it is on, and the rest of the button": () =>
    changed("page_lock", 0, { look: { ...NO_LOOK, icon: { kind: "named", name: "lucide:lock" } } }),
  "no name when it is on": () => changed("lock", 0, { label: "" }),
  "the last thing it had goes": () => changed("mouse", 0, { look: NO_LOOK }),
  "one of the two it writes has nothing left": () => changed("both", 1, { look: NO_LOOK }),
  "only a picture, the same one when it is on": () => changed("lock", 0, {}, ONLY_ITS_IMAGE),
  "only a picture, and a border when it is on": () =>
    changed("lock", 0, { look: withColour(NO_LOOK, BORDER, "#ffffff") }, ONLY_ITS_IMAGE),
  "a text that reads badly when it is on": () =>
    changed("lock", 0, { look: withColour(withColour(NO_LOOK, TEXT, "#3a3d4f"), REST, "#30323c") }),
  "the mouse in place of the lock": () => changeButton(opened, "mouse", (one) => withTap(one, app("app.toggle_lock"))),
  "a key in place of the mouse": () => changeButton(opened, "mouse", (one) => withTap(one, { kind: "keys", keys: ["k"] })),
  "a button that quits in place of one with both": () => changeButton(opened, "both", (one) => withTap(one, app("app.quit"))),
  "a new one with how it is on": () => {
    // As the store makes a new one, once it has a name.
    const bare: EditButton = {
      ...buttonOf(opened, "map"),
      ...{ id: "button_1", row: 1, col: 1, label: "Fishing", tap: null, look: NO_LOOK },
    };
    const on = { look: { ...NO_LOOK, tone: "success" } };
    return { ...opened, buttons: [...opened.buttons, changedFace(withTap(bare, app("app.toggle_lock")), 0, on)] };
  },
  "a copy with another one": () => {
    const copy: EditButton = { ...buttonOf(opened, "mouse"), id: "button_1", copyOf: "mouse", row: 2 };
    return { ...opened, buttons: [...opened.buttons, changedFace(copy, 0, { look: { ...NO_LOOK, tone: "group-2" } })] };
  },
  "keys when it is on": () => changed("lock", 0, { tap: { kind: "keys", keys: ["k"] } }),
};

/** The window does not offer it: only the answer to it is looked at. */
const NEVER_ASKED = "keys when it is on";

test("every draft that is asked of Rust is one the window makes", () => {
  expect(asked.map(({ name }) => name)).toEqual(Object.keys(MADE));
});

test.each(Object.keys(MADE).filter((name) => name !== NEVER_ASKED))("it is sent as Rust reads it: %s", async (name) => {
  const draft = MADE[name]();
  await lookEdit("mine.yaml", 3, 2, draft);
  await checkEdit("mine.yaml", 3, 2, draft);
  await saveEdit("mine.yaml", 3, 2, draft, false, null);
  const sent = vi.mocked(invoke).mock.calls.map(([cmd, args]) => [cmd, JSON.parse(JSON.stringify(args)).draft]);
  vi.mocked(invoke).mockClear();
  const wanted = askedFor(name).draft;
  expect(sent).toEqual([["look_edit", wanted], ["check_edit", wanted], ["save_edit", wanted]]);
});

test("Rust takes them all but that one, and says that it is of on", () => {
  for (const { name, problem, written } of asked) {
    if (name === NEVER_ASKED) expect(problem).toMatchObject({ reason: "template", button: "lock", face: 0 });
    else expect([problem, written === null], name).toEqual([null, false]);
  }
});

test("how it looks while it is on is there before it is written, by the place it will have", () => {
  const { looks } = askedFor("as it is");
  const [off, on] = [lookOf(looks, "lock"), lookOf(looks, "lock", 0)];
  expect(on).toBeDefined();
  expect(on?.vars["--plinth-color-button-background-rest"]).not.toBe(off?.vars["--plinth-color-button-background-rest"]);
  expect(lookOf(looks, "map", 0), "and of no other button").toBeUndefined();
});

test("that it will not be noticed is said only of on, and only when nothing of it is seen", () => {
  const told = asked.flatMap(({ name, looks }) =>
    looks.buttons.filter(({ sameWhenOn }) => sameWhenOn).map(({ button, face }) => [name, button, face]),
  );
  expect(told).toEqual([["only a picture, the same one when it is on", "lock", 0]]);
});
