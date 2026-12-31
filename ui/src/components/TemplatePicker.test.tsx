import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { act, render } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import type { Reason, TemplateError, TemplateList } from "../adapters/panelApi";
import { CATALOGUES, TextsProvider } from "../texts";
import { TemplatePicker } from "./TemplatePicker";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn() }));

const list: TemplateList = {
  active: null,
  app: null,
  locked: false,
  panelOff: true,
  question: null,
  waiting: null,
  builtin: [],
  user: [],
  embedded: "Desktop",
};
const failed = (name: string): TemplateError => ({ name, message: `${name} is wrong`, original: `${name} in English` });
const said = (name: string): Reason => ({ message: `\`${name}\` did not load: ${name} is wrong`, original: `${name} in English` });

/** What Rust keeps until it is asked for. */
let kept: TemplateError[] = [];
let tell: (error: TemplateError) => void = () => {};
/** Plinth settings are listening, or not yet. */
let listening: () => void = () => {};

beforeEach(() => {
  kept = [];
  vi.mocked(invoke).mockImplementation((command: string) => {
    if (command === "list_templates") return Promise.resolve(list);
    if (command === "startup_errors") return Promise.resolve(kept.splice(0));
    return Promise.reject(new Error(`unexpected command ${command}`));
  });
  vi.mocked(listen).mockImplementation((event, handler) => {
    if (event !== "template-error") return Promise.resolve(() => {});
    tell = (payload) => handler({ event, id: 1, payload: payload as never });
    return new Promise((resolve) => (listening = () => resolve(() => {})));
  });
});

/** The settings with the panel off this computer, and what they were told to say, in order. */
async function open() {
  const onError = vi.fn<(reason: Reason | Reason[] | null) => void>();
  window.location.hash = "#settings";
  await act(async () => {
    render(
      <TextsProvider language="en">
        <TemplatePicker onError={onError} />
      </TextsProvider>,
    );
  });
  return () => onError.mock.calls.map(([reason]) => reason);
}

/** What the tray does with the panel off: Rust keeps it, and tells it. */
const failsInTheTray = (name: string) =>
  act(async () => {
    kept.push(failed(name));
    tell(failed(name));
  });

test("what failed at the start is said all at once, each with its original", async () => {
  kept = [failed("raid"), failed("launchers.json")];
  const says = await open();
  await act(async () => listening());
  expect(says()).toEqual([[said("raid"), said("launchers.json")]]);
  expect(kept).toEqual([]);
});

test("one of the tray that comes first does not take the place of those of the start", async () => {
  kept = [failed("launchers.json")];
  const says = await open();
  await failsInTheTray("raid");
  await act(async () => listening());
  expect(says()).toEqual([[said("launchers.json"), said("raid")]]);
});

test("one that was said already is not said alone when it is told", async () => {
  kept = [failed("launchers.json"), failed("raid")];
  const says = await open();
  await act(async () => listening());
  await act(async () => tell(failed("raid")));
  expect(says()).toHaveLength(1);
  // The same one failing again is.
  await failsInTheTray("raid");
  expect(says().at(-1)).toEqual([said("raid")]);
});

test("one that was not deleted is said to be so, and not that it did not load", async () => {
  const { deleteOne, stillUsed } = CATALOGUES.en.library;
  // Where it was, and gone with an application that still has it.
  for (const deleting of [[], ["Enshrouded", "Discord"]]) {
    const undeleted: TemplateError = { ...failed("raid"), deleting };
    kept = [failed("launchers.json"), undeleted];
    const says = await open();
    await act(async () => listening());
    const still = deleting.length === 0 ? "" : `${stillUsed(deleting)} `;
    const wanted = { message: `${deleteOne("`raid`")}: ${still}raid is wrong`, original: "raid in English" };
    expect(says()).toEqual([[said("launchers.json"), wanted]]);
    // And when it is told with the settings open again, as Rust keeps it and tells it.
    await act(async () => {
      kept.push(undeleted);
      tell(undeleted);
    });
    expect(says().at(-1)).toEqual([wanted]);
  }
});

test("it hears only what is told to its window", async () => {
  await open();
  expect(listen).toHaveBeenCalledWith("template-error", expect.any(Function), { target: "settings" });
});
