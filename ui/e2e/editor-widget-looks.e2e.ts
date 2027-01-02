import { expect, type Page, test } from "@playwright/test";

import type { EditButton, EditTemplate, PartValue } from "../src/adapters/panelApi";
import rustSays from "../src/testing/fixtures/editor-says.json" with { type: "json" };
import type { UiLanguage } from "../src/texts/languages";
import {
  allBack,
  backOf,
  buttonOf,
  chooseOf,
  colourCode,
  colourDialog,
  colourOf,
  drawing,
  expectDrawing,
  look,
  meter,
  METERED,
  metered,
  nameField,
  numberSeen,
  openMetered,
  paint,
  param,
  partOf,
  parts,
  PARTS,
  savedDraft,
  small,
  swatchOf,
  tabs,
  turnOf,
  widgetPanel,
} from "./editorWidgets";
import { calls, emitLanguageChanged, type FakeEditor, type FakeOptions, type FakePick, TEN_LANGUAGES } from "./fakeBackend";
import { enterOn, expectFocus, tabTo } from "./keyboard";
import { expectFits, giveWindow, widenLetters } from "./windowSize";
import { windowsLetters } from "./windowsLetters";

// The page of the settings window as it opens, as in settings.e2e.ts.
test.use({ viewport: { width: 1040, height: 660 } });

const undo = (page: Page) => page.locator(".editor__foot").getByRole("button", { name: "Undo", exact: true });
const redo = (page: Page) => page.locator(".editor__foot").getByRole("button", { name: "Redo", exact: true });
const save = (page: Page) => page.locator(".editor__save");
const folderQuestion = (page: Page) => page.locator(".folder-dialog[open]");
const keysSaid = (page: Page) => parts(page).locator(".widget-parts__keys");
const warning = (page: Page) => parts(page).getByRole("status");

const svgOf = (colour: string) => `data:image/svg+xml;base64,${btoa(`<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="8" height="8" fill="${colour}"/></svg>`)}`;
const FIRE: FakePick = { name: "fire.svg", uri: svgOf("#c03010"), width: 8, height: 8 };
const LARGE: FakePick = { name: "photo.jpg", uri: svgOf("#10c030"), width: 1024, height: 683, was: [3000, 2000] };
const REFUSED = { refuse: { message: "`notes.txt` is not a picture Plinth can read.", original: null } };

/** As the template of a folder, where a colour asks nothing. */
function inFolder(options: FakeOptions = metered()): FakeOptions {
  const active = { key: "editor/", label: "editor/" };
  return { ...options, templates: { active, user: [active] } };
}

/** `METERED` with two radars, `radar` and `bar`, in one page; and `gauge`. */
const TWO = (editor: FakeEditor = {}): FakeOptions => inFolder(metered({ bar: { widget: meter("radar"), look: buttonOf("radar").look } }, editor));

/** What was sent the last time of the looks of Performance Meter. */
const looksIn = (draft: EditTemplate) => draft.widgetLooks?.["performance-meter"];
const colour = (code: string): PartValue => ({ kind: "colour", colour: code });
/** The picture painted behind a key of the small panel; null without one. */
const behind = async (page: Page, id: string) => {
  const image = small(page, id).locator(".editor-panel__image");
  return (await image.count()) === 0 ? null : image.getAttribute("src");
};
const argsOf = async (page: Page, cmd: string) => (await calls(page)).filter((one) => one.cmd === cmd).map(({ args }) => args as Record<string, unknown>);

// --- Its colours ---

test("a colour paints every key with that look at once, and says before how many it changes", async ({ page }) => {
  await openMetered(page, TWO());
  await small(page, "radar").click();
  await expect(parts(page)).toHaveAccessibleName("Radar in this template");
  await expect(parts(page)).toContainText("Radar in this template");
  await expect(keysSaid(page)).toHaveText("Changes 2 keys of this template");
  await colourOf(page, "signal").click();
  await expect(colourDialog(page)).toHaveAccessibleName("Signal");
  await expect(colourCode(page)).toHaveValue(PARTS.radar.signal);
  await colourCode(page).fill("#ffcc00");
  // With the dialog open: it is seen as it is chosen.
  for (const id of ["radar", "bar"]) await expectDrawing(page, id, { colour: "#ffcc00" });
  await expectDrawing(page, "gauge", { colour: PARTS.gauge.fill }, "another look stays");
  await page.keyboard.press("Escape");
  await expect(colourOf(page, "signal")).toBeFocused();
  expect(await swatchOf(page, "signal")).toBe("rgb(255, 204, 0)");

  const draft = await savedDraft(page);
  expect(looksIn(draft)).toEqual({
    radar: { signal: colour("#ffcc00"), signal_alarm: colour(PARTS.radar.signal_alarm), turn: { kind: "time", ms: 2000 } },
    gauge: { fill: colour(PARTS.gauge.fill) },
  });
  expect(draft.buttons, "no button is another one").toEqual(METERED.buttons.map((button) => (button.id === "bar" ? { ...button, widget: meter("radar"), look: buttonOf("radar").look } : button)));
  await expect(save(page), "nothing is left to save").toBeDisabled();
  await expectDrawing(page, "bar", { colour: "#ffcc00" });
});

