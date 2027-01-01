// @ts-expect-error The project has no types of Node, and only what is read from the disk here needs them.
import { existsSync, readFileSync } from "node:fs";

import { expect, type Locator, type Page, test } from "@playwright/test";

import type { ComponentDto, WidgetDto } from "../src/adapters/panelApi";
import {
  calls,
  DANGER_STYLE,
  emitPanelChanged,
  emitReadings,
  emitWidgets,
  type FakeOptions,
  game,
  installFakeBackend,
  keys,
  readout,
  withWidget,
} from "./fakeBackend";
import { blankPoint, box, openWithTheClockStopped, swipe } from "./gestures";
import {
  CPU_0,
  CPU_46,
  CPU_74,
  CPU_91,
  type Dot,
  dotsIn,
  isRed,
  MEMORY_82,
  MEMORY_88,
  RADAR,
  turnIn,
  UNREAD,
} from "./radar";

const CLOCK: FakeOptions = {
  pages: [[readout("clock", "13:05", 0, 0), game("volume_up", "Volume up", 0, 1)], [game("browser", "Browser", 0, 0)]],
};

test("a clock shows its new time when its reading changes, without the images again", async ({ page }) => {
  await installFakeBackend(page, CLOCK);
  await page.goto("/");
  const clock = page.getByRole("img", { name: "13:05" });
  await expect(clock).toBeVisible();
  await expect(page.getByRole("button", { name: "13:05" })).toHaveCount(0);
  const asked = async (cmd: string) => (await calls(page)).filter((c) => c.cmd === cmd).length;
  const images = await asked("template_images");

  await emitReadings(page, { clock: "13:06" });

  await expect(page.getByRole("img", { name: "13:06" })).toBeVisible();
  await expect(page.getByRole("img", { name: "13:05" })).toHaveCount(0);
  expect(await asked("template_images")).toBe(images);
  // Its neighbour is a button as before, and nothing was pressed.
  await expect(page.getByRole("button", { name: "Volume up" })).toBeVisible();
  expect(await asked("press")).toBe(0);
});

test("a tap on a clock presses nothing", async ({ page }) => {
  await installFakeBackend(page, CLOCK);
  await page.goto("/");
  const clock = page.getByRole("img", { name: "13:05" });
  await expect(clock).toBeVisible();
  // The pointer goes through it, to the page under it.
  const box = await clock.boundingBox();
  if (box === null) throw new Error("the clock has no box");
  await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2);
  await page.keyboard.press("Enter");

  expect((await calls(page)).filter((c) => c.cmd === "press")).toEqual([]);
  await expect(clock).toBeVisible();
});

/** The radar of Plinth, from the file the program brings. */
function radarOfPlinth(): Record<string, string> {
  const file = new URL("../../plugins/performance-meter/looks/radar.svg", import.meta.url);
  expect(existsSync(file), "plugins/performance-meter/looks/radar.svg is there").toBe(true);
  return { [RADAR]: readFileSync(file, "utf8") };
}

/** A drawing that is only `body`, with `css`, for what has nothing to do with the radar. */
const drawingOf = (body: string, css = "") =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100" width="100%" height="100%"><style>${css}</style>${body}</svg>`;

/** The key `CPU`, which opens the task manager, with the radar saying `said`, and `Browser` beside it. */
const withRadar = (said: WidgetDto, looks: Record<string, string>, over: Partial<ComponentDto> = {}): FakeOptions => ({
  pages: [[withWidget({ ...keys("cpu", "CPU", 0, 0), ...over }, said), keys("browser", "Browser", 0, 1)], [game("apps", "Apps", 0, 0)]],
  looks,
});

/** The key with the widget: its name may say its value too. */
const cpu = (page: Page) => page.getByRole("button", { name: "CPU" });

/** What is read on a key, without the styles of its drawing, which have numbers of their own. */
const READ = { useInnerText: true };

