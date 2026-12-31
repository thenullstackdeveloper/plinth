import { act, renderHook } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";

import type { EditorImage, PictureCopy } from "../../adapters/panelApi";
import { useCopies } from "./copies";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

type Asked = { cmd: string; args: unknown; answer: (made: Record<string, string>) => void; fail: () => void };
let asked: Asked[] = [];

beforeEach(() => {
  asked = [];
  vi.mocked(invoke).mockImplementation(
    (cmd, args) => new Promise((answer, reject) => asked.push({ cmd, args, answer: answer as Asked["answer"], fail: () => reject(new Error("gone")) })),
  );
});

const moves = (uri: string): EditorImage => ({ uri, mask: false, moves: true });

type Props = { key?: string; drawings: Record<string, EditorImage>; copy?: PictureCopy | null };
const copied = (initialProps: Props) =>
  renderHook(({ key = "a/", drawings, copy = "balanced" }: Props) => useCopies({ key, revision: 3 }, drawings, copy), { initialProps });

test("only those that move are asked for, once each, while they are wanted", async () => {
  // One just saved has two names.
  const drawings = { "new:1": moves("fire"), "img/fire.webp": moves("fire"), "img/plain.png": { uri: "plain", mask: false } };
  const { result, rerender } = copied({ drawings, copy: null });
  expect(asked).toEqual([]);
  rerender({ drawings });
  expect(asked.map(({ args }) => args)).toEqual([{ key: "a/", revision: 3, pictures: ["img/fire.webp"] }]);
  await act(async () => asked[0].answer({ "img/fire.webp": "slow fire" }));
  expect([...result.current]).toEqual([["fire", "slow fire"]]);
  rerender({ drawings: { ...drawings, "img/water.webp": moves("water") } });
  expect(asked.slice(1).map(({ args }) => args)).toEqual([{ key: "a/", revision: 3, pictures: ["img/water.webp"] }]);
});

test("an answer that comes late is of no picture of another template with the same name", async () => {
  const { result, rerender } = copied({ drawings: { "img/a.webp": moves("one") } });
  rerender({ key: "b/", drawings: { "img/a.webp": moves("other") } });
  await act(async () => asked[1].answer({ "img/a.webp": "slow other" }));
  await act(async () => asked[0].answer({ "img/a.webp": "slow one" }));
  expect(result.current.get("other")).toBe("slow other");
});

test("one that has no copy is its own, and is not asked for again", async () => {
  const drawings = { "img/a.webp": moves("one") };
  const { result, rerender } = copied({ drawings, copy: "still" });
  await act(async () => asked[0].answer({}));
  expect([...result.current]).toEqual([["one", "one"]]);
  rerender({ drawings: { ...drawings }, copy: "still" });
  expect(asked).toHaveLength(1);
});

test("one that could not be had is asked for again with the next change", async () => {
  const drawings = { "img/a.webp": moves("one") };
  const { result, rerender } = copied({ drawings });
  await act(async () => asked[0].fail());
  expect(result.current.size).toBe(0);
  rerender({ drawings: { ...drawings } });
  expect(asked).toHaveLength(2);
});

test("the still ones and the slowed ones are asked for apart, each only while it is drawn", async () => {
  const drawings = { "img/a.webp": moves("one") };
  const { result, rerender } = copied({ drawings, copy: "still" });
  expect(asked.map(({ cmd }) => cmd)).toEqual(["still_pictures"]);
  expect(result.current.size, "until it comes it is as it was").toBe(0);
  // Another choice before it comes: it is not shown for the other one.
  rerender({ drawings, copy: "balanced" });
  expect(asked.map(({ cmd }) => cmd)).toEqual(["still_pictures", "slowed_pictures"]);
  await act(async () => asked[0].answer({ "img/a.webp": "one, still" }));
  expect(result.current.size).toBe(0);
  await act(async () => asked[1].answer({ "img/a.webp": "one, slowed" }));
  expect([...result.current]).toEqual([["one", "one, slowed"]]);
  rerender({ drawings, copy: null });
  expect(result.current.size).toBe(0);
  // Back, it is there: it is not made again.
  rerender({ drawings, copy: "still" });
  expect([...result.current]).toEqual([["one", "one, still"]]);
  expect(asked).toHaveLength(2);
});
