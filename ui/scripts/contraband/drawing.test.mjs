// @vitest-environment node
import { existsSync, readdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

import { CLEAR, folderOf, LOOPS, PICTURES } from "./drawing.mjs";

/** The pictures of Contraband, each with its width and its height. */
const SIZES = {
  amber: [353, 112],
  "bar-back": [264, 254],
  "bar-lock-off": [264, 254],
  "bar-lock-on": [264, 254],
  "bar-mouse-off": [264, 254],
  "bar-mouse-on": [264, 254],
  "bar-quit": [264, 254],
  case: [344, 339],
  "case-tall": [344, 660],
  city: [1920, 480],
  cyan: [353, 112],
  hour: [353, 112],
  pad: [344, 339],
  "pad-tall": [344, 660],
  panel: [353, 152],
  planet: [310, 410],
  plate: [173, 112],
  red: [353, 112],
  stereo: [344, 339],
  "stereo-tall": [344, 660],
  terminal: [344, 339],
  "terminal-tall": [344, 660],
};
const PIECES = ["case", "case-tall", "pad", "pad-tall", "planet", "stereo", "stereo-tall", "terminal", "terminal-tall"];
/** The seconds of the loop of each picture that moves. The tall ones are those of the folders. */
const SECONDS = { city: 8, planet: 8, case: 6, "case-tall": 6, stereo: 4, "stereo-tall": 4 };
/** The screens under the two meters, which are of their widget. */
const GLASSES = ["amber", "cyan", "red"];
const CONTROLS = Object.keys(SIZES).filter((name) => name.startsWith("bar-"));

const TEMPLATE = fileURLToPath(new URL("../../../crates/plinth-tauri/bundled-templates/contraband/", import.meta.url));

/** The width and the height `svg` says it has. */
const sizeOf = (svg) => ["width", "height"].map((side) => Number(svg.match(new RegExp(`^<svg [^>]*?\\b${side}="(\\d+)"`))?.[1]));

test("every picture is drawn here, of its size", () => {
  expect(Object.fromEntries(Object.entries(PICTURES).map(([name, svg]) => [name, sizeOf(svg)]))).toEqual(SIZES);
});

test("every picture is in the folder of the template, and there is no other", () => {
  const places = Object.keys(SIZES).map((name) => `${GLASSES.includes(name) ? "widgets/performance-meter" : "images"}/${name}.webp`);
  // Where `render.mjs` writes each, and where each is.
  expect(Object.keys(PICTURES).map((name) => `${folderOf(name)}/${name}.webp`).sort()).toEqual(places.sort());
  const there = ["images", "widgets/performance-meter"].flatMap((folder) => (existsSync(`${TEMPLATE}${folder}`) ? readdirSync(`${TEMPLATE}${folder}`).map((file) => `${folder}/${file}`) : []));
  expect(there.filter((file) => !file.endsWith("/widget.yaml")).sort()).toEqual(places);
});

// Rust looks for the same in the source; this is what comes out of it.
test("no picture has a text, another picture or an address", () => {
  const wrong = Object.entries(PICTURES).flatMap(([name, svg]) => {
    const drawn = svg.replaceAll("http://www.w3.org/2000/svg", "");
    return ["<text", "<image", "<foreignObject", "http:", "https:", "www."].filter((one) => drawn.includes(one)).map((one) => `${name}: ${one}`);
  });
  expect(wrong).toEqual([]);
});

// What each paints is looked at in `e2e/contraband.e2e.ts`, with the browser.
test("each control has its sign, and its picture on is not the one off", () => {
  expect(CONTROLS.filter((name) => !/\bclass="(?:[^"]* )?sign[ "]/.test(PICTURES[name]))).toEqual([]);
  for (const id of ["lock", "mouse"]) expect(PICTURES[`bar-${id}-on`], id).not.toBe(PICTURES[`bar-${id}-off`]);
});

test("the pieces are the ones with the roof seen around them", () => {
  expect([...CLEAR].sort()).toEqual(PIECES);
});

test("six pictures move, each with its loop, and nothing moves in the others", () => {
  expect(LOOPS).toEqual(SECONDS);
  const moving = Object.keys(PICTURES).filter((name) => /@keyframes|<animate|<set\b/.test(PICTURES[name]));
  expect(moving.sort()).toEqual(Object.keys(SECONDS).sort());
});