test("the picker of the system changes it too, and what is gone over is undone at once", async ({ page }) => {
  await openMetered(page, TWO());
  await small(page, "radar").click();
  await colourOf(page, "signal").click();
  const picker = colourDialog(page).locator('input[type="color"]');
  for (const code of ["#ff0000", "#00ff00", "#0000ff"]) await picker.fill(code);
  await expectDrawing(page, "bar", { colour: "#0000ff" });
  await page.keyboard.press("Escape");
  await undo(page).click();
  await expectDrawing(page, "bar", { colour: PARTS.radar.signal });
  await expect(undo(page)).toBeDisabled();
});

test("how many keys it changes counts those of every page and folder, and only those with that look", async ({ page }) => {
  const radar = { ...buttonOf("radar"), widget: meter(null) };
  const { place } = radar;
  if (place.kind !== "page") throw new Error("it is on a page");
  const options = inFolder();
  const inRaid = { ...place, folder: "raid", page: "one" };
  const more: EditButton[] = [
    { ...radar, id: "other", place: { ...place, page: "more" }, row: 0, col: 0 },
    { ...radar, id: "raid", place: inRaid, row: 0, col: 0 },
    { ...buttonOf("map"), id: "back", place: inRaid, row: 0, col: 1, tap: { kind: "app", action: "app.back" } },
    { ...buttonOf("map"), id: "open", row: 2, col: 1, tap: { kind: "app", action: "app.open_folder:raid" } },
    { ...radar, id: "clock", row: 2, col: 2, widget: { ...meter("radar"), name: "my-clock" } },
  ];
  const [first] = METERED.pages;
  const template: EditTemplate = {
    ...METERED,
    pages: [...METERED.pages, { ...first, place: { ...place, page: "more" } }, { ...first, place: inRaid }],
    folders: [{ id: "raid", name: "Raid", nameLanguage: null, afterPress: "stay", parent: null }],
    buttons: [...METERED.buttons, ...more],
  };
  await openMetered(page, { ...options, editor: { ...options.editor, template } });
  await small(page, "radar").click();
  await expect(keysSaid(page)).toHaveText("Changes 3 keys of this template");
  await look(page, "gauge").click();
  await expect(parts(page)).toHaveAccessibleName("Gauge in this template");
  await expect(keysSaid(page)).toHaveText("Changes 2 keys of this template");
  await look(page, "bar").click();
  await expect(keysSaid(page), "with the one there was").toHaveText("Changes 2 keys of this template");
  await small(page, "gauge").click();
  await expect(keysSaid(page), "only itself").toHaveText("Changes 1 key of this template");
});

test("each look has its own parts, and a change of one is not of another", async ({ page }) => {
  await openMetered(page, TWO());
  await small(page, "radar").click();
  const names = () => parts(page).locator("[data-part]").evaluateAll((all) => all.map((one) => one.getAttribute("data-part")));
  expect((await names()).sort()).toEqual(["border_alarm", "glass", "glass_alarm", "key_alarm", "mark", "signal", "signal_alarm", "text_alarm", "turn"]);
  await paint(page, "key_alarm", "#102030");
  await small(page, "gauge").click();
  expect((await names()).filter((name) => name?.startsWith("glass")), "one for each level that changes the key").toEqual(["glass", "glass_warn", "glass_alarm"]);
  expect(await names()).toHaveLength(12);
  await expect(partOf(page, "turn")).toHaveCount(0);
  await expect(backOf(page, "key_alarm"), "it is of the radar").toHaveCount(0);
  await paint(page, "fill", "#ffcc00");
  const sent = looksIn(await savedDraft(page));
  expect(sent?.gauge).toEqual({ fill: colour("#ffcc00") });
  expect(sent?.radar.key_alarm).toEqual(colour("#102030"));
});

