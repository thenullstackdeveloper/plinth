import { expect, type Page, test } from "@playwright/test";

import {
  contrastProblems,
  emitPanelChanged,
  type FakeOptions,
  type HeldCommand,
  heldAnswers,
  holdAnswers,
  installFakeBackend,
  letAnswerGo,
  TEN_LANGUAGES,
  THREE_DISPLAYS,
} from "./fakeBackend";
import { drawnWrong } from "./drawnWrong";
import { giveWindow, OPENED, settled, sizeOf, sizesAsked, SMALL, unreached } from "./windowSize";

// The window of Plinth settings grows with what is in it. What each section needs, in every language, is looked at with the
// rest of that section, by `expectFits`; here, when it is asked for, but while something is written, which is with the buttons. Its size changes once for each thing that is done.

const MINE = { key: "editor.yaml", label: "editor" };
const FULL: FakeOptions = {
  displays: THREE_DISPLAYS,
  contrast: contrastProblems(12),
  templates: { user: [MINE, { key: "raid/", label: "Raid", game: "V Rising" }], active: MINE },
  applications: { saved: ["Enshrouded", "Discord"].map((name) => ({ program: `${name}.exe`, name, template: "raid/" })) },
};

/** Opens the settings in the language `tag`, whatever they still wait for. */
async function open(page: Page, tag = "de", options: FakeOptions = {}): Promise<void> {
  await installFakeBackend(page, { ...FULL, language: { offered: TEN_LANGUAGES, system: tag }, ...options });
  await page.goto(`/?lang=${tag}#settings`);
  await expect(page.locator(".settings-window__menu button")).toHaveCount(5);
}

/** The sections of the menu, in its order. */
const SECTIONS = ["panel", "library", "buttons", "applications", "plugins"] as const;
const goTo = (page: Page, section: (typeof SECTIONS)[number]) => page.locator(".settings-window__menu button").nth(SECTIONS.indexOf(section)).click();

/** What is asked for while `act` is done and until all it brings is there. */
async function askedBy(page: Page, act: () => Promise<unknown>): Promise<number> {
  const before = (await sizesAsked(page)).length;
  await act();
  await settled(page);
  return (await sizesAsked(page)).length - before;
}

/** Lets go what is kept of `commands`, one answer at a time, each painted before the next, also those that come of others. */
async function letAllGo(page: Page, commands: HeldCommand[]): Promise<number> {
  const gone: Partial<Record<HeldCommand, number>> = {};
  let count = 0;
  for (let isAny = true; isAny; ) {
    isAny = false;
    for (const command of commands) {
      const at = gone[command] ?? 0;
      if ((await heldAnswers(page, command)) <= at) continue;
      await letAnswerGo(page, command, at);
      gone[command] = at + 1;
      count += 1;
      isAny = true;
      await settled(page);
    }
  }
  return count;
}

for (const [section, commands] of [
  ["library", ["list_templates", "display_settings"]],
  ["buttons", ["open_editor", "look_edit", "check_edit", "copy_name"]],
  ["applications", ["list_applications", "list_templates"]],
  ["plugins", ["list_plugins"]],
] as [(typeof SECTIONS)[number], HeldCommand[]][]) {
  test(`going to ${section} changes the size once at most, however late each answer comes`, async ({ page }) => {
    await giveWindow(page, { opened: SMALL });
    await open(page);
    await settled(page);
    for (const command of commands) await holdAnswers(page, command);
    let answers = 0;
    const asked = await askedBy(page, async () => {
      await goTo(page, section);
      await settled(page);
      answers = await letAllGo(page, commands);
    });
    expect(answers, "something was waited for").toBeGreaterThan(0);
    expect(asked).toBeLessThanOrEqual(1);
    expect(await page.evaluate(drawnWrong), "and it is the size it needs").toEqual([]);
  });
}

test("opening the settings changes the size once at most, however late each answer comes", async ({ page }) => {
  const commands: HeldCommand[] = ["display_settings", "template_checks", "language_settings", "list_templates"];
  await giveWindow(page);
  await installFakeBackend(page, { ...FULL, language: { offered: TEN_LANGUAGES, system: "de" }, hold: commands });
  await page.goto("/?lang=de#settings");
  await settled(page);
  expect(await letAllGo(page, commands)).toBeGreaterThanOrEqual(commands.length);
  await expect(page.locator(".settings-window__options li")).toHaveCount(12);
  expect(await sizesAsked(page)).toHaveLength(1);
  expect(await page.evaluate(drawnWrong)).toEqual([]);
});

test("each thing that is done changes the size once at most, and it never gets smaller", async ({ page }) => {
  await giveWindow(page, { opened: SMALL });
  // With little to say of the panel at first.
  await open(page, "de", { contrast: [] });
  await settled(page);
  let before = await sizeOf(page);
  let grown = 0;
  const once = async (what: string, act: () => Promise<unknown>) => {
    expect(await askedBy(page, act), what).toBeLessThanOrEqual(1);
    const now = await sizeOf(page);
    expect(now.width, what).toBeGreaterThanOrEqual(before.width);
    expect(now.height, what).toBeGreaterThanOrEqual(before.height);
    if (now.width > before.width || now.height > before.height) grown += 1;
    before = now;
    expect(await page.evaluate(drawnWrong), what).toEqual([]);
  };
  const press = (selector: string, nth = 0) => page.locator(selector).nth(nth).click();

  await once("the buttons", () => goTo(page, "buttons"));
  await once("a button", () => press('.editor-panel [data-button="map"]'));
  await once("how it looks", () => press(".editor-card [role=tab]", 3));
  await once("a tone", () => press(".tone-picker__one", 1));
  await once("another button", () => press('.editor-panel [data-button="build"]'));
  await once("the list of icons", async () => {
    await press(".editor-card [role=tab]", 3);
    await press(".look-panel__icon button");
    await expect(page.locator(".icon-picker[open]")).toBeVisible();
  });
  await once("closing it", () => page.keyboard.press("Escape"));
  await once("the pages", () => press(".editor__pages"));
  await once("the whole template", () => press(".page-tree [role=treeitem]"));
  await once("the applications, asking first what to do with the changes or not", () => goTo(page, "applications"));
  await once("adding one", () => page.locator(".settings-window__applications button").last().click());
  await once("the templates", () => goTo(page, "library"));
  await once("a new one", () => press(".library__new"));
  await once("without it", () => page.keyboard.press("Escape"));
  await once("the plugins", () => goTo(page, "plugins"));
  await once("one of its numbers", () => page.locator(".settings-window__section fieldset button").first().click());
  // More to say of the template on the panel, which is only listed there.
  await emitPanelChanged(page, { contrast: contrastProblems(12) });
  await once("the panel", () => goTo(page, "panel"));
  await once("back at the templates", () => goTo(page, "library"));
  expect(grown, "it grew on the way, or this says nothing").toBeGreaterThan(0);
  // All of it has been here before: it is large enough for each.
  for (const section of SECTIONS) expect(await askedBy(page, () => goTo(page, section)), section).toBe(0);
});

for (const section of SECTIONS) {
  test(`with no room to grow, ${section} is reached whole by scrolling`, async ({ page }) => {
    for (const room of [OPENED, SMALL]) {
      await giveWindow(page, { opened: room, room });
      await open(page);
      await goTo(page, section);
      await settled(page);
      expect(await sizeOf(page)).toEqual(room);
      expect(await page.evaluate(unreached), `${room.width} × ${room.height}`).toEqual([]);
      await page.goto("about:blank");
    }
  });
}
