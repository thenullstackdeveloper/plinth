import { expect, type Locator, type Page, test } from "@playwright/test";

import type { PluginDto } from "../src/adapters/panelApi";
import fixture from "../src/testing/fixtures/plugins.json" with { type: "json" };
import { CATALOGUES } from "../src/texts";
import type { UiLanguage } from "../src/texts/languages";
import {
  calls,
  emitPluginStopped,
  emitTemplatePicked,
  type FakeOptions,
  type FakeTemplate,
  game,
  heldAnswers,
  installFakeBackend,
  letAnswerGo,
  TEN_LANGUAGES,
} from "./fakeBackend";
import { enterOn, expectFocus, tabTo } from "./keyboard";
import { expectFits, giveWindow, leaveSection, resizeByHand, settled, SMALL, unreached, widenLetters } from "./windowSize";

/**
 * Plinth settings, in Plugins. What its tests ask of the page, and no more, since how it looks is its own:
 *
 * - Its entry is the last of the menu.
 * - Whether the plugin is on is the only check box there.
 * - Each setting is a group with the name Rust gives it, as the settings of the panel are. It has, in this order, the button
 *   that lowers it, a field with its number, the button that raises it and, while it is the user's, the one that takes the
 *   user's away.
 * - The field is a `spinbutton`: its name is that of the setting, its value is said with its unit, and its description says
 *   who says it.
 *
 * What the numbers are is worked out by the fake backend as Rust does: `fakeConformance.test.ts` compares both.
 */

// The page of the settings window as it opens: `settings_window_spec` in crates/plinth-tauri/src/window.rs.
test.use({ viewport: { width: 1040, height: 660 } });

const NIGHT: FakeTemplate = { key: "night/", label: "Night Shift" };
const PLAIN: FakeTemplate = { key: "plain.yaml", label: "Work" };
/** «Night Shift» on the panel, which has the limits `its`, and «Work», which has none. */
const onNight = (its: Record<string, number>, more: FakeOptions["plugins"] = {}): FakeOptions => ({
  templates: { active: NIGHT, user: [NIGHT, PLAIN] },
  plugins: { templates: { [NIGHT.key]: its }, usedBy: [{ title: "Night Shift", buttons: 2 }], ...more },
});

/** What Rust says of Performance Meter in `tag`. */
const cardIn = (tag: string) => (fixture.asItComes as Record<string, PluginDto>)[tag];
const SETTINGS = ["cpu_warn", "cpu_alarm", "memory_warn", "memory_alarm"] as const;
type Setting = (typeof SETTINGS)[number];

const view = (page: Page): Locator => page.locator(".settings-window__section");
const plugin = (page: Page): Locator => view(page).getByRole("checkbox");
const foot = (page: Page): Locator => page.getByRole("alert");

/** The parts of a setting, in the language of the page. */
function row(page: Page, setting: Setting, tag = "en") {
  const { label } = cardIn(tag).settings.find(({ id }) => id === setting)!;
  const group = view(page).getByRole("group", { name: label, exact: true });
  const buttons = group.getByRole("button");
  return { group, label, field: group.getByRole("spinbutton"), less: buttons.nth(0), more: buttons.nth(1), back: buttons.nth(2), buttons };
}

/** Waits until `setting` has `value`, and it is the user's or not. */
async function expectRow(page: Page, setting: Setting, value: number, isMine: boolean, tag = "en") {
  const { field, buttons } = row(page, setting, tag);
  await expect(field, setting).toHaveValue(String(value));
  await expect(buttons, `${setting} has its way back`).toHaveCount(isMine ? 3 : 2);
}

/** Opens Plinth settings in `tag`, goes to the plugins, and waits until the meter is there. */
async function open(page: Page, options: FakeOptions = {}, tag = "en") {
  await installFakeBackend(page, { language: { offered: TEN_LANGUAGES, system: tag }, ...options });
  await page.goto(`/?lang=${tag}#settings`);
  await enter(page);
}

async function enter(page: Page) {
  const entries = page.locator(".settings-window__menu button");
  await expect(entries).toHaveCount(5);
  await leaveSection(page);
  await entries.last().click();
  await expect(plugin(page)).toBeVisible();
  await settled(page);
}