test("what nobody writes is seen as it is painted, moved by Plinth if it had to be", async ({ page }) => {
  // Not the one of the theme: the one Rust says.
  await openMetered(page, TWO({ widgetParts: {}, movedParts: { radar: { mark: "#e6505d", key_alarm: "#491d20" } } }));
  await small(page, "radar").click();
  await expect.poll(() => swatchOf(page, "mark")).toBe("rgb(230, 80, 93)");
  await expect.poll(() => swatchOf(page, "key_alarm")).toBe("rgb(73, 29, 32)");
  await colourOf(page, "mark").click();
  await expect(colourCode(page)).toHaveValue("#e6505d");
  await page.keyboard.press("Escape");
  // To look at it is not to change it.
  await expect(save(page)).toBeDisabled();
  await expect(backOf(page, "mark")).toHaveCount(0);
});

test("a colour that is not told from its key is used as it is, and it is said there, in the words of the editor", async ({ page }) => {
  const badParts = [{ look: "radar", part: "signal", colour: "#202020", ratio: 1.13, required: 3 }];
  await openMetered(page, TWO({ badParts }));
  await small(page, "radar").click();
  await expect(warning(page)).toHaveText("");
  await paint(page, "signal", "#202020");
  await expectDrawing(page, "radar", { colour: "#202020" });
  await expect(warning(page)).toContainText("Too little contrast to see well:");
  await expect(warning(page)).toContainText(/Signal.*1\.1.*3/i);
  // It can be saved all the same, and it is said in the other key too.
  expect(looksIn(await savedDraft(page))?.radar.signal).toEqual(colour("#202020"));
  await small(page, "bar").click();
  await expect(warning(page)).toContainText(/Signal/i);
  await small(page, "gauge").click();
  await expect(warning(page)).toHaveText("");
  await small(page, "radar").click();
  await paint(page, "signal", "#ffffff");
  await expect(warning(page)).toHaveText("");
});

// --- Back to what it comes with ---

test("one goes back alone and all of them at once, each in one step and only while there is something to take back", async ({ page }) => {
  await openMetered(page, TWO());
  await small(page, "radar").click();
  for (const part of ["signal", "signal_alarm", "turn"]) await expect(backOf(page, part), part).toHaveCount(1);
  for (const part of ["mark", "key_alarm", "glass"]) await expect(backOf(page, part), part).toHaveCount(0);
  await backOf(page, "signal").click();
  await expect(backOf(page, "signal")).toHaveCount(0);
  await expect.poll(async () => (await swatchOf(page, "signal")) !== "rgb(125, 255, 160)").toBe(true);
  await expect(allBack(page)).toHaveCount(1);
  await allBack(page).click();
  await expect(allBack(page)).toHaveCount(0);
  await expect(parts(page).locator(".widget-parts__back")).toHaveCount(0);
  await expect(turnOf(page)).toHaveValue("4000");

  await undo(page).click();
  await expect(backOf(page, "turn")).toHaveCount(1);
  await expect(backOf(page, "signal")).toHaveCount(0);
  await undo(page).click();
  await expectDrawing(page, "bar", { colour: PARTS.radar.signal });
  await expect(undo(page)).toBeDisabled();
  await redo(page).click();
  await redo(page).click();
  expect(looksIn(await savedDraft(page))).toEqual({ gauge: { fill: colour(PARTS.gauge.fill) } });
  // And once it is saved it is undone too.
  await undo(page).click();
  await undo(page).click();
  const draft = await savedDraft(page);
  expect(looksIn(draft)?.radar.signal).toEqual(colour(PARTS.radar.signal));
  const [first, second] = await argsOf(page, "save_edit");
  expect(second.base, "of the text there was").toBe(first.base);
  // Another look has nothing to take back, or has its own.
  await look(page, "bar").click();
  await expect(allBack(page)).toHaveCount(0);
});

// --- Its pictures and its turn ---

test("a picture is chosen for the key of a look, is seen at once and is taken away", async ({ page }) => {
  await openMetered(page, TWO({ picks: [FIRE, LARGE, null, REFUSED] }));
  await small(page, "radar").click();
  await expect(partOf(page, "glass")).toHaveAccessibleName("Glass");
  await chooseOf(page, "glass").click();
  await expect(partOf(page, "glass")).toContainText("fire.svg");
  for (const id of ["radar", "bar"]) await expect.poll(() => behind(page, id), id).toBe(FIRE.uri);
  expect(await behind(page, "gauge")).toBeNull();
  expect((await argsOf(page, "pick_picture"))[0]).toEqual({ use: "image" });

  // Another one in its place, which was made smaller and says so; then none is chosen, and then one that is no picture.
  await chooseOf(page, "glass").click();
  await expect.poll(() => behind(page, "bar")).toBe(LARGE.uri);
  await expect(parts(page)).toContainText("3000 × 2000");
  await chooseOf(page, "glass").click();
  await chooseOf(page, "glass").click();
  await expect(parts(page).getByRole("alert")).toContainText("notes.txt");
  expect(await behind(page, "bar"), "the one there was stays").toBe(LARGE.uri);

  const sent = looksIn(await savedDraft(page))?.radar.glass;
  expect(sent).toEqual({ kind: "image", image: { kind: "new", id: 2 } });
  await expect(save(page), "nothing is left to save").toBeDisabled();
  await expect(partOf(page, "glass")).toContainText("photo.jpg");
  await expect.poll(() => behind(page, "radar"), "it is the file now").toBe(LARGE.uri);
  await backOf(page, "glass").click();
  await expect.poll(() => behind(page, "radar")).toBeNull();
  await undo(page).click();
  await expect.poll(() => behind(page, "radar")).toBe(LARGE.uri);
});

