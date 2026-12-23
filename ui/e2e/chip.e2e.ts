import { expect, type Page, test } from "@playwright/test";

import type { ComponentDto, KeyGrid } from "../src/adapters/panelApi";
import { app, game, installFakeBackend, readout, spanning } from "./fakeBackend";

// The chip behind an icon, in every place an icon can be. It is placed with
// CSS anchor positioning, which engines do not all lay out alike, so these
// tests also run in Firefox, apart from the suite: `playwright.firefox.config.ts`.

/** An icon Plinth brings, as Rust sends a named one: a cross. */
const NAMED_ICON = `data:image/svg+xml;base64,${btoa(
  '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M4 4 20 20M20 4 4 20"/></svg>',
)}`;

/** An icon from a file: a disc. */
const FILE_ICON = `data:image/svg+xml;base64,${btoa(
  '<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><circle cx="12" cy="12" r="12" fill="#c0392b"/></svg>',
)}`;

const named = (component: ComponentDto): ComponentDto => ({ ...component, iconId: "named", iconMask: true });
const file = (component: ComponentDto): ComponentDto => ({ ...component, iconId: "file" });

/** A page with every kind of key that has an icon, on 6 × 3 cells, and one with none. */
const PAGE: ComponentDto[] = [
  named(game("named", "Named", 0, 0)),
  file(game("file", "File", 0, 1)),
  { ...named(game("sublabel", "Sublabel", 0, 2)), sublabel: "Under it" },
  { ...file(game("hidden", "Hidden", 0, 3)), hideLabel: true },
  { ...named(game("image", "Image", 0, 4)), imageId: "file" },
  game("plain", "Plain", 0, 5),
  named(spanning(game("wide", "Wide", 1, 0), 1, 3)),
  { ...file(spanning(game("wide-hidden", "Wide hidden", 1, 3), 1, 3)), hideLabel: true },
  named(readout("reading", "42 %", 2, 0)),
  { ...file(spanning(readout("wide-reading", "17:45", 2, 1), 1, 2)), sublabel: "Local time" },
  file(game("long", "A label far longer than its key", 2, 3)),
  named(spanning(game("wide-long", "Another label far longer than its key", 2, 4), 1, 2)),
];

/** The keys above that have an icon, and so a chip, in the order of the page. */
const WITH_CHIP = PAGE.filter((component) => component.iconId !== undefined).map((component) => component.label);

const SIDEBAR = [
  named(app("lock", "Lock", "toggle_lock", 0)),
  file(app("switch_side", "Side", "switch_sidebar", 1)),
  app("quit", "Quit", "quit", 2),
];

async function open(page: Page, grid: KeyGrid): Promise<void> {
  await installFakeBackend(page, {
    pages: [PAGE],
    pageIds: ["main"],
    sidebar: SIDEBAR,
    images: { named: NAMED_ICON, file: FILE_ICON },
    grid,
    theme: { "--plinth-color-button-chip-background-rest": "#7fe6a838" },
  });
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Plain" })).toBeVisible();
}

/**
 * For each chip on screen, the key it is on and how far, in pixels, it is
 * from a square 140 % of its icon and centred on it: 0 in all four.
 */
async function chips(page: Page) {
  return page.evaluate(() =>
    [...document.querySelectorAll(".plinth-button__chip")].map((chip) => {
      const icon = chip.nextElementSibling;
      if (!icon?.classList.contains("plinth-button__icon")) throw new Error("a chip with no icon after it");
      const [c, i] = [chip.getBoundingClientRect(), icon.getBoundingClientRect()];
      if (i.width === 0 || i.height === 0) throw new Error("an icon with no size");
      const key = chip.closest(".plinth-button");
      return {
        key: key?.getAttribute("aria-label") ?? key?.querySelector(".plinth-button__label, .plinth-visually-hidden")?.textContent,
        x: c.left + c.width / 2 - (i.left + i.width / 2),
        y: c.top + c.height / 2 - (i.top + i.height / 2),
        width: c.width - i.width * 1.4,
        height: c.height - i.height * 1.4,
      };
    }),
  );
}

const GRIDS: [string, KeyGrid][] = [
  ["keys that fill the screen", { cols: 6, rows: 3, keySize: 80, mode: "fill" }],
  ["fixed keys", { cols: 6, rows: 3, keySize: 80, mode: "fixed" }],
  // The icon next to the key's edge: its chip reaches past it, and stays centred.
  ["small fixed keys", { cols: 6, rows: 3, keySize: 48, mode: "fixed" }],
];

for (const [name, grid] of GRIDS) {
  test(`the chip is centred on its icon, at 140 % of it, on ${name}`, async ({ page }) => {
    await open(page, grid);
    const all = await chips(page);
    expect(all.map((chip) => chip.key).sort()).toEqual([...WITH_CHIP, "Lock", "Side"].sort());
    const off = all.filter((chip) => [chip.x, chip.y, chip.width, chip.height].some((px) => Math.abs(px) > 1));
    expect(off).toEqual([]);
  });
}