/** The settings with their clock stopped: only `page.clock.runFor` moves it, so nothing depends on how fast the computer is. */
async function openWithTheClockStopped(page: Page, options: FakeOptions = {}) {
  await page.clock.install();
  await open(page, options);
  // Well ahead: it cannot be stopped at a time that has gone by.
  await page.clock.pauseAt(await page.evaluate(() => Date.now() + 60_000));
}

type Sent = { id: string; setting: string; value: number | null; keep: boolean };
/** The changes of the numbers sent, in order: those that are kept, and those only shown. */
async function sent(page: Page): Promise<{ kept: Sent[]; held: Sent[] }> {
  const all = (await calls(page)).filter(({ cmd }) => cmd === "set_plugin_setting").map(({ args }) => args as Sent);
  return { kept: all.filter(({ keep }) => keep), held: all.filter(({ keep }) => !keep) };
}
const keeping = (setting: Setting, value: number | null): Sent => ({ id: "performance-meter", setting, value, keep: true });

const centre = async (target: Locator) => {
  const { x, y, width, height } = (await target.boundingBox())!;
  return { x: x + width / 2, y: y + height / 2 };
};

// --- C23, C25, C26 and C29: what the page says, as it was agreed in Spanish ---

test("in Spanish it says what was agreed", async ({ page }) => {
  await open(page, { plugins: { mine: { memory_warn: 88 }, usedBy: [{ title: "Night Shift", buttons: 2 }] } }, "es");
  await expect(page.locator(".settings-window__menu button")).toHaveText(["Panel", "Plantillas", "Botones", "Aplicaciones", "Plugins"]);
  await expect(page.locator(".settings-window__menu button").last()).toHaveAttribute("aria-current", "page");
  await expect(view(page).getByRole("heading", { name: "Performance Meter" })).toBeVisible();
  const all = view(page);
  await expect(all).toContainText("De Plinth · 1.0.0");
  await expect(all).toContainText("Enseña la carga del procesador o la memoria en uso, con el dibujo que elijas.");
  await expect(plugin(page)).toBeChecked();
  await expect(all).toContainText("Encendido");
  for (const [setting, value, says] of [
    ["cpu_warn", 70, "De serie"],
    ["cpu_alarm", 80, "De serie"],
    ["memory_warn", 88, "Tuyo"],
    ["memory_alarm", 95, "De serie"],
  ] as const) {
    await expectRow(page, setting, value, says === "Tuyo", "es");
    await expect(row(page, setting, "es").group).toContainText(says);
  }
  await expect(row(page, "memory_warn", "es").back).toHaveText("Volver a 85");
  await expect(all).toContainText("Lo tuyo gana siempre.");
  await expect(all).toContainText("Lo usan: Night Shift (2 teclas).");
});

test("one key is one, and every template is there", async ({ page }) => {
  const usedBy = [{ title: "Night Shift", buttons: 2 }, { title: "Mist", buttons: 1 }];
  await open(page, { plugins: { usedBy } }, "es");
  await expect(view(page)).toContainText("Night Shift (2 teclas)");
  await expect(view(page)).toContainText("Mist (1 tecla)");
});

test("with no template that uses it, it does not name one", async ({ page }) => {
  await open(page, {}, "es");
  await expect(view(page)).not.toContainText("Lo usan:");
  await expect(view(page)).not.toContainText("teclas)");
});

test("a number of the template says which, and another template on the panel changes it", async ({ page }) => {
  await open(page, onNight({ cpu_warn: 60 }), "es");
  await expectRow(page, "cpu_warn", 60, false, "es");
  await expect(row(page, "cpu_warn", "es").group).toContainText("De Night Shift");
  await expect(row(page, "cpu_alarm", "es").group).toContainText("De serie");

  // Picked in the tray, with this open.
  await emitTemplatePicked(page, PLAIN.key);
  await expectRow(page, "cpu_warn", 70, false, "es");
  await expect(row(page, "cpu_warn", "es").group).toContainText("De serie");
  await expect(view(page)).not.toContainText("De Night Shift");
  // And over this, where it is always in sight.
  await page.locator(".settings-window__template select").selectOption(NIGHT.key);
  await expectRow(page, "cpu_warn", 60, false, "es");
});

test("mine stays with another template, and says what it would go back to", async ({ page }) => {
  await open(page, onNight({ cpu_warn: 60 }, { mine: { cpu_warn: 50 } }), "es");
  const { back } = row(page, "cpu_warn", "es");
  await expect(back).toHaveText("Volver a 60");
  await emitTemplatePicked(page, PLAIN.key);
  await expect(back).toHaveText("Volver a 70");
  await expectRow(page, "cpu_warn", 50, true, "es");
});