/** Limits of the user that put what is seen in small, 46 % of the processor and 61 % of the memory, in each level. */
const IN_LEVEL = {
  ok: {},
  warn: { cpu_warn: 40, memory_warn: 60 },
  alarm: { cpu_warn: 30, cpu_alarm: 40, memory_warn: 50, memory_alarm: 60 },
} as const;

for (const id of ["gauge", "bar"] as const) {
  test(`the picture of the warning of the ${id} is chosen, seen, saved, undone and taken back`, async ({ page }) => {
    await openMetered(page, { ...inFolder(metered({}, { picks: [FIRE, LARGE] })), plugins: { mine: IN_LEVEL.warn } });
    await small(page, id).click();
    await expect.poll(async () => (await drawing(page, id))?.level).toBe("warn");
    expect(await behind(page, id), "without one, the colour of the warning alone").toBeNull();
    const amber = () => small(page, id).evaluate((key) => getComputedStyle(key).backgroundColor);
    const before = await amber();

    await expect(partOf(page, "glass_warn")).toHaveAccessibleName("Glass in the warning");
    // Between the one of always and that of the alarm, as it is read.
    const places = await Promise.all(["glass", "glass_warn", "glass_alarm"].map(async (part) => (await partOf(page, part).boundingBox())!));
    for (const [at, next] of places.slice(1).entries()) {
      const one = places[at];
      expect(next.y >= one.y + one.height || (next.x >= one.x + one.width && next.y < one.y + one.height), `${at}: ${JSON.stringify(places)}`).toBe(true);
    }

    await chooseOf(page, "glass_warn").click();
    await expect(partOf(page, "glass_warn")).toContainText("fire.svg");
    await expect.poll(() => behind(page, id)).toBe(FIRE.uri);
    expect(await amber(), "over its colour").toBe(before);
    for (const other of ["radar", "gauge", "bar"].filter((other) => other !== id)) expect(await behind(page, other), other).toBeNull();
    for (const part of ["glass", "glass_alarm"]) await expect(backOf(page, part), part).toHaveCount(0);

    expect(looksIn(await savedDraft(page))?.[id].glass_warn).toEqual({ kind: "image", image: { kind: "new", id: 1 } });
    await expect(save(page), "nothing is left to save").toBeDisabled();
    await expect.poll(() => behind(page, id), "it is the file now").toBe(FIRE.uri);
    await undo(page).click();
    await expect.poll(() => behind(page, id)).toBeNull();
    await expect(backOf(page, "glass_warn")).toHaveCount(0);
    await redo(page).click();
    await expect.poll(() => behind(page, id)).toBe(FIRE.uri);

    await chooseOf(page, "glass_warn").click();
    await expect.poll(() => behind(page, id)).toBe(LARGE.uri);
    await backOf(page, "glass_warn").click();
    await expect.poll(() => behind(page, id)).toBeNull();
    await expect(chooseOf(page, "glass_warn"), "the focus stays in its part").toBeFocused();
    await undo(page).click();
    await expect.poll(() => behind(page, id)).toBe(LARGE.uri);
    await allBack(page).click();
    await expect.poll(() => behind(page, id)).toBeNull();
    expect(looksIn(await savedDraft(page))?.[id]).toBeUndefined();
  });
}

test("each picture of a look is seen only in its level, and that of the warning hides neither of the others", async ({ context }) => {
  const files = { glass: svgOf("#2040c0"), glass_warn: svgOf("#806020"), glass_alarm: svgOf("#604080") };
  const path = (part: string) => `widgets/performance-meter/${part}.svg`;
  const images = Object.fromEntries(Object.entries(files).map(([part, uri]) => [path(part), { uri, mask: false }]));
  const all = Object.fromEntries(Object.keys(files).map((part) => [part, path(part)]));
  const one = { glass_warn: path("glass_warn") };
  for (const [level, part] of [["ok", "glass"], ["warn", "glass_warn"], ["alarm", "glass_alarm"]] as const) {
    const page = await context.newPage();
    const editor = { images: { ...metered().editor?.images, ...images }, widgetParts: { gauge: all, bar: one } };
    await openMetered(page, { ...inFolder(metered({}, editor)), plugins: { mine: IN_LEVEL[level] } });
    for (const id of ["gauge", "bar"]) await expect.poll(async () => (await drawing(page, id))?.level, id).toBe(level);
    await expect.poll(() => behind(page, "gauge"), level).toBe(files[part]);
    expect(await behind(page, "bar"), `${level}, with only that of the warning`).toBe(level === "warn" ? files.glass_warn : null);
    await small(page, "bar").click();
    await expect(partOf(page, "glass_warn")).toContainText("glass_warn.svg");
    await page.close();
  }
});

