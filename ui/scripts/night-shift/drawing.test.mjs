// @vitest-environment node
import { createHash } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

import { folderOf, LOOPS, PICTURES } from "./drawing.mjs";

/**
 * The controls of the sidebar of Night Shift: a push button, a key, a lever and a lid, as they were
 * chosen. The SHA-256 of each file, as `render.mjs` writes it with `cwebp` 1.6.0.
 */
const CONTROLS = {
  "bar-back": "a69cee327e180e49cc5ff0c5ee5ab8390ab64258f9a6d132da2efca43adb82fd",
  "bar-lock-off": "79961f67784510ede66a6878ab847ae97902ef0dd9e2a2b5280a8f869533be61",
  "bar-lock-on": "37b0068a31a67d44d24b42a18431e4c4e8849cc9e2a2767f7e7e1f74dc4dcb4a",
  "bar-mouse-off": "1a70fe029f5986fe0df8cd6a084530ebf5f76e34c682a760a5fed89b368b88ac",
  "bar-mouse-on": "ddcdd01d62a09f83e0e027e104f43c4d922ef60930dbf63bcd6ed37c54df10c8",
  "bar-quit": "47d8f386666325da49d900ecaeeccef884b87c133d4c80dfee453ed3e2c7edec",
};

const IMAGES = fileURLToPath(new URL("../../../crates/plinth-tauri/bundled-templates/desktop/images/", import.meta.url));

test("the controls of the bar are the ones that were chosen, byte by byte", () => {
  const are = Object.keys(CONTROLS).map((name) => {
    const file = `${IMAGES}${name}.webp`;
    return [name, existsSync(file) ? createHash("sha256").update(readFileSync(file)).digest("hex") : "is not there"];
  });
  expect(Object.fromEntries(are)).toEqual(CONTROLS);
});

// What each paints is looked at in `e2e/panel.e2e.ts`, with the browser.
test("the controls of the bar are drawn here, each with its sign, and stand still", () => {
  const wrong = Object.keys(CONTROLS).flatMap((name) => {
    const svg = PICTURES[name];
    if (svg === undefined) return [`${name} is not drawn`];
    return [
      /^<svg [^>]*width="246" height="297"/.test(svg) ? [] : `${name} is of another size`,
      svg.includes('class="sign"') ? [] : `${name} has no sign`,
      /<animate|@keyframes/.test(svg) || Object.hasOwn(LOOPS, name) ? `${name} moves` : [],
    ].flat();
  });
  expect(wrong).toEqual([]);
});

const METER = fileURLToPath(new URL("../../../crates/plinth-tauri/bundled-templates/desktop/widgets/performance-meter/", import.meta.url));

// Those of the two meters are in the folder of their widget, and nothing is left where they were.
test("every picture that is drawn is in the template, once, and is written there", () => {
  const places = Object.fromEntries(
    Object.keys(PICTURES).map((name) => [name, Object.entries({ images: IMAGES, meter: METER }).filter(([, folder]) => existsSync(`${folder}${name}.webp`)).map(([place]) => place)]),
  );
  expect(places).toEqual(Object.fromEntries(Object.keys(PICTURES).map((name) => [name, [["green", "red"].includes(name) ? "meter" : "images"]])));
  const render = readFileSync(fileURLToPath(new URL("./render.mjs", import.meta.url)), "utf8");
  expect(render, "render.mjs would write them where nobody looks").toContain("widgets/performance-meter");
});

test("each picture is where its folder says", () => {
  const template = fileURLToPath(new URL("../../../crates/plinth-tauri/bundled-templates/desktop/", import.meta.url));
  expect(Object.keys(PICTURES).filter((name) => !existsSync(`${template}${folderOf(name)}/${name}.webp`))).toEqual([]);
});

test("they are saved with the tools every drawing has", () => {
  const render = readFileSync(fileURLToPath(new URL("./render.mjs", import.meta.url)), "utf8");
  // Without the whole file in what it says when it fails.
  expect(render.includes('from "../template-pictures/encode.mjs"'), "render.mjs does not use encode.mjs").toBe(true);
});