/** Waits until the dots that are seen are the first `count`, and gives the ten. */
async function dots(key: Locator, count: number): Promise<Dot[]> {
  const lit = Array.from({ length: 10 }, (_, i) => (i < count ? "yes" : "no"));
  await expect.poll(async () => (await key.evaluate(dotsIn))?.map((dot) => dot.seen), `${count} dots`).toEqual(lit);
  return (await key.evaluate(dotsIn)) ?? [];
}

/** How many times the page asked for `cmd`. */
const asked = async (page: Page, cmd: string) => (await calls(page)).filter((call) => call.cmd === cmd).length;

/** The presses sent, in order. */
const presses = async (page: Page) => (await calls(page)).filter((call) => call.cmd === "press").map((call) => call.args);

/** What never ends on `key` itself, out of its drawing: how long it takes to come back to where it was, what it changes, and how much. */
const beats = (key: Locator) =>
  key.evaluate((element) =>
    element
      .getAnimations({ subtree: true })
      .filter((each) => each.effect?.getComputedTiming().iterations === Infinity)
      .map((each) => {
        const effect = each.effect as KeyframeEffect;
        const { duration, direction } = effect.getComputedTiming();
        const own = new Set(["offset", "computedOffset", "easing", "composite"]);
        const was = each.currentTime;
        each.pause();
        const opacities = [0, 0.25, 0.5, 0.75, 0.999].map((part) => {
          each.currentTime = Number(duration) * part;
          return Number(getComputedStyle(effect.target!, effect.pseudoElement).opacity);
        });
        each.currentTime = was;
        each.play();
        return {
          ms: Number(duration) * (direction?.startsWith("alternate") ? 2 : 1),
          changes: [...new Set(effect.getKeyframes().flatMap((frame) => Object.keys(frame)))].filter((name) => !own.has(name)),
          by: Math.max(...opacities) - Math.min(...opacities),
        };
      }),
  );

/** `#rrggbb` as the page says it. */
const rgb = (hex: string) => `rgb(${[1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16)).join(", ")})`;

/** A square of one colour, as an image of the template. */
const PICTURE = `data:image/svg+xml;base64,${btoa('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><rect width="8" height="8" fill="#2040c0"/></svg>')}`;

/** The red, green and blue at each of `points` of the page, as it is painted with nothing moving. */
async function paintedAt(page: Page, points: { x: number; y: number }[]): Promise<number[][]> {
  const png = (await page.screenshot({ animations: "disabled" })).toString("base64");
  return page.evaluate(
    async ([base64, all]: readonly [string, { x: number; y: number }[]]) => {
      const image = new Image();
      image.src = `data:image/png;base64,${base64}`;
      await image.decode();
      const canvas = document.createElement("canvas");
      [canvas.width, canvas.height] = [image.width, image.height];
      const context = canvas.getContext("2d")!;
      context.drawImage(image, 0, 0);
      return all.map(({ x, y }) => [...context.getImageData(Math.round(x), Math.round(y), 1, 1).data].slice(0, 3));
    },
    [png, points] as const,
  );
}

/** How far apart two colours are, in their furthest channel. */
const apart = (a: readonly number[], b: readonly number[]) => Math.max(...a.map((value, i) => Math.abs(value - b[i])));