test("how long a turn is goes from its least to its most, with the one the template has whatever it is", async ({ page }) => {
  await openMetered(page, TWO({ widgetParts: { radar: { turn: "2500ms" } } }));
  await small(page, "radar").click();
  const times = async () => (await turnOf(page).locator("option").evaluateAll((all) => all.map((one) => Number((one as HTMLOptionElement).value))));
  await expect(turnOf(page)).toHaveValue("2500");
  await expect(turnOf(page).locator("option:checked")).toHaveText(/2\.5\s?s/);
  const all = await times();
  expect([all[0], all.at(-1)]).toEqual([1000, 20_000]);
  await turnOf(page).selectOption("20000");
  const turns = () => small(page, "bar").evaluate((key) => [...key.querySelectorAll<HTMLElement>("*")].find((one) => one.shadowRoot !== null)?.style.getPropertyValue("--w-turn").trim());
  await expect.poll(turns).toMatch(/^(20000ms|20s)$/);
  expect(looksIn(await savedDraft(page))?.radar.turn).toEqual({ kind: "time", ms: 20_000 });
  await backOf(page, "turn").click();
  await expect(turnOf(page)).toHaveValue("4000");
  await expect(turnOf(page).locator("option:checked")).toHaveText(/^4\s?s$/);
});

// --- A template of a single file ---

test("a template of a single file asks for its folder for a colour too, once, and with a no nothing changes", async ({ page }) => {
  await openMetered(page, metered({}, { widgetParts: {}, folders: ["Nebla"] }));
  await small(page, "radar").click();
  await paint(page, "signal", "#ffcc00");
  await save(page).click();
  await expect(folderQuestion(page)).toContainText("Nebla");
  await expect(folderQuestion(page), "it says what it is for").toContainText(/colour/i);
  await expect(folderQuestion(page)).toContainText(/picture/i);
  await folderQuestion(page).getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(folderQuestion(page)).toHaveCount(0);
  await expect(save(page), "it is all as it was, with its change").toBeEnabled();
  await expectDrawing(page, "radar", { colour: "#ffcc00" });
  await undo(page).click();
  await expect(save(page)).toBeDisabled();
  await redo(page).click();

  await save(page).click();
  await folderQuestion(page).getByRole("button", { name: "Save", exact: true }).click();
  await expect(page.locator(".editor__status")).toContainText("Nebla");
  await expect(save(page)).toBeDisabled();
  await expectDrawing(page, "radar", { colour: "#ffcc00" });
  await paint(page, "mark", "#00ff00");
  await savedDraft(page);
  await expect(folderQuestion(page), "it is a folder by now").toHaveCount(0);
  await expect(save(page)).toBeDisabled();
});

test("what changes nothing of the looks asks for nothing", async ({ page }) => {
  await openMetered(page, metered({}, { widgetParts: {} }));
  await small(page, "radar").click();
  await paint(page, "signal", "#ffcc00");
  await backOf(page, "signal").click();
  await nameField(page).fill("Load");
  expect(looksIn(await savedDraft(page)) ?? {}).toEqual({});
  await expect(save(page)).toBeDisabled();
  await expect(folderQuestion(page)).toHaveCount(0);
});

// --- When it cannot be changed here ---

test("a file that is only changed by hand says why, and the rest of the card goes on", async ({ page }) => {
  const message = "`widget.yaml` is of another version of Plinth. It can only be changed by hand.";
  await openMetered(page, TWO({ widgetByHand: { message, original: null } }));
  await small(page, "radar").click();
  await expect(parts(page)).toContainText("widget.yaml is of another version of Plinth");
  await expect(parts(page).locator(":enabled:is(button, select, input)")).toHaveCount(0);
  await param(page, "measure").selectOption("memory");
  await numberSeen(page).uncheck();
  expect(buttonOf("radar", await savedDraft(page)).widget).toEqual(meter(null, { measure: "memory" }, true));
});

