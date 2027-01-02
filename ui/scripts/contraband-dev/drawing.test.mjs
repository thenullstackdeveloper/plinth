// @vitest-environment node
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

import { PICTURES as CONTRABAND } from "../contraband/drawing.mjs";
import { CLEAR, LOOPS, PICTURES } from "./drawing.mjs";

/** The size of those whose place is agreed on: the roof, the piece of each folder and the controls of the sidebar. */
const SIZES = {
  roof: [1920, 480],
  agents: [353, 231],
  spaces: [353, 231],
  tabs: [353, 231],
  panes: [353, 231],
  ...Object.fromEntries(["back", "lock-off", "lock-on", "mouse-off", "mouse-on", "quit"].map((name) => [`bar-${name}`, [264, 254]])),
};
const DIGITS = [1, 2, 3, 4, 5, 6, 7, 8, 9].map((digit) => `digit-${digit}`);
/** The seconds of the loop of each picture that moves. */
const SECONDS = { roof: 8, agents: 8, tabs: 4, panes: 2 };

const CRATE = "../../../crates/plinth-tauri/";
const TEMPLATE = fileURLToPath(new URL(`${CRATE}tests/reference/contraband-dev/`, import.meta.url));
const BUILT_IN = fileURLToPath(new URL(`${CRATE}bundled-templates/contraband/`, import.meta.url));

/** What each picture is drawn with: some are those of Contraband. */
const DRAWN = { ...CONTRABAND, ...PICTURES };

/** The width and the height `svg` says it has. */
const sizeOf = (svg) => ["width", "height"].map((side) => Number(svg?.match(new RegExp(`^<svg [^>]*?\\b${side}="(\\d+)"`))?.[1]));

/** The pictures of its folder and of that of its widget, by their path. */
const files = () =>
  ["images", "widgets/performance-meter"].flatMap((folder) => readdirSync(`${TEMPLATE}${folder}`).map((file) => `${folder}/${file}`)).filter((file) => file.endsWith(".webp"));
const nameOf = (file) => file.replace(/^.*\/|\.webp$/g, "");

test("the roof, the pieces and the controls are drawn of their size, and there is a drawing for each number", () => {
  expect(Object.fromEntries(Object.keys(SIZES).map((name) => [name, sizeOf(DRAWN[name])]))).toEqual(SIZES);
  expect(DIGITS.filter((name) => PICTURES[name] === undefined)).toEqual([]);
  expect(new Set(DIGITS.map((name) => PICTURES[name])).size, "two numbers are the same drawing").toBe(DIGITS.length);
});

test("every picture of the folder is drawn here or is a file of Contraband, and every drawing is there", () => {
  const there = files();
  const foreign = there.filter((file) => {
    if (PICTURES[nameOf(file)] !== undefined) return false;
    const same = `${BUILT_IN}${file}`;
    return !existsSync(same) || !readFileSync(same).equals(readFileSync(`${TEMPLATE}${file}`));
  });
  expect(foreign, "neither drawn here nor of Contraband").toEqual([]);
  const names = there.map(nameOf);
  expect(Object.keys(PICTURES).filter((name) => !names.includes(name)), "drawn, and no file").toEqual([]);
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
test("the pieces and the numbers are seen through, and the roof is not", () => {
  expect(CLEAR).toEqual(expect.arrayContaining(["agents", "spaces", "tabs", "panes", ...DIGITS]));
  expect(CLEAR).not.toContain("roof");
});

test("four pictures move, each with its loop, and nothing moves in the others", () => {
  expect(LOOPS).toEqual(SECONDS);
  const moving = Object.keys(PICTURES).filter((name) => /@keyframes|<animate|<set\b/.test(PICTURES[name]));
  expect(moving.sort()).toEqual(Object.keys(SECONDS).sort());
});
