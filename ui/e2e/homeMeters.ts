import { expect, type Locator, type Page } from "@playwright/test";

import type { ComponentDto } from "../src/adapters/panelApi";
import { emitWidgets, type FakeOptions } from "./fakeBackend";
import { windowsLetters } from "./windowsLetters";

/**
 * What the tests ask of the processor and of the memory in the home of a template: of the radars of Night Shift and of
 * the bars of Contraband.
 */

export type Level = "ok" | "warn" | "alarm";

/** The two keys in each level, as Rust sends them, and their pictures: `tests/night_shift.rs` of `plinth-tauri` writes them. */
export type Levels = { levels: Record<Level | "unread", [ComponentDto, ComponentDto]>; images: Record<string, string> };

export const METER_IDS = ["cpu", "memory"] as const;
export type MeterId = (typeof METER_IDS)[number];

/** `template` with its two meters in `level`, the pictures of `meters` and `looks`, which has their drawing. */
export function inLevel(template: FakeOptions, meters: Levels, level: Level, looks: FakeOptions["looks"]): FakeOptions {
  const home = template.pages![0].map((key) => meters.levels[level].find(({ id }) => id === key.id) ?? key);
  return { ...template, pages: [home], images: { ...template.images, ...meters.images }, looks };
}

/** One of the two meters: only the first does something. */
export const meter = (page: Page, id: MeterId): Locator =>
  page.locator(".page-slide .plinth-button", { has: page.getByText(id === "cpu" ? "CPU" : "RAM", { exact: true }) });

/** Waits until both are drawn in `level`. */
export async function isIn(page: Page, level: Level): Promise<void> {
  for (const id of METER_IDS) {
    const told = () =>
      meter(page, id).evaluate((key) => {
        const host = [...key.querySelectorAll<HTMLElement>("*")].find((each) => each.shadowRoot !== null);
        return host?.shadowRoot?.querySelector("svg") ? host.dataset.level : "no drawing";
      });
    await expect.poll(told, `${id} in ${level}`).toBe(level);
  }
}

/** Gives both what they say in `level`, with the colours and the picture of their key, and waits for it. */
export async function putIn(page: Page, meters: Levels, level: Level): Promise<void> {
  const now = meters.levels[level].map(({ id, widget, style, imageId }) => [id, { widget: widget!, style: style ?? {}, imageId }] as const);
  await emitWidgets(page, Object.fromEntries(now));
  await isIn(page, level);
}

export const rgb = (hex: string) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));

/** The colours of the key of a meter as the browser has them: what it is filled with, its name and its edge. */
export const coloursOf = (target: Locator): Promise<number[][]> =>
  target.evaluate((button) => {
    const numbers = (colour: string) => [...colour.matchAll(/[\d.]+/g)].map(Number).slice(0, 3);
    const own = getComputedStyle(button);
    return [own.backgroundColor, getComputedStyle(button.querySelector(".plinth-button__label")!).color, own.borderTopColor].map(numbers);
  });

/** Waits until the picture of the meter `id` is the one it has in `level`, and is painted. */
export async function hasItsPicture(page: Page, meters: Levels, level: Level, id: MeterId): Promise<void> {
  const picture = meter(page, id).locator("img.plinth-button__image");
  await expect(picture, `${id}, ${level}`).toHaveAttribute("src", meters.images[meters.levels[level].find((one) => one.id === id)!.imageId!]);
  await picture.evaluate((image: HTMLImageElement) => image.decode());
}

/** The red, green and blue of `target` as it is painted, all of it together. */
export async function meanOf(target: Locator): Promise<number[]> {
  const png = (await target.screenshot({ animations: "disabled" })).toString("base64");
  return target.page().evaluate(async (base64) => {
    const image = new Image();
    image.src = `data:image/png;base64,${base64}`;
    await image.decode();
    const canvas = Object.assign(document.createElement("canvas"), { width: image.width, height: image.height });
    const context = canvas.getContext("2d")!;
    context.drawImage(image, 0, 0);
    const { data } = context.getImageData(0, 0, image.width, image.height);
    return [0, 1, 2].map((channel) => data.reduce((sum, value, at) => (at % 4 === channel ? sum + value : sum), 0) / (data.length / 4));
  }, png);
}

/** Puts the letters of Windows in the whole panel. */
export async function useWindowsLetters(page: Page): Promise<void> {
  const { family, css } = windowsLetters();
  await page.addStyleTag({ content: `${css}\n.panel * { font-family: ${family} !important; }` });
}

/** Waits until the texts on screen are of those letters: of the ones of a name and the bolder ones of a number, or of these alone where all is bold. */
export async function areWindowsLetters(page: Page, isAllBold = false): Promise<void> {
  const { family } = windowsLetters();
  await page.evaluate(() => document.fonts.ready);
  const faces = () => page.evaluate((name) => [...document.fonts].filter((face) => face.family === name).map(({ status }) => status), family);
  await expect.poll(faces, "its text and its numbers are of those letters").toEqual([isAllBold ? "unloaded" : "loaded", "loaded"]);
}

/**
 * The contrast of each text of a meter with the pixel under its letters that is nearest to its colour, by what it says:
 * what is painted there without the texts, and so without their shadow, which would only help.
 */
export async function contrastsOf(target: Locator): Promise<Record<string, number>> {
  const texts = await target.evaluate((key) => {
    const at = key.getBoundingClientRect();
    return [...key.querySelectorAll<HTMLElement>(".plinth-button__value, .plinth-button__label")].map((element) => {
      const range = document.createRange();
      range.selectNodeContents(element);
      const boxes = [...range.getClientRects()].map(({ x, y, width, height }) => ({ x: x - at.x, y: y - at.y, width, height }));
      const colour = [...getComputedStyle(element).color.matchAll(/[\d.]+/g)].map(Number);
      return { text: element.textContent ?? "", colour, boxes };
    });
  });
  const style = ".plinth-button__value, .plinth-button__label { opacity: 0 !important; }";
  const png = (await target.screenshot({ animations: "disabled", style })).toString("base64");
  return target.page().evaluate(
    async ({ base64, texts }) => {
      const image = new Image();
      image.src = `data:image/png;base64,${base64}`;
      await image.decode();
      const context = new OffscreenCanvas(image.width, image.height).getContext("2d")!;
      context.drawImage(image, 0, 0);
      const linear = (value: number) => (value / 255 <= 0.04045 ? value / 255 / 12.92 : ((value / 255 + 0.055) / 1.055) ** 2.4);
      const light = (red: number, green: number, blue: number) => 0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue);
      return Object.fromEntries(
        texts.map(({ text, colour: [red, green, blue, alpha = 1], boxes }) => {
          if (alpha !== 1) throw new Error(`«${text}» can be seen through`);
          const own = light(red, green, blue);
          let least = Infinity;
          for (const { x, y, width, height } of boxes) {
            const { data } = context.getImageData(Math.floor(x), Math.floor(y), Math.max(1, Math.ceil(width)), Math.max(1, Math.ceil(height)));
            for (let at = 0; at < data.length; at += 4) {
              // Out of the key there is nothing.
              if (data[at + 3] === 0) continue;
              const under = light(data[at], data[at + 1], data[at + 2]);
              least = Math.min(least, (Math.max(own, under) + 0.05) / (Math.min(own, under) + 0.05));
            }
          }
          if (least === Infinity) throw new Error(`«${text}» is not seen`);
          return [text, least];
        }),
      );
    },
    { base64: png, texts },
  );
}