test("a template that is only looked at, one that is off and one nobody has", async ({ page, context }) => {
  await openMetered(page, TWO({ readOnly: true }));
  await small(page, "radar").click();
  await expect.poll(() => swatchOf(page, "signal")).toBe("rgb(125, 255, 160)");
  await expect(parts(page).locator(":enabled:is(button, select, input)")).toHaveCount(0);

  const off = await context.newPage();
  await openMetered(off, TWO({ widgetsOff: true }));
  await small(off, "radar").click();
  await paint(off, "signal", "#ffcc00");
  await expectDrawing(off, "bar", { colour: "#ffcc00" });

  const nobody = await context.newPage();
  await openMetered(nobody, inFolder(metered({ radar: { widget: { ...meter("round"), name: "my-clock" } } })));
  await small(nobody, "radar").click();
  await expect(widgetPanel(nobody)).toBeVisible();
  await expect(parts(nobody)).toHaveCount(0);
});

// --- With the keyboard, by ear and in every language ---

test("everything of a look is done with the keyboard alone, and the focus is never lost", async ({ page }) => {
  await openMetered(page, TWO({ picks: [FIRE] }));
  await enterOn(page, small(page, "radar"), "a radar in the small panel");
  await enterOn(page, colourOf(page, "signal"), "the signal");
  await expect(colourDialog(page)).toBeVisible();
  await tabTo(page, colourCode(page), "its code");
  await page.keyboard.press("ControlOrMeta+a");
  await page.keyboard.type("#ffcc00");
  await page.keyboard.press("Escape");
  await expect(colourOf(page, "signal"), "the dialog gives it back").toBeFocused();
  await expectDrawing(page, "bar", { colour: "#ffcc00" });

  // What goes with its own press leaves the focus on its part.
  await enterOn(page, backOf(page, "signal"), "the signal back, which goes with it");
  await expect(backOf(page, "signal")).toHaveCount(0);
  await expect(colourOf(page, "signal")).toBeFocused();

  await tabTo(page, turnOf(page), "the turn");
  await page.keyboard.press("4");
  await expect(turnOf(page)).toHaveValue("4000");
  await expectFocus(page, "the turn");
  // What it comes with, if it is chosen, is of the template all the same: it can go back.
  await enterOn(page, backOf(page, "turn"), "the turn back");
  await expect(backOf(page, "turn")).toHaveCount(0);
  await expect(turnOf(page)).toBeFocused();

  await enterOn(page, chooseOf(page, "glass"), "the glass");
  await expect(partOf(page, "glass")).toContainText("fire.svg");
  await expect(chooseOf(page, "glass")).toBeFocused();
  await enterOn(page, backOf(page, "glass"), "the glass back");
  await expect(chooseOf(page, "glass")).toBeFocused();

  await enterOn(page, allBack(page), "all of it back, which goes with it");
  await expect(allBack(page)).toHaveCount(0);
  await expectFocus(page, "all of it back");
  expect(await parts(page).evaluate((section) => section.contains(document.activeElement)), "it stays in what it was of").toBe(true);
  await page.keyboard.press("Control+z");
  await expect(allBack(page)).toHaveCount(1);
  await expectFocus(page, "undoing it");
  // And one that goes as another thing is undone.
  await tabTo(page, backOf(page, "signal_alarm"), "one back");
  await page.keyboard.press("Control+y");
  await expect(backOf(page, "signal_alarm")).toHaveCount(0);
  await expectFocus(page, "doing it again from what goes with it");
  await enterOn(page, save(page), "Save");
});

test("a reader of the screen hears each part with its colour, and which one goes back", async ({ page }) => {
  await openMetered(page, TWO());
  await small(page, "radar").click();
  for (const [part, name, code] of [["signal", "Signal", "#7dffa0"], ["signal_alarm", "Signal in the alarm", "#ff7a5c"]]) {
    await expect(partOf(page, part)).toHaveAccessibleName(name);
    const button = colourOf(page, part);
    await expect(button).toHaveAccessibleName(new RegExp(name));
    const heard = await button.evaluate((one) => {
      const byId = (ids: string | null) => (ids ?? "").split(" ").map((id) => document.getElementById(id)?.textContent ?? "");
      return [one.getAttribute("aria-label"), one.textContent, ...byId(one.getAttribute("aria-describedby")), ...byId(one.getAttribute("aria-labelledby")), one.getAttribute("aria-description")].join(" ");
    });
    expect(heard.toLowerCase(), `${part}: its colour is heard, and not only seen`).toContain(code);
  }
  // One that goes back says what of: there is one for each part.
  const names = await parts(page).locator(".widget-parts__back").evaluateAll((all) => all.map((one) => one.getAttribute("aria-label") ?? one.textContent ?? ""));
  expect(names).toHaveLength(3);
  for (const name of ["Signal", "Signal in the alarm", "turn"]) expect(names.some((one) => one.toLowerCase().includes(name.toLowerCase())), name).toBe(true);
  expect(new Set(names).size).toBe(3);
  await expect(turnOf(page)).toHaveAccessibleName(/turn/i);
});

