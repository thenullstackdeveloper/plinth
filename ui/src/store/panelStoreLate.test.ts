import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";

import type { RenderView } from "../adapters/panelApi";
import { component, viewWith } from "../testing/views";
import { usePanelStore } from "./panelStore";

// What brings the view of the panel may be answered in any order: a template that was loaded meanwhile stays, and a
// press that takes its time does not stop what is read.

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

type Asked = { cmd: string; answer: (view: RenderView | null) => void };
let asked: Asked[];
const store = () => usePanelStore.getState();
const taken = () => new Promise((done) => setTimeout(done, 0));
const saying = (label: string, generation = 1): RenderView => ({ ...viewWith([[component("a", label)]]), generation });
const label = () => store().view?.view.page.components[0].label;
/** Answers what is still asked, in order, with `view`. */
const rest = async (view: RenderView) => {
  while (asked.length > 0) {
    asked.shift()!.answer(view);
    await taken();
  }
};

beforeEach(() => {
  asked = [];
  vi.mocked(invoke).mockReset();
  vi.mocked(invoke).mockImplementation((cmd: string) =>
    ["template_images", "widget_looks"].includes(cmd)
      ? Promise.resolve({})
      : new Promise((answer) => asked.push({ cmd, answer: answer as Asked["answer"] })),
  );
  usePanelStore.setState({ ...usePanelStore.getInitialState(), view: saying("before") }, true);
});

test("a template that was loaded stays, though a press on the one before is answered around it", async () => {
  for (const isPressFirst of [true, false]) {
    usePanelStore.setState({ view: saying("before") });
    void store().load();
    await vi.waitFor(() => expect(asked).toHaveLength(1));
    void store().press("a", "root/p0");
    const [load, press] = asked.splice(0);
    const answers = [() => press.answer(saying("pressed")), () => load.answer(saying("another", 2))];
    for (const answer of isPressFirst ? answers : answers.reverse()) {
      answer();
      await taken();
    }
    expect(label(), String(isPressFirst)).toBe("another");
    await rest(saying("another", 2));
    expect(label()).toBe("another");
  }
});

test("what is read while a press is on its way is shown, and read once more after it", async () => {
  void store().press("a", "root/p0");
  const [press] = asked.splice(0);
  void store().refresh();
  asked.shift()!.answer(saying("10:01"));
  await taken();
  expect(label()).toBe("10:01");
  press.answer(saying("10:00"));
  await taken();
  expect(asked.map(({ cmd }) => cmd)).toEqual(["render_state"]);
  await rest(saying("10:01"));
  expect(label()).toBe("10:01");
  expect(asked).toEqual([]);
});

test("one thing at a time asks for nothing more", async () => {
  void store().press("a", "root/p0");
  asked.shift()!.answer(saying("pressed"));
  await taken();
  void store().refresh();
  asked.shift()!.answer(saying("read"));
  await taken();
  expect([label(), asked]).toEqual(["read", []]);
});

// The ids of the images start again with each template that is loaded: those of one say nothing of another's.

const [BEFORE, NEWER] = ["data:image/png;base64,AAAA", "data:image/png;base64,BBBB"];
const imageOnScreen = () => store().images.t1i0;

/** Rust with a template of its own images on the panel, and what `render_state` is asked, to be answered by hand. */
function withImages() {
  const rust = { image: BEFORE };
  vi.mocked(invoke).mockImplementation((cmd: string) =>
    cmd === "widget_looks"
      ? Promise.resolve({})
      : cmd === "template_images"
        ? Promise.resolve({ t1i0: rust.image })
        : new Promise((answer) => asked.push({ cmd, answer: answer as Asked["answer"] })),
  );
  return rust;
}

test("of two templates loaded one after the other, the images are those of the one that stays", async () => {
  for (const isLastFirst of [true, false]) {
    asked = [];
    usePanelStore.setState({ view: saying("before"), images: {} });
    const rust = withImages();
    void store().load();
    await vi.waitFor(() => expect(asked).toHaveLength(1));
    rust.image = NEWER;
    void store().load();
    await vi.waitFor(() => expect(asked).toHaveLength(2));
    const [first, last] = asked.splice(0);
    const answers = [() => last.answer(saying("newer", 3)), () => first.answer(saying("older", 2))];
    for (const answer of isLastFirst ? answers : answers.reverse()) {
      answer();
      await taken();
    }
    expect([label(), imageOnScreen()], `the last one is answered ${isLastFirst ? "first" : "last"}`).toEqual(["newer", NEWER]);
    await rest(saying("newer", 3));
    expect([label(), imageOnScreen()]).toEqual(["newer", NEWER]);
  }
});

test("a view that is asked for again after two loads comes with its images", async () => {
  const rust = withImages();
  // The template changes between the images of the first load and its view, which is then of the newer one.
  void store().load();
  await vi.waitFor(() => expect(asked).toHaveLength(1));
  rust.image = NEWER;
  void store().load();
  await vi.waitFor(() => expect(asked).toHaveLength(2));
  const [first, last] = asked.splice(0);
  last.answer(saying("newer", 2));
  await taken();
  first.answer(saying("newer", 2));
  await taken();
  await rest(saying("newer", 2));
  expect([label(), imageOnScreen()]).toEqual(["newer", NEWER]);
});

test("a load whose view is not shown, for that of a press after it, still leaves its images", async () => {
  const rust = withImages();
  rust.image = NEWER;
  usePanelStore.setState({ images: { t1i0: BEFORE } });
  void store().load();
  await vi.waitFor(() => expect(asked).toHaveLength(1));
  void store().press("a", "root/p0");
  const [load, press] = asked.splice(0);
  press.answer(saying("pressed", 2));
  await taken();
  load.answer(saying("loaded", 2));
  await taken();
  await rest(saying("pressed", 2));
  expect([label(), imageOnScreen()]).toEqual(["pressed", NEWER]);
});

test("the images of a load that is late are left out with its view, and come with the one asked for after", async () => {
  const rust = withImages();
  usePanelStore.setState({ view: saying("before"), images: {} });
  void store().load();
  await vi.waitFor(() => expect(asked).toHaveLength(1));
  void store().press("a", "root/p0");
  const [load, press] = asked.splice(0);
  // The template changed after that load, and the press is answered with the newer one.
  rust.image = NEWER;
  press.answer(saying("newer", 3));
  await taken();
  load.answer(saying("older", 2));
  await taken();
  expect([label(), imageOnScreen()], "neither of the older one").toEqual(["newer", undefined]);
  await rest(saying("newer", 3));
  expect([label(), imageOnScreen()]).toEqual(["newer", NEWER]);
});