/** C26: it is shown moved, with whose it was and how much. */
for (const { name, options, moved, value, was } of [
  { name: "of the template", options: onNight({ cpu_alarm: 75 }, { mine: { cpu_warn: 90 } }), moved: "cpu_alarm", value: 91, was: [/Night Shift/, /\b75\b/] },
  { name: "under mine", options: onNight({ cpu_warn: 60 }, { mine: { cpu_alarm: 40 } }), moved: "cpu_warn", value: 39, was: [/Night Shift/, /\b60\b/] },
  { name: "as it comes", options: { plugins: { mine: { cpu_warn: 85 } } }, moved: "cpu_alarm", value: 86, was: [/de serie/i, /\b80\b/] },
] as const) {
  test(`a number that crosses mine is moved, and says whose it was: ${name}`, async ({ page }) => {
    await open(page, options, "es");
    await expectRow(page, moved, value, false, "es");
    const { group, field } = row(page, moved, "es");
    for (const said of was) {
      await expect(group).toContainText(said);
      await expect(field).toHaveAccessibleDescription(said);
    }
    // Nobody else's was moved.
    await expect(row(page, "memory_alarm", "es").group).not.toContainText(/\b95\b.*\b95\b/);
  });
}

// --- C24: the numbers are changed ---

test("a tap on + or − is one more or one less, kept once", async ({ page }) => {
  await open(page);
  const { less, more } = row(page, "cpu_warn");
  await more.click();
  await expectRow(page, "cpu_warn", 71, true);
  expect((await sent(page)).kept).toEqual([keeping("cpu_warn", 71)]);
  await less.click();
  await expectRow(page, "cpu_warn", 70, true);
  await less.click();
  await expectRow(page, "cpu_warn", 69, true);
  expect((await sent(page)).kept).toEqual([71, 70, 69].map((value) => keeping("cpu_warn", value)));
  for (const other of ["cpu_alarm", "memory_warn", "memory_alarm"] as const) await expectRow(page, other, cardIn("en").settings.find(({ id }) => id === other)!.value as number, false);
});

for (const { name, hold, letGo } of [
  {
    name: "with the mouse",
    hold: async (page: Page, button: Locator) => {
      const { x, y } = await centre(button);
      await page.mouse.move(x, y);
      await page.mouse.down();
    },
    letGo: (page: Page) => page.mouse.up(),
  },
  {
    name: "with the mouse, let go somewhere else",
    hold: async (page: Page, button: Locator) => {
      const { x, y } = await centre(button);
      await page.mouse.move(x, y);
      await page.mouse.down();
    },
    letGo: async (page: Page) => {
      await page.mouse.move(5, 5);
      await page.mouse.up();
    },
  },
]) {
  test(`held down it goes on, and is kept once, at the end: ${name}`, async ({ page }) => {
    await openWithTheClockStopped(page);
    const { more, field } = row(page, "cpu_warn");
    await hold(page, more);
    await page.clock.runFor(1_500);
    const during = await sent(page);
    expect(during.kept, "nothing is kept while it is down").toEqual([]);
    // One by one, and each is seen on the panel as it is here.
    expect(during.held.length).toBeGreaterThan(2);
    expect(during.held.map(({ value }) => value)).toEqual(during.held.map((_, i) => 71 + i));
    await expect(field).toHaveValue(String(during.held.at(-1)!.value));

    await letGo(page);
    await page.clock.runFor(3_000);
    const after = await sent(page);
    expect(after.kept).toEqual([keeping("cpu_warn", during.held.at(-1)!.value!)]);
    expect(after.held.length, "it goes on no more").toBe(during.held.length);
    await expectRow(page, "cpu_warn", during.held.at(-1)!.value!, true);
  });
}