test("the card of a look changes its language with Plinth, and what it changes stays", async ({ page }) => {
  await openMetered(page, TWO());
  await small(page, "radar").click();
  await paint(page, "signal", "#ffcc00");
  await savedDraft(page);
  await expect(save(page)).toBeDisabled();
  await emitLanguageChanged(page, "es");
  await expect(page.locator("html")).toHaveAttribute("lang", "es");
  await expect(parts(page)).toHaveAccessibleName("Radar en esta plantilla");
  await expect(keysSaid(page)).toHaveText("Cambia 2 teclas de esta plantilla");
  await expect(partOf(page, "signal")).toHaveAccessibleName("Señal");
  await expect(allBack(page)).toHaveText("Volver a lo de serie");
  expect(await swatchOf(page, "signal")).toBe("rgb(255, 204, 0)");
  await small(page, "gauge").click();
  await expect(keysSaid(page)).toHaveText("Cambia 1 tecla de esta plantilla");
});

/** `many` radars in a page of its own size. */
function radars(many: number): FakeOptions {
  const options = inFolder();
  const pages = METERED.pages.map((page) => (page.place.kind === "page" ? { ...page, rows: 3, cols: 5 } : page));
  const buttons = Array.from({ length: many }, (_, at) => ({ ...buttonOf("radar"), id: `r${at}`, row: Math.floor(at / 5), col: at % 5 }));
  return { ...options, editor: { ...options.editor, template: { ...METERED, pages, buttons: [...buttons, buttonOf("lock")] } } };
}

/** Every part changed, each with its way back, and every colour that is not seen: what a card of a look has at the most. */
const ALL_OF = (id: "radar" | "gauge" | "bar"): FakeEditor => {
  const levels = id === "radar" ? ["alarm"] : ["warn", "alarm"];
  const names = [...(id === "radar" ? ["signal", "signal_alarm", "mark"] : ["fill", "fill_warn", "fill_alarm"]), ...levels.flatMap((level) => [`key_${level}`, `text_${level}`, `border_${level}`])];
  const colours = Object.fromEntries(names.map((name) => [name, "#202020"]));
  const long = "the-gates-of-the-burning-fortress-at-the-end-of-the-world-x.svg";
  const glass = `widgets/performance-meter/${long}`;
  // Not that of always: over it no colour would be said.
  const pictures = Object.fromEntries(levels.map((level) => [`glass_${level}`, glass]));
  return {
    images: { ...metered().editor?.images, [glass]: { uri: FIRE.uri, mask: false } },
    widgetParts: { [id]: { ...colours, ...(id === "radar" && { turn: "12500ms" }), ...pictures } },
    badParts: names.filter((name) => !name.startsWith("border")).map((part) => ({ look: id, part, colour: "#202020", ratio: 1.01, required: part.startsWith("text") ? 4.5 : 3 })),
  };
};

/** `options` with only these buttons on its page: one that is chosen first, or a longer list, would make the window grow for something else. */
function only(options: FakeOptions, ...ids: string[]): FakeOptions {
  const template = options.editor?.template ?? METERED;
  const buttons = template.buttons.filter(({ id }) => id === "lock" || ids.includes(id));
  return { ...options, editor: { ...options.editor, template: { ...template, buttons } } };
}

/** The longest of the reasons Rust gives, in the language `tag`, why a file is only changed by hand. */
function longestByHand(tag: string): string {
  const all = Object.entries((rustSays as Record<string, Record<string, string>>)[tag]).filter(([key]) => key.endsWith("ByHand"));
  if (all.length !== 7) throw new Error(`Rust says ${all.length} of the 7 reasons in ${tag}: see editor-says.json`);
  return all.map(([, said]) => said).sort((a, b) => b.length - a.length)[0];
}

