import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";

import { areReadsPending, onReadsEnded, read } from "./reads";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

test("nothing is left to come once every answer is there, whatever it is", async () => {
  const ends: (() => void)[] = [];
  vi.mocked(invoke).mockImplementation(
    (command) => new Promise((resolve, reject) => ends.push(() => (command === "bad" ? reject("no") : resolve(command)))),
  );
  const ended = vi.fn();
  const stop = onReadsEnded(ended);
  expect(areReadsPending()).toBe(false);

  const [good, bad] = [read("good", { key: "a" }), read("bad")];
  expect(vi.mocked(invoke).mock.calls).toEqual([["good", { key: "a" }], ["bad"]]);
  expect(areReadsPending()).toBe(true);
  ends[0]();
  await expect(good).resolves.toBe("good");
  expect(areReadsPending()).toBe(true);
  expect(ended).not.toHaveBeenCalled();
  ends[1]();
  await expect(bad).rejects.toBe("no");
  expect(areReadsPending()).toBe(false);
  expect(ended).toHaveBeenCalledOnce();

  stop();
  const last = read("good");
  ends[2]();
  await last;
  expect(ended).toHaveBeenCalledOnce();
});