test("the warning stops under the alarm, and the alarm over the warning", async ({ page }) => {
  await openWithTheClockStopped(page);
  for (const [setting, button, last] of [["cpu_warn", "more", 79], ["cpu_alarm", "more", 100], ["cpu_alarm", "less", 80], ["cpu_warn", "less", 10], ["cpu_alarm", "less", 11]] as const) {
    const before = (await sent(page)).kept.length;
    const { x, y } = await centre(row(page, setting)[button]);
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.clock.runFor(60_000);
    await expect(row(page, setting).field, `${setting}, ${button}`).toHaveValue(String(last));
    await page.mouse.up();
    await page.clock.runFor(1_000);
    const { kept, held } = await sent(page);
    expect(kept.slice(before), `${setting}, ${button}`).toEqual([keeping(setting, last)]);
    for (const { value } of held) expect(value).toBeLessThanOrEqual(100);
  }
  // Once there, one more is nothing.
  const count = async () => (await calls(page)).filter(({ cmd }) => cmd === "set_plugin_setting").length;
  const before = await count();
  const { x, y } = await centre(row(page, "cpu_alarm").less);
  await page.mouse.click(x, y);
  await page.clock.runFor(1_000);
  expect(await count()).toBe(before);
  await expectRow(page, "cpu_alarm", 11, true);
});

/** What is shown is what was asked for last, however late the answers come. */
test("taps faster than the answers are all counted", async ({ page }) => {
  await open(page, { hold: ["set_plugin_setting"] });
  const { more, field } = row(page, "cpu_warn");
  for (let tap = 0; tap < 3; tap += 1) await more.click();
  await expect.poll(async () => (await sent(page)).kept.at(-1)?.value ?? null).toBe(73);
  await expect(field).toHaveValue("73");
  for (let index = (await heldAnswers(page, "set_plugin_setting")) - 1; index >= 0; index -= 1) {
    await letAnswerGo(page, "set_plugin_setting", index);
    await settled(page);
    await expect(field).toHaveValue("73");
  }
  await expectRow(page, "cpu_warn", 73, true);
});

test("a number is written too, and sent once it is whole", async ({ page }) => {
  await open(page);
  const { field } = row(page, "cpu_warn");
  await field.fill("");
  await field.pressSequentially("62");
  await settled(page);
  expect(await sent(page), "nothing is sent half way").toEqual({ kept: [], held: [] });
  await field.press("Enter");
  await expectRow(page, "cpu_warn", 62, true);
  // And by leaving it.
  await field.fill("75");
  await field.blur();
  await expect(row(page, "cpu_warn").field).toHaveValue("75");
  await settled(page);
  expect((await sent(page)).kept).toEqual([keeping("cpu_warn", 62), keeping("cpu_warn", 75)]);

  // What it cannot be is the nearest it can.
  for (const [setting, written, value] of [["cpu_warn", "200", 79], ["cpu_warn", "3", 10], ["cpu_alarm", "5", 11], ["cpu_alarm", "1000", 100]] as const) {
    await row(page, setting).field.fill(written);
    await row(page, setting).field.press("Enter");
    await expectRow(page, setting, value, true);
  }
});

test("what is no number is as if nothing was written", async ({ page }) => {
  await open(page);
  const { field } = row(page, "cpu_warn");
  for (const written of ["", "-", "ab", " "]) {
    await field.fill("");
    await field.pressSequentially(written);
    await field.blur();
    await expect(field, written).toHaveValue("70");
  }
  await settled(page);
  expect(await sent(page)).toEqual({ kept: [], held: [] });
  await expectRow(page, "cpu_warn", 70, false);
});

test("taking mine away goes back to the one there was, and the focus stays in its row", async ({ page }) => {
  await open(page, onNight({ cpu_warn: 60 }, { mine: { cpu_warn: 50, memory_warn: 88 } }));
  for (const [setting, value] of [["cpu_warn", 60], ["memory_warn", 85]] as const) {
    const { back, group } = row(page, setting);
    await back.click();
    await expectRow(page, setting, value, false);
    await expect(group.locator(":focus")).toHaveCount(1);
    expect((await sent(page)).kept.at(-1)).toEqual(keeping(setting, null));
  }
});

// --- C27: on and off ---

test("it is turned off and on, and its numbers stay", async ({ page }) => {
  await open(page, { plugins: { mine: { cpu_warn: 50 } } });
  await plugin(page).click();
  await expect(plugin(page)).not.toBeChecked();
  await expectRow(page, "cpu_warn", 50, true);
  await plugin(page).click();
  await expect(plugin(page)).toBeChecked();
  const all = (await calls(page)).filter(({ cmd }) => cmd === "set_plugin_on").map(({ args }) => args);
  expect(all).toEqual([false, true].map((on) => ({ id: "performance-meter", on })));
});

