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
    cmd === "template_images" ? Promise.resolve({}) : new Promise((answer) => asked.push({ cmd, answer: answer as Asked["answer"] })),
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