test.describe("the radar of Plinth", () => {
  test("has a dot for each whole tenth, each in a place of its own where it stays", async ({ page }) => {
    await installFakeBackend(page, withRadar(CPU_46, radarOfPlinth()));
    await page.goto("/");
    const at46 = await dots(cpu(page), 4);
    await expect(cpu(page)).toContainText(/46\s?%/, READ);
    await expect(cpu(page)).toContainText("CPU", READ);

    await emitWidgets(page, { cpu: { widget: CPU_74 } });
    const at74 = await dots(cpu(page), 7);
    await expect(cpu(page)).toContainText(/74\s?%/, READ);
    await expect(cpu(page)).not.toContainText("46", READ);

    at46.forEach((dot, i) => {
      expect(Math.hypot(dot.x - at74[i].x, dot.y - at74[i].y), `dot ${i + 1} is where it was`).toBeLessThan(0.5);
      const near = at46.filter((other, j) => j !== i && Math.hypot(dot.x - other.x, dot.y - other.y) < dot.size);
      expect(near, `nothing over dot ${i + 1}`).toEqual([]);
    });
    await emitWidgets(page, { cpu: { widget: CPU_0 } });
    await dots(cpu(page), 0);
    // Nothing used is a reading like any other.
    await expect(cpu(page)).toContainText(/\b0\s?%/, READ);
  });

  test("has its dots painted, over what turns and over the image of the key", async ({ page }) => {
    await installFakeBackend(page, { ...withRadar(CPU_74, radarOfPlinth(), { imageId: "t1i0" }), images: { t1i0: PICTURE } });
    await page.goto("/");
    const seven = (await dots(cpu(page), 7)).slice(0, 7);
    const box = await cpu(page).evaluate((key) => {
      const root = [...key.querySelectorAll("*")].find((each) => each.shadowRoot !== null)!.shadowRoot!;
      const { x, y, width, height } = root.querySelector("svg")!.getBoundingClientRect();
      return { x: x + width / 2, y: y + height / 2 };
    });
    // What is painted last is over the rest: two things of one colour do not tell which is.
    const isUnder = await cpu(page).evaluate((key) => {
      const root = [...key.querySelectorAll("*")].find((each) => each.shadowRoot !== null)!.shadowRoot!;
      const sweep = root.querySelector(".sweep")!;
      return [...root.querySelectorAll(".dot")].every((dot) => (sweep.compareDocumentPosition(dot) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0);
    });
    expect(isUnder, "what turns is under every dot").toBe(true);
    const points = seven.map((dot) => ({ x: box.x + dot.x, y: box.y + dot.y }));
    // What has just been lit may still be coming.
    await expect
      .poll(async () => (await paintedAt(page, points)).map((colour, i) => apart(colour, seven[i].colour) <= 24))
      .toEqual(seven.map(() => true));
  });

  for (const [what, below, at, mark] of [
    ["the processor, at 74: the seventh", CPU_46, CPU_74, 7],
    ["the memory, at 88: the eighth", MEMORY_82, MEMORY_88, 8],
  ] as const) {
    test(`at the warning only the dot of its tenth goes red: ${what}`, async ({ page }) => {
      await installFakeBackend(page, withRadar(below, radarOfPlinth()));
      await page.goto("/");
      const before = await dots(cpu(page), below.numbers.points);
      const isRedNow = before.slice(0, below.numbers.points).map(({ colour }) => isRed(colour));
      expect(isRedNow, "none is red before").not.toContain(true);
      const key = () => cpu(page).evaluate((el) => [getComputedStyle(el).backgroundColor, getComputedStyle(el).borderTopColor]);
      const keyBefore = await key();

      await emitWidgets(page, { cpu: { widget: at } });
      await dots(cpu(page), at.numbers.points);
      const colours = async () => (await cpu(page).evaluate(dotsIn))!.map(({ colour }) => colour);
      await expect.poll(async () => isRed((await colours())[mark - 1]), `dot ${mark} is red`).toBe(true);
      const after = await colours();
      before.slice(0, mark - 1).forEach(({ colour }, i) => expect(after[i], `dot ${i + 1} is as it was`).toEqual(colour));
      // The warning of the radar is its dot, and not the key.
      expect(await key()).toEqual(keyBefore);
      expect(await beats(cpu(page))).toEqual([]);
    });
  }

  test("at the alarm is all red, and so is the key whatever it had, and its border beats slowly", async ({ page }) => {
    const own = { "--plinth-color-button-background-rest": "#103820", "--plinth-color-button-border": "#20c060" };
    const mine = { style: own, imageId: "t1i0" };
    await installFakeBackend(page, { ...withRadar(CPU_46, radarOfPlinth(), mine), images: { t1i0: PICTURE } });
    await page.goto("/");
    const key = cpu(page);
    await dots(key, 4);
    await expect(key).toHaveCSS("background-color", rgb("#103820"));
    await expect(key.locator("img")).toHaveCount(1);
    expect(await beats(key)).toEqual([]);

    await emitWidgets(page, { cpu: { widget: CPU_91, style: DANGER_STYLE, imageId: undefined } });
    await dots(key, 9);
    await expect
      .poll(async () => (await key.evaluate(dotsIn))!.slice(0, 9).filter(({ colour }) => !isRed(colour)).length, "dots that are not red")
      .toBe(0);
    await expect(key).toHaveCSS("background-color", rgb(DANGER_STYLE["--plinth-color-button-background-rest"]!));
    await expect(key).toHaveCSS("border-top-color", rgb(DANGER_STYLE["--plinth-color-button-border"]!));
    await expect(key.locator("img")).toHaveCount(0);
    const beat = await beats(key);
    // Only its opacity, which costs the graphics card alone, and far from the three flashes a second of WCAG 2.3.1.
    expect(beat.map(({ changes }) => changes)).toEqual([["opacity"]]);
    expect(beat[0].ms).toBeGreaterThanOrEqual(1000);
    expect(beat[0].ms).toBeLessThanOrEqual(4000);
    expect(beat[0].by, "it is seen to beat").toBeGreaterThan(0.2);

    await emitWidgets(page, { cpu: { widget: CPU_46, ...mine } });
    await dots(key, 4);
    await expect(key.locator("img")).toHaveCount(1);
    await expect.poll(() => beats(key)).toEqual([]);
  });

  test("turns once every four seconds about its middle, and a reading does not start it over", async ({ page }) => {
    await installFakeBackend(page, withRadar(CPU_46, radarOfPlinth()));
    await page.goto("/");
    await dots(cpu(page), 4);
    const turn = await cpu(page).evaluate(turnIn);
    expect(turn).toMatchObject({ duration: 4000, iterations: Infinity, state: "running", angles: [0, 90, 180, 270] });
    expect(turn!.off, "pixels from the middle").toBeLessThan(1);

    // The same turn goes on: one that started over with each reading, every two seconds, would never end.
    const hold = (key: Element) => {
      const root = [...key.querySelectorAll("*")].find((each) => each.shadowRoot !== null)!.shadowRoot!;
      const sweep = root.querySelector(".sweep")!;
      const kept = window as unknown as { kept?: Animation };
      const isSame = kept.kept === sweep.getAnimations()[0];
      kept.kept = sweep.getAnimations()[0];
      return isSame;
    };
    await cpu(page).evaluate(hold);
    for (const [said, count] of [[CPU_74, 7], [CPU_91, 9], [CPU_46, 4]] as const) {
      await emitWidgets(page, { cpu: { widget: said } });
      await dots(cpu(page), count);
      expect(await cpu(page).evaluate(hold), `with ${said.value?.text} it goes on`).toBe(true);
    }
  });

  test("changes with each reading without its drawing being asked for again", async ({ page }) => {
    await installFakeBackend(page, withRadar(CPU_46, radarOfPlinth()));
    await page.goto("/");
    await dots(cpu(page), 4);
    expect(await asked(page, "widget_looks")).toBe(1);
    const images = await asked(page, "template_images");

    for (const [said, count] of [[CPU_74, 7], [CPU_91, 9], [UNREAD, 0], [CPU_46, 4]] as const) {
      await emitWidgets(page, { cpu: { widget: said } });
      await dots(cpu(page), count);
    }
    // Nor to come back to its page.
    await swipe(page, await blankPoint(page), -400);
    await expect(page.getByRole("button", { name: "Apps" })).toBeVisible();
    await expect(cpu(page)).toHaveCount(0);
    await swipe(page, await blankPoint(page), 400);
    await dots(cpu(page), 4);

    expect(await asked(page, "widget_looks")).toBe(1);
    expect(await asked(page, "template_images")).toBe(images);
    expect(await presses(page)).toEqual([]);
  });

  test("is empty with a dash, and never a zero, when there is no reading", async ({ page }) => {
    await installFakeBackend(page, withRadar(UNREAD, radarOfPlinth()));
    await page.goto("/");
    await dots(cpu(page), 0);
    await expect(cpu(page)).toContainText("\u2013", READ);
    expect(await cpu(page).innerText()).not.toMatch(/\d|%/);

    await emitWidgets(page, { cpu: { widget: CPU_46 } });
    await dots(cpu(page), 4);
    await expect(cpu(page)).not.toContainText("\u2013", READ);
    // And lost again: what was read before does not stay.
    await emitWidgets(page, { cpu: { widget: UNREAD } });
    await dots(cpu(page), 0);
    await expect(cpu(page)).toContainText("\u2013", READ);
    expect(await cpu(page).innerText()).not.toMatch(/\d|%/);
  });

  test("fits its key with its number and its name, none over another", async ({ page }) => {
    // A key of 1920 by 480 in eight columns and four rows, as the one of Night Shift.
    await page.setViewportSize({ width: 1920, height: 480 });
    const rest = Array.from({ length: 31 }, (_, i) => keys(`k${i}`, `K${i}`, Math.floor((i + 1) / 8), (i + 1) % 8));
    await installFakeBackend(page, { pages: [[withWidget(keys("cpu", "CPU", 0, 0), CPU_46), ...rest]], looks: radarOfPlinth() });
    await page.goto("/");
    await dots(cpu(page), 4);
    const wrong = await cpu(page).evaluate((key) => {
      const host = [...key.querySelectorAll("*")].find((each) => each.shadowRoot !== null)!;
      const boxes: [string, DOMRect][] = [["the drawing", host.shadowRoot!.querySelector("svg")!.getBoundingClientRect()]];
      const walk = document.createTreeWalker(key, NodeFilter.SHOW_TEXT);
      for (let text = walk.nextNode(); text !== null; text = walk.nextNode()) {
        const range = document.createRange();
        range.selectNodeContents(text);
        const box = range.getBoundingClientRect();
        if (box.width > 1 && box.height > 1) boxes.push([`«${text.textContent}»`, box]);
      }
      const whole = key.getBoundingClientRect();
      const out = boxes.filter(([, b]) => b.left < whole.left || b.top < whole.top || b.right > whole.right || b.bottom > whole.bottom);
      const [drawing, ...texts] = boxes;
      const over = texts.filter(([, b]) => b.left < drawing[1].right && b.right > drawing[1].left && b.top < drawing[1].bottom && b.bottom > drawing[1].top);
      return {
        texts: texts.length > 0,
        // Large enough to be read from a chair: more than half of the height of its key.
        large: drawing[1].height > whole.height / 2,
        out: out.map(([name]) => name),
        over: over.map(([name]) => name),
      };
    });
    expect(wrong).toEqual({ texts: true, large: true, out: [], over: [] });
  });
});

test("another template brings its drawings, which are asked for once more", async ({ page }) => {
  await installFakeBackend(page, withRadar(CPU_46, { [RADAR]: drawingOf('<rect class="dot" width="9" height="9"/>') }));
  await page.goto("/");
  const marks = () => cpu(page).evaluate(dotsIn).then((all) => all?.length);
  await expect.poll(marks).toBe(1);

  const two = '<rect class="dot" width="9" height="9"/><rect class="dot" x="20" width="9" height="9"/>';
  await emitPanelChanged(page, withRadar(CPU_46, { [RADAR]: drawingOf(two) }));
  await expect.poll(marks).toBe(2);
  expect(await asked(page, "widget_looks")).toBe(2);
});

test("a drawing is told its level, its numbers and its colours", async ({ page }) => {
  const css = `.dot { fill: var(--w-signal); } :host([data-level="warn"]) .dot { fill: var(--w-signal_alarm); }
    .half { opacity: 0; } :host([data-points="7"]) .half { opacity: 1; } .wide { width: calc(var(--n-points) * 10px); }`;
  const body = '<rect class="dot" width="9" height="9"/><rect class="dot half" y="20" width="9" height="9"/><rect class="dot wide" y="40" height="9"/>';
  const svg = drawingOf(body, css).replace('viewBox="0 0 100 100" ', "");
  await installFakeBackend(page, withRadar(CPU_46, { [RADAR]: svg }));
  await page.goto("/");
  const told = () => cpu(page).evaluate(dotsIn).then((all) => all?.map(({ seen, colour, size }) => [seen, colour, Math.round(size)]));
  const [green, orange] = [[125, 255, 160], [255, 122, 92]];
  await expect.poll(told).toEqual([["yes", green, 9], ["no", green, 9], ["yes", green, 40]]);
  await emitWidgets(page, { cpu: { widget: CPU_74 } });
  await expect.poll(told).toEqual([["yes", orange, 9], ["yes", orange, 9], ["yes", orange, 70]]);
});

/** A drawing that is large, over everything, and takes what it can of the page. */
const GREEDY = drawingOf(
  '<a href="#settings"><rect class="dot" x="-5000" y="-5000" width="10000" height="10000" fill="#ff00ff"/></a>',
  `button, .plinth-button, body, #root { display: none !important; }
   :host { position: fixed !important; inset: 0 !important; width: 100vw !important; height: 100vh !important; z-index: 9999 !important;
     contain: none !important; overflow: visible !important; pointer-events: auto !important; clip-path: none !important; }
   svg, a, rect { overflow: visible !important; pointer-events: all !important; }
   svg { position: fixed !important; inset: 0 !important; width: 100vw !important; height: 100vh !important; }`,
);

test("a drawing stays in its cell, whatever it says of itself, and takes no touch", async ({ page }) => {
  await installFakeBackend(page, withRadar(CPU_46, { [RADAR]: GREEDY }));
  await page.goto("/");
  await expect(cpu(page)).toBeVisible();
  await expect.poll(() => cpu(page).evaluate(dotsIn).then((all) => all?.length)).toBe(1);

  // Where its colour is painted, in the whole window.
  const { width, height } = page.viewportSize()!;
  const points = Array.from({ length: Math.floor(width / 4) * Math.floor(height / 4) }, (_, i) => ({
    x: (i % Math.floor(width / 4)) * 4,
    y: Math.floor(i / Math.floor(width / 4)) * 4,
  }));
  const colours = await paintedAt(page, points);
  const painted = points.filter((_, i) => apart(colours[i], [255, 0, 255]) < 8);
  expect(painted.length, "it is painted").toBeGreaterThan(20);
  const key = await box(cpu(page));
  const isIn = ({ x, y }: { x: number; y: number }) => x >= key.x && x <= key.x + key.width && y >= key.y && y <= key.y + key.height;
  expect(painted.filter((point) => !isIn(point)), "out of its key").toEqual([]);
  // Nor over the whole of its own.
  expect(painted.length * 16).toBeLessThan((key.width * key.height * 9) / 10);

  // A touch in the middle of it is one on its key, and what it has under it goes nowhere.
  const middle = painted[Math.floor(painted.length / 2)];
  await page.mouse.click(middle.x, middle.y);
  await expect.poll(() => presses(page)).toEqual([{ componentId: "cpu", viewKey: "root/p0" }]);
  expect(new URL(page.url()).hash).toBe("");
  await page.getByRole("button", { name: "Browser" }).click();
  await expect.poll(() => presses(page)).toHaveLength(2);
  expect((await presses(page))[1]).toEqual({ componentId: "browser", viewKey: "root/p0" });
});

test("a drawing with a program in it runs none", async ({ page }) => {
  // One of the page's own origin too, which the policy would let run.
  let served = 0;
  await page.route("**/drawn.js", (route) => {
    served += 1;
    return route.fulfill({ contentType: "text/javascript", body: "window.ran = 'a file'" });
  });
  const ran = "window.ran = 'a handler'";
  const body = `<script>window.ran = 'a script'</script><script href="/drawn.js"/>
    <script xmlns="http://www.w3.org/1999/xhtml" src="/drawn.js"></script>
    <g onload="${ran}"><rect class="dot" width="100" height="100" onclick="${ran}" onpointerdown="${ran}" onanimationstart="${ran}"/></g>
    <rect width="9" height="9"><animate attributeName="x" to="9" dur="0.01s" onbegin="${ran}" onend="${ran}"/></rect>
    <image href="/nothing.png" width="9" height="9" onerror="${ran}"/>`;
  const svg = drawingOf(body, ".dot { animation: k 1ms; } @keyframes k { to { opacity: 0.9; } }");
  await installFakeBackend(page, withRadar(CPU_46, { [RADAR]: svg.replace("<svg ", `<svg onload="${ran}" `) }));
  await page.goto("/");
  await expect.poll(() => cpu(page).evaluate(dotsIn).then((all) => all?.length)).toBe(1);

  await cpu(page).click();
  await cpu(page).evaluate((key) => {
    const root = [...key.querySelectorAll("*")].find((each) => each.shadowRoot !== null)!.shadowRoot!;
    for (const each of root.querySelectorAll("*")) {
      for (const type of ["click", "pointerdown", "load", "error", "animationstart"]) each.dispatchEvent(new Event(type));
    }
  });
  // Whatever was to be loaded has been: another file asked for after it has come.
  await page.evaluate(() => fetch("/").then((answer) => answer.text()));
  expect(await page.evaluate(() => (window as unknown as { ran?: string }).ran ?? "nothing")).toBe("nothing");
  expect(served).toBe(0);
  await expect.poll(() => presses(page)).toEqual([{ componentId: "cpu", viewKey: "root/p0" }]);
});

test("a widget with no drawing keeps its name, a dash and its tap", async ({ page }) => {
  const unknown: WidgetDto = { look: "nobody/nothing", shape: "square", beats: false, level: "ok", numbers: {}, parts: {}, value: null, hideValue: false };
  await installFakeBackend(page, withRadar(unknown, {}));
  await page.goto("/");
  await expect(cpu(page)).toContainText("\u2013", READ);
  await expect(cpu(page)).toContainText("CPU", READ);
  expect(await cpu(page).innerText()).not.toMatch(/\d|%/);
  await cpu(page).click();
  await expect.poll(() => presses(page)).toEqual([{ componentId: "cpu", viewKey: "root/p0" }]);
});

/** A drawing that fills its cell, to press on it. */
const PLAIN = { [RADAR]: drawingOf('<rect class="dot" width="100" height="100" fill="#7dffa0"/>') };

/** Taps, holds and taps twice the key `name` in the middle of its drawing, or of itself without one, and gives what each sent. */
async function gesturesOn(page: Page, name: string) {
  const key = page.getByRole("button", { name });
  const at = await key.evaluate((element) => {
    const host = [...element.querySelectorAll("*")].find((each) => each.shadowRoot !== null) ?? element;
    const { x, y, width, height } = host.getBoundingClientRect();
    return { x: x + width / 2, y: y + height / 2 };
  });
  const sentBy = async (gesture: () => Promise<void>) => {
    const before = (await presses(page)).length;
    await gesture();
    await page.clock.runFor(1000);
    return (await presses(page)).slice(before).map((args) => ({ ...(args as object), componentId: "it" }));
  };
  return {
    tap: await sentBy(() => page.mouse.click(at.x, at.y)),
    hold: await sentBy(async () => {
      await page.mouse.move(at.x, at.y);
      await page.mouse.down();
      await page.clock.runFor(600);
      await page.mouse.up();
    }),
    twice: await sentBy(() => page.mouse.dblclick(at.x, at.y)),
  };
}

for (const [what, options] of [
  ["with the lock off", {}],
  ["with the lock on, which lets its keys through", { locked: true }],
  ["with the lock on, which stops its keys", { locked: true, lockRules: { cpu: true, same: true } }],
] as const) {
  test(`a widget is pressed as a button with the same keys: ${what}`, async ({ page }) => {
    const gestures = { longPress: { enabled: true }, doubleTap: { enabled: true } };
    await installFakeBackend(page, {
      ...options,
      pages: [[withWidget({ ...keys("cpu", "CPU", 0, 0), ...gestures }, CPU_46), { ...keys("same", "Same", 0, 1), ...gestures }]],
      looks: PLAIN,
    });
    await openWithTheClockStopped(page);
    await expect.poll(() => cpu(page).evaluate(dotsIn).then((all) => all?.length)).toBe(1);

    const sent = await gesturesOn(page, "CPU");
    const one = { componentId: "it", viewKey: "root/p0" };
    expect(sent).toEqual({ tap: [one], hold: [{ ...one, gesture: "longPress" }], twice: [{ ...one, gesture: "doubleTap" }] });
    expect(await gesturesOn(page, "Same")).toEqual(sent);

    const looks = (name: string) =>
      page.getByRole("button", { name }).evaluate((key) => [key.getAttribute("aria-disabled"), getComputedStyle(key).opacity]);
    expect(await looks("CPU")).toEqual(await looks("Same"));
    expect((await looks("CPU"))[0]).toBe("lockRules" in options ? "true" : null);
  });
}

test("a widget with a long press and no tap takes the long press, and is not dimmed", async ({ page }) => {
  const held = { ...readout("cpu", "CPU", 0, 0), longPress: { enabled: true } };
  await installFakeBackend(page, { pages: [[withWidget(held, CPU_46), keys("browser", "Browser", 0, 1)]], looks: PLAIN });
  await openWithTheClockStopped(page);
  const key = page.locator(".plinth-button", { hasText: "CPU" });
  await expect.poll(() => key.evaluate(dotsIn).then((all) => all?.length)).toBe(1);
  await expect(key).toHaveCSS("opacity", "1");

  const { x, y, width, height } = await box(key);
  await page.mouse.move(x + width / 2, y + height / 2);
  await page.mouse.down();
  await page.clock.runFor(600);
  await page.mouse.up();
  await expect.poll(() => presses(page)).toEqual([{ componentId: "cpu", viewKey: "root/p0", gesture: "longPress" }]);
});

test("a widget with nothing to do only shows", async ({ page }) => {
  await installFakeBackend(page, { pages: [[withWidget(readout("cpu", "CPU", 0, 0), CPU_46), keys("browser", "Browser", 0, 1)]], looks: PLAIN });
  await page.goto("/");
  const key = page.getByRole("meter", { name: "CPU" });
  await expect.poll(() => key.evaluate(dotsIn).then((all) => all?.length)).toBe(1);
  await expect(key).toContainText(/46\s?%/, READ);
  const { x, y, width, height } = await box(key);
  await page.mouse.click(x + width / 2, y + height / 2);
  // The next press is there, and is the first.
  await page.getByRole("button", { name: "Browser" }).click();
  await expect.poll(() => presses(page)).toEqual([{ componentId: "browser", viewKey: "root/p0" }]);
});