test("one that was off opens off, and is there as it was left when the window opens again", async ({ page }) => {
  await open(page, { plugins: { off: true, mine: { cpu_alarm: 90 } } });
  await expect(plugin(page)).not.toBeChecked();
  await expectRow(page, "cpu_alarm", 90, true);
  await page.reload();
  await enter(page);
  await expect(plugin(page)).not.toBeChecked();
});

// --- C28: what cannot be kept ---

test("what cannot be kept is told at the foot, and everything is as it was", async ({ page }) => {
  const why = "plugins.json could not be written: access is denied";
  await open(page, { plugins: { mine: { cpu_warn: 50 }, fail: why } });
  const expectAsItWas = async () => {
    await expect(foot(page)).toHaveText(why);
    await expectRow(page, "cpu_warn", 50, true);
    await expectRow(page, "cpu_alarm", 80, false);
    await expect(plugin(page)).toBeChecked();
  };
  await row(page, "cpu_warn").more.click();
  await expectAsItWas();
  await row(page, "cpu_alarm").less.click();
  await expectAsItWas();
  await row(page, "cpu_warn").back.click();
  await expectAsItWas();
  await plugin(page).click();
  await expectAsItWas();
  const { field } = row(page, "cpu_alarm");
  await field.fill("90");
  await field.press("Enter");
  await expectAsItWas();
  // Another section has nothing to do with it.
  await page.locator(".settings-window__menu button").first().click();
  await expect(foot(page)).toHaveCount(0);
});

test("what was chosen and could not be read is told, until it is", async ({ page }) => {
  await open(page, { plugins: { unread: UNREAD } }, "es");
  const why = view(page).getByText(UNREAD);
  await expect(why).toBeVisible();
  // The rest is there all the same, as it comes, and can be changed.
  await expectRow(page, "cpu_warn", 70, false, "es");
  await row(page, "cpu_warn", "es").more.click();
  await expectRow(page, "cpu_warn", 71, true, "es");
  await expect(why).toHaveCount(0);
  await expect(view(page)).not.toContainText("plugins.json");
});

// --- C16: one that stopped ---

test("one that stopped is off and says why, and turning it on tries it again", async ({ page }) => {
  await open(page, { plugins: { stopped: "outOfTime" } });
  const why = fixture.stopped.en.outOfTime;
  await expect(plugin(page)).not.toBeChecked();
  await expect(view(page).getByText(why)).toBeVisible();
  await plugin(page).click();
  await expect(plugin(page)).toBeChecked();
  await expect(view(page).getByText(why)).toHaveCount(0);
  // It fails again with the window open.
  await emitPluginStopped(page, "failed");
  await expect(plugin(page)).not.toBeChecked();
  await expect(view(page).getByText(fixture.stopped.en.failed)).toBeVisible();
});

for (const tag of ["en", "es"] as const) {
  test(`the panel says once that one stopped, in ${tag}, until it is tapped`, async ({ page }) => {
    await installFakeBackend(page, { pages: [[game("map", "Mapa", 0, 0)]], language: { offered: TEN_LANGUAGES, system: tag } });
    await page.goto(`/?lang=${tag}`);
    await expect(page.getByRole("button", { name: "Mapa" })).toBeVisible();
    await emitPluginStopped(page, "outOfMemory");
    const strip = page.getByRole("alert");
    await expect(strip).toHaveCount(1);
    const [title, reason] = await strip.locator("p").allTextContents();
    expect(title).toContain("Performance Meter");
    expect(reason).toBe(fixture.stopped[tag].outOfMemory);
    // Nothing of what it says takes it away but a tap.
    await strip.click();
    await expect(strip).toHaveCount(0);
  });
}

test("the panel says that one stopped before its page was there to hear it", async ({ page }) => {
  await installFakeBackend(page, { pages: [[game("map", "Mapa", 0, 0)]], plugins: { stopped: "failed", untold: true } });
  await page.goto("/");
  const strip = page.getByRole("alert");
  await expect(strip.locator("p")).toHaveText([/Performance Meter/, fixture.stopped.en.failed]);
  await strip.click();
  await expect(strip).toHaveCount(0);
  expect((await calls(page)).filter(({ cmd }) => cmd === "take_plugin_stops").length).toBeGreaterThan(0);
});

test("the panel says nothing of one that stopped and was told already", async ({ page }) => {
  await installFakeBackend(page, { pages: [[game("map", "Mapa", 0, 0)]], plugins: { stopped: "failed" } });
  await page.goto("/");
  await expect(page.getByRole("button", { name: "Mapa" })).toBeVisible();
  await expect.poll(async () => (await calls(page)).some(({ cmd }) => cmd === "take_plugin_stops")).toBe(true);
  await settled(page);
  await expect(page.getByRole("alert")).toHaveCount(0);
});

