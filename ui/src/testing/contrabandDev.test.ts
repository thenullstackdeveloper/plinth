import { expect, test } from "vitest";

import type { RenderView } from "../adapters/panelApi";
import fixture from "./fixtures/reference/contraband-dev.json";

type Panel = { view: RenderView; images: Record<string, string>; looks: Record<string, string> };

/** By a pattern: without the module there is no function, and not a file of tests that does not load. */
const modules = import.meta.glob<{ contrabandDevPanel?: () => Promise<Panel> }>("./contrabandDev.ts");

/** The pictures of the template, each a `data:` URI, by their name. */
const pictures = import.meta.glob<string>("../../../crates/plinth-tauri/tests/reference/contraband-dev/images/*.webp", { query: "?inline", import: "default" });

async function panel(): Promise<Panel> {
  const module = await modules["./contrabandDev.ts"]?.();
  expect(module?.contrabandDevPanel, "no contrabandDevPanel()").toBeDefined();
  return module!.contrabandDevPanel!();
}

test("the panel of contraband for developers has its moving pictures, from the folder of the template", async () => {
  const { images } = await panel();
  const files = Object.entries<string>(fixture.files);
  expect(files.map(([, path]) => path).sort()).toEqual(["agents", "panes", "roof", "tabs"].map((name) => `images/${name}.webp`));
  for (const [id, path] of files) {
    const file = await pictures[`../../../crates/plinth-tauri/tests/reference/contraband-dev/${path}`]();
    // Not with `toBe`: when it fails it would write megabytes.
    expect(images[id] === file, `${id} is ${path}`).toBe(true);
    expect(images[id].startsWith("data:image/webp;base64,"), `${path} is inline`).toBe(true);
  }
});

test("its clock and its two meters have a reading, and the rest is as Rust draws it", async () => {
  const { view } = await panel();
  const { components } = view.view.page;
  const was = (fixture.view as unknown as RenderView).view.page.components;
  expect(components.map(({ id }) => id)).toEqual(was.map(({ id }) => id));
  const read = (id: string) => components.find((key) => key.id === id);
  expect(read("clock")?.label).toBe("21:36");
  expect(["cpu", "memory"].map((id) => read(id)?.widget?.value)).toEqual(Array(2).fill({ text: "46", unit: "percent" }));
  // Where they are here, and not in the other Contraband.
  const places = (all: typeof was) => all.map(({ id, row, col, colSpan }) => ({ id, row, col, colSpan }));
  expect(places(components)).toEqual(places(was));
  const others = (all: typeof was) => all.filter(({ id }) => !["clock", "cpu", "memory"].includes(id));
  expect(others(components)).toEqual(others(was));
});

test("every picture and every drawing the panel of contraband for developers shows is there", async () => {
  const { view, images, looks } = await panel();
  const text = JSON.stringify(view);
  const ids = [...text.matchAll(/"(?:imageId|iconId|panelBackgroundId)":"([^"]+)"/g)].map(([, id]) => id);
  expect(ids.length).toBeGreaterThan(0);
  expect(ids.filter((id) => images[id] === undefined)).toEqual([]);
  const drawn = [...text.matchAll(/"look":"([^"]+)"/g)].map(([, look]) => look);
  expect(drawn.length).toBe(2);
  expect(drawn.filter((look) => looks[look] === undefined)).toEqual([]);
});
