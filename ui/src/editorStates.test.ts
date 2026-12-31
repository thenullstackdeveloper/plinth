import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";

import { checkEdit, type EditFace, type EditProblem, type EditTemplate, lookEdit, type LooksDto, saveEdit } from "./adapters/panelApi";
import { changedFace } from "./buttonStates";
import { lookOf, NO_LOOK, settled, withColour } from "./look";
import { changeButton } from "./store/editorStore";
import shared from "./testing/fixtures/editor-states.json" with { type: "json" };

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => null) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

/**
 * What the window sends of a draft with states, and what Rust answers to it: `what_the_page_asks_of_a_state_is_answered_as_it_reads_it`
 * in crates/plinth-tauri/src/editor.rs writes it, and reads each draft as its commands do.
 */
type Asked = {
  name: string;
  draft: EditTemplate;
  looks: LooksDto;
  problem: EditProblem | null;
  written: unknown[] | null;
  pictures: Record<string, string>;
};
const { opened, asked } = shared as unknown as { opened: EditTemplate; asked: Asked[] };
const askedFor = (name: string): Asked => {
  const found = asked.find((one) => one.name === name);
  if (found === undefined) throw new Error(`nothing is asked as «${name}»`);
  return found;
};

const TEXT = "color.button.text.rest";
const keys = (one: string) => ({ kind: "keys", keys: [one] }) as const;
const key = (one: string) => ({ ...keys(one), keys: [one], holdMs: null });
/** The template that was opened, with `its` in the state `face` of the button `id`. */
const changed = (id: string, face: number, its: Partial<EditFace>): EditTemplate =>
  changeButton(opened, id, (button) => changedFace(button, face, its));

/** Each draft, as the card makes it. */
const MADE: Record<string, () => EditTemplate> = {
  "as it is": () => opened,
  "another key when it is on": () => changed("light", 0, { tap: { kind: "keys", keys: ["shift+l"] } }),
  "the keys and the name of the button again": () => changed("light", 0, { tap: null, label: null }),
  "a macro and a name when it is off": () =>
    changed("door", 1, { tap: { kind: "steps", steps: [key("c"), { kind: "wait", ms: 50 }, key("k")] }, label: "Locked" }),
  "another look over that of the button": () =>
    changed("light", 0, { look: withColour({ ...NO_LOOK, tone: "warning" }, TEXT, "#101010") }),
  "a text that reads badly in a state": () =>
    changed("door", 0, { look: withColour({ ...NO_LOOK, tone: "success" }, TEXT, "#30323c") }),
  "a picture of its own": () => changed("door", 0, { look: { ...NO_LOOK, tone: "success", image: { kind: "new", id: 7 } } }),
  "past a limit": () =>
    changed("load", 0, { label: "Hot", look: { ...NO_LOOK, tone: "danger", icon: { kind: "named", name: "lucide:flame" } } }),
  "a macro that takes too long": () =>
    changed("door", 1, { tap: { kind: "steps", steps: [key("m"), { kind: "wait", ms: 2000 }, { kind: "wait", ms: 1100 }, key("n")] } }),
};

test("every draft that is asked of Rust is one the window makes", () => {
  expect(asked.map(({ name }) => name)).toEqual(Object.keys(MADE));
});

test.each(Object.keys(MADE))("it is sent as Rust reads it: %s", async (name) => {
  const draft = MADE[name]();
  await lookEdit("mine.yaml", 3, 2, draft);
  await checkEdit("mine.yaml", 3, 2, draft);
  await saveEdit("mine.yaml", 3, 2, draft, false, null);
  // Through the text it crosses as, where what is not there is not the same as null.
  const sent = vi.mocked(invoke).mock.calls.map(([cmd, args]) => [cmd, JSON.parse(JSON.stringify(args)).draft]);
  vi.mocked(invoke).mockClear();
  const wanted = askedFor(name).draft;
  expect(sent).toEqual([["look_edit", wanted], ["check_edit", wanted], ["save_edit", wanted]]);
});

test("a problem in a state says which, by its place in the draft", () => {
  const { problem, draft } = askedFor("a macro that takes too long");
  expect(problem).toMatchObject({ reason: "template", button: "door", face: 1 });
  const door = draft.buttons.find(({ id }) => id === problem?.button);
  expect(door?.faces[problem?.face ?? -1].value).toBe("off");
});

test("how a button looks in each state is found by its place in the draft", () => {
  const { looks, draft } = askedFor("another look over that of the button");
  const light = draft.buttons.find(({ id }) => id === "light");
  const [off, on] = [lookOf(looks, "light"), lookOf(looks, "light", 0)];
  expect(off?.vars["--plinth-color-button-border"]).toBe(light?.look.style["color.button.border"]);
  expect(on?.vars["--plinth-color-button-text-rest"]).toBe("#101010");
  // Its icon follows its text, though the button has a colour for it.
  expect(on?.vars["--plinth-color-button-icon-rest"]).toBe("#101010");
  expect(off?.vars["--plinth-color-button-icon-rest"]).toBe("#ffeeaa");
  expect(on?.failures.map(({ foreground }) => foreground)).toContain(TEXT);
  expect(off?.failures.map(({ foreground }) => foreground)).not.toContain(TEXT);
});

test("once it is saved the picture of a state is its file", () => {
  const { draft, pictures } = askedFor("a picture of its own");
  const door = settled(draft, pictures).buttons.find(({ id }) => id === "door");
  expect(door?.faces.map(({ look }) => look.image)).toEqual([{ kind: "file", path: "images/fire.svg" }, null]);
});