// --- C42: the keyboard, a screen reader and the ten languages ---

test("everything is done with the keyboard, and the focus is never lost", async ({ page }) => {
  await open(page, { plugins: { mine: { memory_warn: 88 } } });
  const entry = page.locator(".settings-window__menu button").last();
  await enterOn(page, page.locator(".settings-window__menu button").first(), "Panel");
  await enterOn(page, entry, "Plugins");
  await expect(plugin(page)).toBeVisible();

  await tabTo(page, plugin(page), "the switch");
  await page.keyboard.press("Space");
  await expect(plugin(page)).not.toBeChecked();
  await expectFocus(page, "Space on the switch");
  await page.keyboard.press("Space");
  await expect(plugin(page)).toBeChecked();

  const warn = row(page, "cpu_warn");
  await enterOn(page, warn.more, "+");
  await expectRow(page, "cpu_warn", 71, true);
  await page.keyboard.press("Space");
  await expectRow(page, "cpu_warn", 72, true);
  await enterOn(page, warn.less, "−");
  await expectRow(page, "cpu_warn", 71, true);
  await tabTo(page, warn.field, "the number");
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.type("78");
  await page.keyboard.press("Enter");
  await expectRow(page, "cpu_warn", 78, true);
  await expectFocus(page, "a number written");

  // Where there is no more, the button may be off: the focus is not lost with it.
  await enterOn(page, warn.more, "+, up to the last");
  await expectRow(page, "cpu_warn", 79, true);
  await expectFocus(page, "the last one there is");

  for (const setting of ["cpu_warn", "memory_warn"] as const) {
    await enterOn(page, row(page, setting).back, `the way back of ${setting}`);
    await expectRow(page, setting, setting === "cpu_warn" ? 70 : 85, false);
    await expectFocus(page, `the way back of ${setting}, which goes`);
    await expect(row(page, setting).group.locator(":focus")).toHaveCount(1);
  }
  // Every control is reached, one after another.
  for (const setting of SETTINGS) {
    for (const part of ["less", "field", "more"] as const) await tabTo(page, row(page, setting)[part], `${part} of ${setting}`);
  }
});

test("a key that is held down goes on, and is kept once", async ({ page }) => {
  await openWithTheClockStopped(page);
  const { more } = row(page, "cpu_warn");
  await more.focus();
  // The second and the rest are those the keyboard repeats.
  for (let turn = 0; turn < 5; turn += 1) {
    await page.keyboard.down("Enter");
    await page.clock.runFor(40);
  }
  expect((await sent(page)).kept, "nothing is kept while it is down").toEqual([]);
  expect((await sent(page)).held.length).toBeGreaterThan(1);
  await page.keyboard.up("Enter");
  await page.clock.runFor(2_000);
  const { kept, held } = await sent(page);
  expect(kept).toEqual([keeping("cpu_warn", held.at(-1)!.value!)]);
  await expectRow(page, "cpu_warn", kept[0].value!, true);
});

/** The value with its unit, as each language writes it: `70%`, `70 %`. */
const percent = (tag: string, n: number) => new Intl.NumberFormat(tag, { style: "percent" }).format(n / 100).replace(/\s/g, " ");

test("a screen reader hears the name, the value with its unit and who says it", async ({ page }) => {
  await open(page, onNight({ cpu_alarm: 75 }, { mine: { cpu_warn: 50 } }), "es");
  for (const [setting, value, who] of [["cpu_warn", 50, "Tuyo"], ["cpu_alarm", 75, "De Night Shift"], ["memory_warn", 85, "De serie"]] as const) {
    const { field, label, less, more, back } = row(page, setting, "es");
    await expect(field).toHaveAccessibleName(label);
    const said = (await field.getAttribute("aria-valuetext")) ?? "";
    expect(said.replace(/\s/g, " "), setting).toBe(percent("es", value));
    await expect(field).toHaveAccessibleDescription(new RegExp(who));
    // The unit is seen too.
    await expect(row(page, setting, "es").group).toContainText("%");
    // A sign alone says nothing, nor does a word that is the same in the four.
    for (const button of [less, more, ...(who === "Tuyo" ? [back] : [])]) await expect(button).toHaveAccessibleName(/\p{L}{3}/u);
    await expect(less).not.toHaveAccessibleName((await more.getAttribute("aria-label")) ?? "");
  }
  // The check box says what it turns on, and not only that it is on.
  await expect(plugin(page)).toHaveAccessibleName(/\p{L}{3}/u);
});

