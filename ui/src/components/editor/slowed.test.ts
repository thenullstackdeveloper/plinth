import { act, renderHook } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";

import type { EditorImage } from "../../adapters/panelApi";
import { useSlowed } from "./slowed";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

type Asked = { args: unknown; answer: (made: Record<string, string>) => void; fail: () => void };
let asked: Asked[] = [];

beforeEach(() => {
  asked = [];
  vi.mocked(invoke).mockImplementation(
    (_, args) => new Promise((answer, reject) => asked.push({ args, answer: answer as Asked["answer"], fail: () => reject(new Error("gone")) })),
  );
});

const moves = (uri: string): EditorImage => ({ uri, mask: false, still: "still" });

type Props = { key?: string; drawings: Record<string, EditorImage>; wanted?: boolean };
const slowed = (initialProps: Props) =>
  renderHook(({ key = "a/", drawings, wanted = true }: Props) => useSlowed({ key, revision: 3 }, drawings, wanted), { initialProps });

test("only those that move are asked for, once each, while they are wanted", async () => {
  // One just saved has two names.
  const drawings = { "new:1": moves("fire"), "img/fire.webp": moves("fire"), "img/plain.png": { uri: "plain", mask: false } };
  const { result, rerender } = slowed({ drawings, wanted: false });
  expect(asked).toEqual([]);
  rerender({ drawings });
  expect(asked.map(({ args }) => args)).toEqual([{ key: "a/", revision: 3, pictures: ["img/fire.webp"] }]);
  await act(async () => asked[0].answer({ "img/fire.webp": "slow fire" }));
  expect([...result.current]).toEqual([["fire", "slow fire"]]);
  rerender({ drawings: { ...drawings, "img/water.webp": moves("water") } });
  expect(asked.slice(1).map(({ args }) => args)).toEqual([{ key: "a/", revision: 3, pictures: ["img/water.webp"] }]);
});

test("an answer that comes late is of no picture of another template with the same name", async () => {
  const { result, rerender } = slowed({ drawings: { "img/a.webp": moves("one") } });
  rerender({ key: "b/", drawings: { "img/a.webp": moves("other") } });
  await act(async () => asked[1].answer({ "img/a.webp": "slow other" }));
  await act(async () => asked[0].answer({ "img/a.webp": "slow one" }));
  expect(result.current.get("other")).toBe("slow other");
});

test("one that could not be had is asked for again with the next change", async () => {
  const drawings = { "img/a.webp": moves("one") };
  const { result, rerender } = slowed({ drawings });
  await act(async () => asked[0].fail());
  expect(result.current.size).toBe(0);
  rerender({ drawings: { ...drawings } });
  expect(asked).toHaveLength(2);
});