/** What of this has the most to say, and how it is come to. */
const WHOLE: { name: string; options: (tag: string) => FakeOptions; reach: (page: Page) => Promise<void> }[] = [
  ...(["widgetChanged", "halfSaved"] as const).map((what) => ({
    name: `a save that was not done: ${what}`,
    options: (tag: string) => {
      const said: string | undefined = (rustSays as Record<string, Record<string, string>>)[tag][what];
      if (said === undefined) throw new Error(`Rust says nothing of ${what} in ${tag}: see editor-says.json`);
      return only(TWO(what === "halfSaved" ? { refuse: { message: said, original: null } } : { changed: said }), "radar");
    },
    reach: async (page: Page) => {
      await small(page, "radar").click();
      await turnOf(page).selectOption("20000");
      await save(page).click();
      await expect(page.locator(".editor__foot")).toContainText("widget.yaml");
    },
  })),
  ...(["radar", "gauge"] as const).map((id) => ({
    name: `a ${id} with all of it changed, and none of its colours seen`,
    options: () => only(inFolder(metered({}, ALL_OF(id))), id),
    reach: async (page: Page) => {
      await small(page, id).click();
      await expect(warning(page)).not.toHaveText("");
      await expect(allBack(page)).toBeVisible();
    },
  })),
  {
    name: "a picture that was made smaller",
    options: () => only(TWO({ picks: [LARGE] }), "radar", "bar"),
    reach: async (page) => {
      await small(page, "radar").click();
      await chooseOf(page, "glass_alarm").click();
      await expect(parts(page)).toContainText(/3000/);
    },
  },
  {
    name: "a picture of the warning that was made smaller",
    options: () => only(inFolder(metered({}, { picks: [LARGE] })), "gauge", "bar"),
    reach: async (page) => {
      await small(page, "bar").click();
      await expect(partOf(page, "glass_warn")).toBeVisible();
      await chooseOf(page, "glass_warn").click();
      await expect(partOf(page, "glass_warn")).toContainText(/3000/);
    },
  },
  {
    name: "one that is only changed by hand",
    options: (tag) => only(TWO({ widgetByHand: { message: longestByHand(tag), original: null } }), "radar"),
    reach: async (page) => {
      await small(page, "radar").click();
      await expect(parts(page)).toContainText("widgets/");
    },
  },
  {
    name: "the dialog of a colour",
    options: () => only(TWO(), "radar"),
    reach: async (page) => {
      await small(page, "radar").click();
      await colourOf(page, "signal_alarm").click();
      await expect(colourDialog(page)).toBeVisible();
    },
  },
  {
    name: "the question of the folder",
    options: () => only(metered({}, { widgetParts: {}, folders: ["A name as long as the ones people write"] }), "radar"),
    reach: async (page) => {
      await small(page, "radar").click();
      await turnOf(page).selectOption("20000");
      await save(page).click();
      await expect(folderQuestion(page)).toBeVisible();
    },
  },
];

for (const { tag } of TEN_LANGUAGES) {
  test(`nothing of the looks of a widget is cut in ${tag}`, async ({ context }) => {
    test.setTimeout(240_000);
    for (const { name, options, reach } of WHOLE) {
      for (const isWindows of [false, true]) {
        await test.step(`${name}${isWindows ? ", with the letters of Windows" : ""}`, async () => {
          const page = await context.newPage();
          if (isWindows) {
            const { family, css } = windowsLetters();
            await page.addInitScript((css) => {
              document.addEventListener("DOMContentLoaded", () => {
                const style = document.createElement("style");
                style.textContent = css;
                document.head.append(style);
              });
            }, `${css}\n* { font-family: ${family}, sans-serif !important; }`);
          } else await widenLetters(page, tag);
          await giveWindow(page);
          await openMetered(page, options(tag), tag as UiLanguage);
          await reach(page);
          await expectFits(page, `${tag}: Buttons, ${name}${isWindows ? ", with the letters of Windows" : ""}`);
          await page.close();
        });
      }
    }
  });

  test(`how many keys a look changes is said as it is said in ${tag}`, async ({ context }) => {
    const said: string[] = [];
    for (const many of [1, 2, 5]) {
      const page = await context.newPage();
      await openMetered(page, radars(many), tag as UiLanguage);
      await small(page, "r0").click();
      await expect(keysSaid(page)).toContainText(String(many));
      said.push((await keysSaid(page).innerText()).replace(String(many), "#"));
      await expect(parts(page)).toHaveAccessibleName(/Radar|Радар|레이더|レーダー|雷达/i);
      await page.close();
    }
    // One of each, as many ways of saying it as the language has.
    const ways: Record<string, number> = { pl: 3, ru: 3, ja: 1, ko: 1, "zh-Hans": 1 };
    expect(new Set(said).size, said.join(" | ")).toBe(ways[tag] ?? 2);
  });
}

test("the tabs of a widget with its looks are the same five, and each one goes to its own", async ({ page }) => {
  await openMetered(page, TWO());
  await small(page, "radar").click();
  await expect(tabs(page)).toHaveCount(5);
  await tabs(page).nth(1).click();
  await expect(parts(page), "its looks are in the tab of the widget").toHaveCount(0);
  await tabs(page).first().click();
  await expect(parts(page)).toBeVisible();
});
