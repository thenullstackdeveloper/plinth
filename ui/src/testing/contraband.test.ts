import { expect, test } from "vitest";

import type { RenderView } from "../adapters/panelApi";
import fixture from "./fixtures/bundled/contraband.json";

const files: Record<string, string> = fixture.files;

/** By a pattern: without the module there is no function, and not a file of tests that does not load. */
const modules = import.meta.glob<{ contrabandPanel?: () => Promise<{ view: unknown; images: Record<string, string>; looks: Record<string, string> }> }>("./contraband.ts");

/** What the page is given of its two meters in each level, as `tests/night_shift.rs` of `plinth-tauri` writes it. */
const levels = import.meta.glob<{ levels: { ok: { id: string }[] }; images: Record<string, string> }>("./fixtures/bundled/contraband-levels.json", { import: "default" });

/** The pictures of the template, each a `data:` URI, by their name. */
const pictures = import.meta.glob<string>("../../../crates/plinth-tauri/bundled-templates/contraband/images/*.webp", { query: "?inline", import: "default" });

test("the panel of contraband has its moving pictures, from the folder of the template", async () => {
  const module = await modules["./contraband.ts"]?.();
  expect(module?.contrabandPanel, "no contrabandPanel()").toBeDefined();
  const { images } = await module!.contrabandPanel!();

  expect(Object.values(files)).toHaveLength(6);
  for (const [id, path] of Object.entries(files)) {
    const file = await pictures[`../../../crates/plinth-tauri/bundled-templates/contraband/${path}`]();
    // Not with `toBe`: when it fails it would write megabytes.
    expect(images[id] === file, `${id} is ${path}`).toBe(true);
    expect(images[id].startsWith("data:image/webp;base64,"), `${path} is inline`).toBe(true);
  }
});

test("the panel of contraband has its two meters calm, each with its reading and its screen", async () => {
  const meters = await levels["./fixtures/bundled/contraband-levels.json"]?.();
  expect(meters, "no contraband-levels.json").toBeDefined();
  const { view, images } = await (await modules["./contraband.ts"]()).contrabandPanel!();
  const { components } = (view as RenderView).view.page;
  const shown = ["cpu", "memory"].map((id) => components.find((key) => key.id === id));
  expect(shown).toEqual(meters!.levels.ok);
  expect(shown.map((key) => key?.widget?.value?.text)).toEqual(["46", "46"]);
  for (const key of shown) {
    const id = key?.imageId ?? "";
    expect(meters!.images[id], `${key?.id} has no screen`).toBeDefined();
    expect(images[id] === meters!.images[id], `the screen of ${key?.id} is ${id}`).toBe(true);
  }
});

test("every picture and every drawing the panel of contraband shows is there", async () => {
  const module = await modules["./contraband.ts"]?.();
  expect(module?.contrabandPanel, "no contrabandPanel()").toBeDefined();
  const { view, images, looks } = await module!.contrabandPanel!();
  const text = JSON.stringify(view);
  const ids = [...text.matchAll(/"(?:imageId|iconId|panelBackgroundId)":"([^"]+)"/g)].map(([, id]) => id);
  expect(ids.length).toBeGreaterThan(0);
  expect(ids.filter((id) => images[id] === undefined)).toEqual([]);
  const drawn = [...text.matchAll(/"look":"([^"]+)"/g)].map(([, look]) => look);
  expect(drawn.filter((look) => looks[look] === undefined)).toEqual([]);
});
