import { spawn } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { availableParallelism, constants, setPriority } from "node:os";
import { join } from "node:path";

import { expect, test as base } from "@playwright/test";

import { paceScript } from "../../scripts/radar-pace.mjs";
import { momentsOf } from "../moments.ts";
import { dotsIn, isRed } from "../radar.ts";
import { DATA_ROOT, shot, startPlinth } from "./plinth.mjs";
import { click } from "./windows.mjs";

/** The radar of the processor, which types a key, and that of the memory, which only shows, with nothing that moves beside them. */
const METERS = `schema_version: "1.0"
metadata: { game: "Desktop", version: "meters", author: "plinth" }
grid: { rows: 1, cols: 2 }
pages:
  - id: main
    components:
      - { id: cpu, position: { row: 0, col: 0 }, keys: "m", label: "CPU", widget: { name: performance-meter, look: radar } }
      - { id: memory, position: { row: 0, col: 1 }, label: "RAM", widget: { name: performance-meter, look: radar, params: { measure: memory } } }
sidebar: { default_side: right, components: [] }
`;

/** The alarm of the processor, as Performance Meter brings it. */
const ALARM = 80;
/** The limit of what the test says of a reading, which comes every two seconds. */
const READ = { timeout: 6_000 };
/** The limit of what depends on what else the computer is doing. */
const SETTLES = { timeout: 90_000 };

/** The real panel with `METERS`, which writes its keys down instead of sending them. */
const test = base.extend({
  /** What its page runs before anything of its own. */
  script: [undefined, { option: true }],
  // Playwright reads the first parameter: it has to be a pattern.
  plinth: async ({ script }, use) => {
    const dir = mkdtempSync(join(DATA_ROOT, "meters-"));
    const template = join(dir, "meters");
    mkdirSync(template);
    writeFileSync(join(template, "template.yaml"), METERS);
    try {
      const plinth = await startPlinth({ template, record: true, script });
      try {
        await use(plinth);
      } finally {
        await plinth.stop();
      }
    } finally {
      rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
    }
  },
  /** Keeps every core of the computer busy, until what it gives is called or the test ends. */
  work: async ({}, use) => {
    const busy = [];
    const stop = () => busy.splice(0).forEach((each) => each.kill());
    try {
      await use(() => {
        for (let i = 0; i < availableParallelism(); i++) {
          const each = spawn(process.execPath, ["-e", "for (;;);"], { stdio: "ignore" });
          busy.push(each);
          // Only with what nobody else wants: the panel has to be drawn all the same.
          setPriority(each.pid, constants.priority.PRIORITY_BELOW_NORMAL);
        }
        return stop;
      });
    } finally {
      stop();
    }
  },
});

test.describe.configure({ timeout: 300_000 });

/** By its label and not by all of its text, which takes in the styles of the drawing: «keyframes» has a RAM in it. */
const key = (page, name) => page.locator(".plinth-button", { has: page.locator(".plinth-button__label", { hasText: name }) });

/** What `name` shows: its number, or null for none, how many dots are seen, how many of them are red, and its colour. */
async function shown(page, name) {
  const look = () => key(page, name).evaluate((element) => [element.innerText, getComputedStyle(element).backgroundColor]);
  for (;;) {
    const [text, colour] = await look();
    const seen = ((await key(page, name).evaluate(dotsIn)) ?? []).filter((dot) => dot.seen === "yes");
    // With a reading between the two looks, its dots would be those of another number.
    if ((await look())[0] !== text) continue;
    const number = /(\d+)\s?%/.exec(text)?.[1];
    return { number: number === undefined ? null : Number(number), dots: seen.length, red: seen.filter((dot) => isRed(dot.colour)).length, colour };
  }
}

/** Waits until the number of `name` is as `isIt` says and its dots, which may take a moment to come, are those of that number. */
async function until(page, name, isIt, limit) {
  let last;
  await expect
    .poll(async () => {
      last = await shown(page, name);
      return last.number !== null && isIt(last.number) && last.dots === Math.floor(last.number / 10);
    }, { ...limit, message: `${name} says it, with its dots` })
    .toBe(true);
  return last;
}

test("the_radar_follows_the_computer", async ({ plinth: { page }, work }) => {
  // The first reading has nothing to be compared with: until the next there is a dash.
  const memory = await until(page, "RAM", (number) => number > 0 && number <= 100, SETTLES);
  const quiet = await until(page, "CPU", (number) => number < ALARM - 10, SETTLES);
  await shot(page, "radar-quiet");

  const stop = work();
  const from = Date.now();
  const first = await until(page, "CPU", (number) => number !== quiet.number, READ);
  console.log(`CPU: ${quiet.number} % → ${first.number} % in ${Date.now() - from} ms. RAM: ${memory.number} %`);
  await until(page, "CPU", (number) => number >= ALARM, SETTLES);
  // The key is the last to come, with its own transition.
  await expect.poll(async () => (await shown(page, "CPU")).colour).not.toBe(quiet.colour);
  await expect.poll(async () => {
    const { number, dots, red } = await shown(page, "CPU");
    return number !== null && number >= ALARM && red === dots;
  }, { ...SETTLES, message: "every dot is red in the alarm" }).toBe(true);
  await shot(page, "radar-alarm");

  stop();
  await until(page, "CPU", (number) => number < ALARM, SETTLES);
  await expect.poll(async () => (await shown(page, "CPU")).colour, SETTLES).toBe(quiet.colour);
});

test("a tap on a widget sends the keys of its button, and one that only shows sends none", async ({ plinth }) => {
  const { page } = plinth;
  await until(page, "CPU", () => true, SETTLES);
  /** A real click in the middle of `name`, in physical pixels of the screen. */
  const tap = async (name) => {
    const { x, y, width, height } = await key(page, name).boundingBox();
    const [left, top, scale] = await page.evaluate(() => [screenX, screenY, devicePixelRatio]);
    await click(Math.round((left + x + width / 2) * scale), Math.round((top + y + height / 2) * scale));
  };
  await tap("RAM");
  await tap("CPU");
  // Only those of the second: what the first had sent would come before.
  await expect.poll(() => plinth.recorded(), { timeout: 5_000 }).toBe("key 50 down\nkey 50 up\n");
});

// What `measure-radars.mjs --paces` measures: that the page of the real panel runs the script it is given.
for (const [name, script, each] of [["as Plinth has them", undefined, 15], ["at ten", paceScript(10), 10], ["still", paceScript(0), 0]]) {
  test.describe(`the radars ${name}`, () => {
    test.use({ script });
    test(`move ${each} times each second`, async ({ plinth: { page } }) => {
      await until(page, "RAM", () => true, SETTLES);
      expect((await momentsOf(page)).moments).toHaveLength(each);
    });
  });
}