/** The texts under `root` that end in an ellipsis, the names of the templates too. It runs in the page. */
function shortened(root: Element): string[] {
  const all = [...root.querySelectorAll<HTMLElement>("*")];
  return all.filter((one) => getComputedStyle(one).textOverflow === "ellipsis" && one.scrollWidth > one.clientWidth).map((one) => one.textContent ?? "");
}

/** As long as one can be and be whole in the list over the page. */
const LONG = "Night Shift for the small touch panel";
/** As long as people can make it. */
const LONGEST = "W".repeat(8).concat(" a name of 80 letters, the most that a template can be called by those who ").padEnd(80, "x").slice(0, 80);
/** As long as what Windows says of a file another program has. */
const UNREAD =
  "No se pudo leer plugins.json: El proceso no tiene acceso al archivo porque está siendo utilizado por otro proceso. (os error 32)";
/** Each state with all there is to read in it. */
const STATES: { name: string; options: FakeOptions }[] = [
  { name: "as it comes, on no template", options: {} },
  {
    name: "with mine, one of the template and one moved",
    options: onNight({ cpu_alarm: 75, memory_alarm: 90 }, { mine: { cpu_warn: 90, memory_warn: 80 } }),
  },
  {
    name: "with every one moved, and long names",
    options: {
      templates: { active: { key: "long/", label: LONG }, user: [{ key: "long/", label: LONG }] },
      plugins: {
        templates: { "long/": { cpu_warn: 60, cpu_alarm: 75, memory_warn: 70, memory_alarm: 90 } },
        mine: { cpu_warn: 99, memory_alarm: 20 },
        usedBy: ["Night Shift", "Mist", LONG, LONGEST, "Desktop", "Features"].map((title, i) => ({ title, buttons: i + 1 })),
      },
    },
  },
  { name: "stopped", options: { plugins: { stopped: "outOfMemory", usedBy: [{ title: "Night Shift", buttons: 2 }] } } },
  { name: "with a file that could not be read", options: { plugins: { unread: UNREAD } } },
];

for (const tag of Object.keys(CATALOGUES) as UiLanguage[]) {
  for (const { name, options } of STATES) {
    test(`in ${tag} nothing is cut, and the window grows for it: ${name}`, async ({ page }) => {
      await widenLetters(page, tag);
      await giveWindow(page);
      await open(page, options, tag);
      if (options.plugins?.stopped !== undefined) await expect(view(page)).toContainText(fixture.stopped[tag].outOfMemory);
      if (options.plugins?.unread !== undefined) await expect(view(page)).toContainText(options.plugins.unread);
      await expectFits(page, `${tag}: Plugins, ${name}`);
      expect(await view(page).evaluate(shortened)).toEqual([]);
      // Each setting is in one line: its name, its number and who says it.
      for (const setting of SETTINGS) {
        const { group, less, field, more } = row(page, setting, tag);
        await expect(group).toBeVisible();
        const middles = await Promise.all([less, field, more].map(async (part) => (await centre(part)).y));
        expect(Math.max(...middles) - Math.min(...middles), setting).toBeLessThan(4);
      }
    });
  }
}

test("a template with a name of 80 letters takes nothing out of sight", async ({ page }) => {
  const named = { key: "long/", label: LONGEST };
  await giveWindow(page);
  await open(page, {
    templates: { active: named, user: [named] },
    plugins: { templates: { "long/": { cpu_warn: 60, cpu_alarm: 75 } }, mine: { cpu_warn: 90, memory_warn: 88 }, usedBy: [{ title: LONGEST, buttons: 12 }] },
  });
  for (const size of [null, SMALL]) {
    if (size !== null) await resizeByHand(page, size);
    const across = await view(page).evaluate((root) => Math.max(...[root, ...root.querySelectorAll("*")].filter((one) => getComputedStyle(one).overflowX !== "visible" && !one.matches("input")).map((one) => one.scrollWidth - one.clientWidth), 0));
    expect(across).toBeLessThanOrEqual(0);
    expect(await page.evaluate(unreached)).toEqual([]);
  }
});
