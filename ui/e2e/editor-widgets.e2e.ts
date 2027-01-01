import { expect, type Page, test } from "@playwright/test";

import type { EditButton } from "../src/adapters/panelApi";
import { NO_LOOK } from "../src/look";
import type { UiLanguage } from "../src/texts/languages";
import {
  addWidget,
  buttonOf,
  chosenTab,
  drawing,
  expectDrawing,
  look,
  meter,
  METERED,
  metered,
  nameField,
  numberSeen,
  openMetered,
  param,
  PARTS,
  row,
  savedDraft,
  small,
  tabs,
  toWidget,
  widgetPanel,
} from "./editorWidgets";
import { emitLanguageChanged, emitTemplatePicked, TEN_LANGUAGES } from "./fakeBackend";
import { enterOn, expectFocus, tabTo } from "./keyboard";
import { expectFits, giveWindow, widenLetters } from "./windowSize";
import { lettersOverDrawing, windowsLetters } from "./windowsLetters";

// The page of the settings window as it opens, as in settings.e2e.ts.
test.use({ viewport: { width: 1040, height: 660 } });

const undo = (page: Page) => page.getByRole("button", { name: "Undo", exact: true });
const redo = (page: Page) => page.getByRole("button", { name: "Redo", exact: true });
const addButton = (page: Page) => page.getByRole("button", { name: "Add a button", exact: true });
const save = (page: Page) => page.locator(".editor__save");

/** `METERED` with its free cells taken, but for the last `left`. */
function full(left = 0) {
  const options = metered();
  const template = options.editor?.template;
  if (template === undefined) throw new Error("there is no template");
  const taken = new Set(METERED.buttons.filter(({ place }) => place.kind === "page").flatMap(({ row, col, colSpan }) => Array.from({ length: colSpan }, (_, at) => row * 5 + col + at)));
  const free = Array.from({ length: 15 }, (_, at) => at).filter((at) => !taken.has(at));
  const more = free.slice(0, free.length - left).map((at): EditButton => ({ ...buttonOf("map"), id: `b${at}`, label: `B${at}`, row: Math.floor(at / 5), col: at % 5 }));
  return { editor: { ...options.editor, template: { ...template, buttons: [...template.buttons, ...more] } } };
}

// --- Adding one ---

test("a widget is added beside Add a button, in the first gap, and is chosen", async ({ page }) => {
  await openMetered(page);
  await expect(addWidget(page)).toHaveText("Add a widget");
  const [button, widget] = [await addButton(page).boundingBox(), await addWidget(page).boundingBox()];
  expect(widget!.x, "it is beside it").toBeGreaterThanOrEqual(button!.x + button!.width);
  expect(Math.abs(widget!.y - button!.y)).toBeLessThan(2);

  await addWidget(page).click();
  await expect(small(page, "button_1")).toHaveAttribute("aria-pressed", "true");
  await expect(page.locator(".editor-card")).toHaveAttribute("aria-label", "CPU");
  await expect(nameField(page)).toHaveValue("CPU");
  // Its first tab is the one that is seen, and no gesture of it does anything.
  await expect(tabs(page)).toHaveText([/^Widget/, /^Tap\s*Nothing$/, /^Long press\s*Nothing$/, /^Double tap\s*Nothing$/, /^Look/]);
  const lines = await tabs(page).evaluateAll((all) => all.map((one) => Math.round(one.getBoundingClientRect().top)));
  expect(new Set(lines).size, "the five are in one line").toBe(1);
  await expect(chosenTab(page)).toHaveText(/^Widget/);
  await expect(param(page, "measure")).toHaveValue("cpu");
  await expect(look(page, "radar")).toHaveAttribute("aria-pressed", "true");
  await expect(numberSeen(page)).toBeChecked();
  await expectDrawing(page, "button_1", { value: "46%", name: "CPU", isInside: true, colour: PARTS.radar.signal });

  const draft = await savedDraft(page);
  expect(draft.buttons).toHaveLength(METERED.buttons.length + 1);
  expect(buttonOf("button_1", draft)).toMatchObject({ row: 0, col: 3, label: "CPU", tap: null, longPress: null, doubleTap: null, widget: meter("radar", { measure: "cpu" }) });
  await expect(save(page), "nothing is left to save").toBeDisabled();
});

test("adding one is undone at once", async ({ page }) => {
  await openMetered(page);
  await addWidget(page).click();
  await expect(small(page, "button_1")).toBeVisible();
  await undo(page).click();
  await expect(small(page, "button_1")).toHaveCount(0);
  await expect(undo(page)).toBeDisabled();
});

test("a page without a gap says so, and nothing is added", async ({ page }) => {
  await openMetered(page, full(1));
  await addWidget(page).click();
  await expect(small(page, "button_1")).toBeVisible();
  await expect(addButton(page), "there are no gaps left").toBeDisabled();
  await addWidget(page).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("alert")).toHaveText(/no gap/i);
  await expect(addWidget(page), "and the focus stays").toBeFocused();
  await expect(small(page, "button_2")).toHaveCount(0);
  // It is not said once there is one.
  await undo(page).click();
  await expect(page.getByRole("alert")).toHaveCount(0);
});

test("where there are no widgets, or nothing can be changed, none is added or made", async ({ page, context }) => {
  await openMetered(page, metered({}, { widgets: [] }));
  await small(page, "cpu").click();
  await expect(addWidget(page)).toHaveCount(0);
  await expect(toWidget(page)).toHaveCount(0);

  const other = await context.newPage();
  await openMetered(other, metered({}, { readOnly: true }));
  await expect(addWidget(other)).toBeDisabled();
  await small(other, "cpu").click();
  await expect(toWidget(other).locator("button:enabled")).toHaveCount(0);
  await small(other, "gauge").click();
  await expect(chosenTab(other), "but it is seen").toHaveText(/^Widget/);
  await expect(param(other, "measure")).toHaveValue("memory");
  await expect(widgetPanel(other).locator(":enabled:is(button, select, input)")).toHaveCount(0);
});

// --- Its tab ---

test("what it measures, its look and its number are changed, and the small panel shows it", async ({ page }) => {
  await openMetered(page);
  await small(page, "radar").click();
  const panel = widgetPanel(page);
  await expect(panel.getByRole("combobox", { name: "Measures", exact: true })).toHaveValue("cpu");
  await expect(panel.getByRole("group", { name: "Drawing", exact: true }).getByRole("button")).toHaveText(["Radar", "Gauge", "Bar"]);
  await expect(panel.getByRole("group", { name: "Number", exact: true }).getByRole("checkbox", { name: "Show it", exact: true })).toBeChecked();
  await expect(param(page, "unit"), "the processor is only in percent").toHaveCount(0);

  await param(page, "measure").selectOption({ label: "Memory" });
  await expect(nameField(page), "its name goes with it").toHaveValue("RAM");
  await expectDrawing(page, "radar", { value: "61%", name: "RAM", fill: "61" });
  await panel.getByRole("combobox", { name: "Number in", exact: true }).selectOption("gb");
  await expect.poll(async () => (await drawing(page, "radar"))?.value).toMatch(/^[\d.]+\sGB$/);
  await look(page, "gauge").click();
  await expect(look(page, "gauge")).toHaveAttribute("aria-pressed", "true");
  await expect(look(page, "radar")).toHaveAttribute("aria-pressed", "false");
  await expectDrawing(page, "radar", { colour: PARTS.gauge.fill });
  await numberSeen(page).uncheck();
  await expectDrawing(page, "radar", { value: null, name: "RAM" });

  expect(buttonOf("radar", await savedDraft(page))).toEqual({ ...buttonOf("radar"), label: "RAM", widget: meter("gauge", { measure: "memory", unit: "gb" }, true) });
  await expect(save(page)).toBeDisabled();
  // Each one is undone alone.
  for (const [value, name] of [[expect.stringMatching(/GB$/), "RAM"], [expect.stringMatching(/GB$/), "RAM"], ["61%", "RAM"], ["46%", "CPU"]]) {
    await undo(page).click();
    await expectDrawing(page, "radar", { value, name } as never);
  }
});

test("the name of the user stays whatever it measures, and the one of Plinth comes and goes", async ({ page }) => {
  await openMetered(page);
  await small(page, "gauge").click();
  await param(page, "measure").selectOption("cpu");
  await expect(nameField(page)).toHaveValue("CPU");
  await param(page, "measure").selectOption("memory");
  await expect(nameField(page)).toHaveValue("RAM");
  await nameField(page).fill("Load");
  await param(page, "measure").selectOption("cpu");
  await expect(nameField(page)).toHaveValue("Load");
  await expect(row(page, "Load")).toHaveCount(1);
});

test("the list says what each one measures", async ({ page }) => {
  await openMetered(page, metered({ radar: { label: "One" }, gauge: { label: "Two" } }));
  await expect(row(page, "One").locator(".editor-list__does")).toContainText("Processor");
  await expect(row(page, "Two").locator(".editor-list__does")).toContainText("Memory");
  // With what it does with each gesture, as any other.
  await expect(row(page, "Two").locator(".editor-list__does")).toContainText("Long press: K");
  await expect(row(page, "Map").locator(".editor-list__does")).not.toContainText(/Processor|Memory/);
  await small(page, "radar").click();
  await param(page, "measure").selectOption("memory");
  await expect(row(page, "One").locator(".editor-list__does")).toContainText("Memory");
});

test("each tab of a widget offers only what it takes", async ({ page }) => {
  // One that locks the panel, which in any other button has a look for being on.
  await openMetered(page);
  await small(page, "bar").click();
  await expect(page.locator(".editor-card__states")).toHaveCount(0);
  const at = (name: RegExp) => tabs(page).filter({ hasText: name });
  await at(/^Look/).click();
  const rows = page.getByRole("tabpanel").getByRole("group");
  await expect(rows.and(page.getByRole("group", { name: "Icon", exact: true }))).toHaveCount(0);
  for (const name of ["Image", "Name", "Size", "Tone"]) await expect(rows.and(page.getByRole("group", { name, exact: true })), name).toBeVisible();

  // Its tap is another one now, or none, and the panel can be gone over with it.
  await at(/^Tap/).click();
  const does = page.getByRole("group", { name: "What it does", exact: true });
  await does.getByRole("button", { name: "Go to…", exact: true }).click();
  await expect(at(/^Tap/)).toContainText(/Go to|page/i);
  await does.getByRole("button", { name: "Nothing", exact: true }).click();
  await expect(at(/^Tap/)).toContainText("Nothing");
  // And without one the others do something too.
  await at(/^Long press/).click();
  await does.getByRole("button", { name: "Go to…", exact: true }).click();
  await expect(at(/^Long press/)).not.toContainText("Nothing");
  const sent = buttonOf("bar", await savedDraft(page));
  expect(sent).toMatchObject({ tap: null, longPress: { kind: "app" }, shows: true, widget: buttonOf("bar").widget });
  await expect(page.locator(".editor__foot [role=alert]")).toHaveCount(0);
});

test("with its widget off in the settings it is changed all the same, and it says so", async ({ page }) => {
  await openMetered(page, metered({}, { widgetsOff: true }));
  await small(page, "radar").click();
  await expect(page.locator(".editor-card")).toContainText(/\boff\b/);
  await param(page, "measure").selectOption("memory");
  await look(page, "bar").click();
  await expectDrawing(page, "radar", { value: "61%", name: "RAM" });
  await small(page, "map").click();
  await expect(page.locator(".editor-card"), "only of a widget").not.toContainText(/\boff\b/);
  await addWidget(page).click();
  expect(buttonOf("button_1", await savedDraft(page)).widget).toEqual(meter("radar", { measure: "cpu" }));
});

test("a widget Plinth does not have is kept, and its button is still changed", async ({ page }) => {
  const clock = { name: "my-clock", look: "round", params: { hours: 24 }, hideValue: false };
  await openMetered(page, metered({ radar: { label: "Hour", widget: clock } }));
  await small(page, "radar").click();
  await expect(small(page, "radar")).toContainText("Hour");
  await expectDrawing(page, "radar", null);
  await nameField(page).fill("Time");
  expect(buttonOf("radar", await savedDraft(page))).toMatchObject({ label: "Time", widget: clock });
});

// --- From a text to a widget ---

test("a text is a widget with one press, which says before what goes", async ({ page }) => {
  await openMetered(page);
  await small(page, "cpu").click();
  await expect(chosenTab(page)).toHaveText(/^Tap/);
  await expect(toWidget(page)).toContainText(/second text/i);
  await expect(toWidget(page)).toContainText(/icon/i);
  await expect(toWidget(page)).toContainText(/limit/i);
  const before = await small(page, "cpu").boundingBox();

  await toWidget(page).getByRole("button").click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(chosenTab(page), "its tab is the one that is seen").toHaveText(/^Widget/);
  await expect(toWidget(page)).toHaveCount(0);
  await expect(nameField(page)).toHaveValue("CPU");
  await expectDrawing(page, "cpu", { value: "46%", name: "CPU" });
  expect(await small(page, "cpu").boundingBox(), "its place and its size").toEqual(before);
  await expect(small(page, "cpu").locator(".editor-panel__image"), "its picture").toBeVisible();

  const { reads: _reads, ...was } = buttonOf("cpu");
  const after = { ...was, label: "CPU", faces: [], look: { ...was.look, icon: null, sublabel: null }, widget: meter("radar", { measure: "cpu" }) };
  expect(buttonOf("cpu", await savedDraft(page))).toEqual(after);

  // Once, and all of it is back; and again.
  for (let n = 0; n < 2; n += 1) {
    await undo(page).click();
    await expect(undo(page)).toBeDisabled();
    await expect(nameField(page)).toHaveValue("CPU {value}%");
    await expect(toWidget(page)).toContainText(/icon/i);
    await expectDrawing(page, "cpu", null);
    await redo(page).click();
    await expect(widgetPanel(page)).toBeVisible();
    await expect(nameField(page)).toHaveValue("CPU");
  }
  await undo(page).click();
  expect(buttonOf("cpu", await savedDraft(page))).toEqual(buttonOf("cpu"));
});

const bare = { faces: [], look: NO_LOOK };
for (const [what, its, says, not] of [
  ["only its icon", { ...bare, look: { ...NO_LOOK, icon: buttonOf("cpu").look.icon } }, [/icon/i], [/second text/i, /limit/i]],
  ["only its second text", { ...bare, look: { ...NO_LOOK, sublabel: "now" } }, [/second text/i], [/icon/i, /limit/i]],
  ["only what it has past a limit", { ...bare, faces: buttonOf("cpu").faces }, [/limit/i], [/icon/i, /second text/i]],
  ["nothing of that", { ...bare, look: { ...NO_LOOK, image: buttonOf("cpu").look.image, tone: "warning" } }, [], [/icon/i, /second text/i, /limit/i]],
] as [string, Partial<EditButton>, RegExp[], RegExp[]][]) {
  test(`what goes with a text is only what it has: ${what}`, async ({ page }) => {
    await openMetered(page, metered({ cpu: its }));
    await small(page, "cpu").click();
    await expect(toWidget(page).getByRole("button")).toBeEnabled();
    for (const one of says) await expect(toWidget(page)).toContainText(one);
    for (const one of not) await expect(toWidget(page)).not.toContainText(one);
  });
}

test("only a text of the CPU or the memory, on a page, is offered to be a widget", async ({ page }) => {
  const clock = { shows: true, tap: null, label: "{value}" };
  await openMetered(page, metered({ map: clock, lock: { ...buttonOf("cpu"), id: "lock", label: "{value}%", col: 0, place: { kind: "sidebar" } } }));
  for (const id of ["cpu", "memory"]) {
    await small(page, id).click();
    await expect(toWidget(page), id).toHaveCount(1);
  }
  for (const id of ["map", "radar", "gauge", "bar", "lock"]) {
    await small(page, id).click();
    await expect(small(page, id)).toHaveAttribute("aria-pressed", "true");
    await expect(toWidget(page), id).toHaveCount(0);
  }
});

test("the memory in gigabytes is a widget in gigabytes, and the name that is left is of Plinth", async ({ page }) => {
  await openMetered(page);
  await small(page, "memory").click();
  await toWidget(page).getByRole("button").click();
  await expect(nameField(page)).toHaveValue("RAM");
  await expect(param(page, "measure")).toHaveValue("memory");
  await expect(param(page, "unit")).toHaveValue("gb");
});

for (const { tag } of TEN_LANGUAGES) {
  test(`a text is a widget, and it is undone at once, in ${tag}`, async ({ page }) => {
    const labelLanguage = tag;
    await openMetered(page, metered({ cpu: { label: "CPU {value}%", labelLanguage }, memory: { label: "{value}\u00a0%", labelLanguage } }), tag as UiLanguage);
    for (const [id, name, was] of [["cpu", "CPU", "CPU {value}%"], ["memory", "RAM", "{value}\u00a0%"]]) {
      await small(page, id).click();
      await toWidget(page).locator("button").click();
      await expect(nameField(page)).toHaveValue(name);
      await expect(widgetPanel(page)).toBeVisible();
      await page.keyboard.press("Control+z");
      await expect(nameField(page)).toHaveValue(was);
      await expect(toWidget(page)).toHaveCount(1);
      await page.keyboard.press("Control+y");
      await expect(nameField(page)).toHaveValue(name);
    }
    expect(buttonOf("cpu", await savedDraft(page))).toMatchObject({ label: "CPU", labelLanguage });
  });
}

test("the card of a widget changes its language with Plinth, and the draft stays", async ({ page }) => {
  await openMetered(page);
  await small(page, "radar").click();
  await param(page, "measure").selectOption("memory");
  await emitLanguageChanged(page, "es");
  await expect(page.locator("html")).toHaveAttribute("lang", "es");
  await expect(param(page, "measure")).toHaveValue("memory");
  await undoIn(page).click();
  await expect(param(page, "measure")).toHaveValue("cpu");
});
/** Undo, whatever the language. */
const undoIn = (page: Page) => page.locator(".editor__foot button").first();

// --- What is done with any button ---

test("a widget is duplicated, moved, resized and taken away", async ({ page }) => {
  await openMetered(page);
  await small(page, "gauge").click();
  await page.getByRole("button", { name: "Duplicate", exact: true }).click();
  await expect(small(page, "button_1")).toHaveAttribute("aria-pressed", "true");
  await expect(chosenTab(page)).toHaveText(/^Widget/);
  await expect(param(page, "measure")).toHaveValue("memory");
  await look(page, "bar").click();
  await expect.poll(async () => (await drawing(page, "button_1"))?.colour).not.toBe(PARTS.gauge.fill);
  await expectDrawing(page, "gauge", { colour: PARTS.gauge.fill }, "the first one stays");

  await small(page, "bar").focus();
  await page.keyboard.press("Control+ArrowDown");
  await page.keyboard.press("Control+Shift+ArrowRight");
  await expect(small(page, "bar")).toHaveCSS("grid-area", "3 / 3 / span 1 / span 2");
  await expectDrawing(page, "bar", { isInside: true, value: "46%" });
  await small(page, "gauge").click();
  await page.getByRole("button", { name: "Remove the button", exact: true }).click();
  await expect(small(page, "gauge")).toHaveCount(0);

  const draft = await savedDraft(page);
  expect(buttonOf("button_1", draft)).toMatchObject({ copyOf: "gauge", label: "RAM", longPress: buttonOf("gauge").longPress, widget: meter("bar", { measure: "memory" }) });
  expect(buttonOf("bar", draft)).toMatchObject({ row: 2, col: 2, colSpan: 2, widget: buttonOf("bar").widget });
  for (let n = 0; n < 5; n += 1) await undo(page).click();
  await expect(undo(page)).toBeDisabled();
  expect(await savedDraft(page)).toMatchObject({ buttons: METERED.buttons.map(({ id, row, col }) => ({ id, row, col })) });
});

test("what a gesture does goes to a widget of another template, and from it", async ({ page }) => {
  const active = { key: "editor.yaml", label: "editor" };
  const other = { key: "other.yaml", label: "other", editor: { template: METERED, own: true } };
  await openMetered(page, { ...metered(), templates: { active, user: [active, other] } });
  await small(page, "gauge").click();
  await tabs(page).filter({ hasText: /^Long press/ }).click();
  await page.getByRole("button", { name: /^Copy/ }).click();
  await emitTemplatePicked(page, "other.yaml");
  await expect(small(page, "radar")).toBeVisible();
  await small(page, "radar").click();
  await expect(chosenTab(page)).toHaveText(/^Widget/);
  await tabs(page).filter({ hasText: /^Long press/ }).click();
  await page.getByRole("button", { name: /^Paste/ }).click();
  await expect(chosenTab(page)).toHaveText(/^Long press\s*K$/);
  const pasted = buttonOf("radar", await savedDraft(page));
  expect(pasted).toEqual({ ...buttonOf("radar"), longPress: buttonOf("gauge").longPress });
});

// --- The small panel ---

test("each widget of the small panel is its drawing, in the colours of the template, inside its key", async ({ page }) => {
  await openMetered(page);
  await expectDrawing(page, "radar", { colour: PARTS.radar.signal, level: "ok", fill: "46", value: "46%", name: "CPU", isInside: true });
  await expectDrawing(page, "gauge", { colour: PARTS.gauge.fill, level: "ok", fill: "61", value: "61%", name: "RAM", isInside: true });
  await expectDrawing(page, "bar", { level: "ok", fill: "46", value: "46%", name: "Lock", isInside: true });
  const painted = await small(page, "radar").evaluate((key) => {
    const host = [...key.querySelectorAll("*")].find((each) => each.shadowRoot !== null);
    const all = [...(host?.shadowRoot?.querySelectorAll("svg *") ?? [])].map((each) => getComputedStyle(each));
    return all.some(({ stroke, fill }) => [stroke, fill].includes("rgb(125, 255, 160)"));
  });
  expect(painted, "it is painted with it").toBe(true);
  // It is only to be seen: a press on it chooses the button.
  await small(page, "radar").click();
  await expect(small(page, "radar")).toHaveAttribute("aria-pressed", "true");
});

test("a colour or a tone of the button is seen in the small panel as it is chosen", async ({ page }) => {
  await openMetered(page, metered({}, { widgetParts: {} }));
  await expect.poll(async () => (await drawing(page, "radar"))?.colour).toBeTruthy();
  const was = (await drawing(page, "radar"))?.colour;
  await small(page, "radar").click();
  await tabs(page).filter({ hasText: /^Look/ }).click();
  await page.getByRole("button", { name: "Danger", exact: true }).click();
  await expect.poll(async () => (await drawing(page, "radar"))?.colour).not.toBe(was);
});

/** The page as small as a cell gets, and its letters as those of Windows. */
test("the letters of a widget are not over its drawing in the small panel, with those of Windows too", async ({ page }) => {
  await openMetered(page);
  for (const wider of [null, 1, 1.04]) {
    if (wider !== null) {
      const { family, css } = windowsLetters(wider);
      await page.addStyleTag({ content: `${css}\n.editor-panel * { font-family: ${family} !important; }` });
      await page.evaluate(() => document.fonts.ready);
    }
    for (const id of ["radar", "gauge"]) {
      await expectDrawing(page, id, { isInside: true });
      expect(await small(page, id).evaluate(lettersOverDrawing), `${id}, ${wider}`).toEqual([]);
    }
  }
});

// --- With the keyboard, and in every language ---

test("a widget is added, changed and made of a text with the keyboard alone, and the focus is never lost", async ({ page }) => {
  await openMetered(page);
  await enterOn(page, addWidget(page), "Add a widget");
  await expect(small(page, "button_1")).toHaveAttribute("aria-pressed", "true");

  await tabTo(page, param(page, "measure"), "what it measures");
  await page.keyboard.press("m");
  await expect(param(page, "measure")).toHaveValue("memory");
  await expectFocus(page, "another measure");
  await tabTo(page, param(page, "unit"), "the unit");
  await page.keyboard.press("g");
  await expect(param(page, "unit")).toHaveValue("gb");
  await enterOn(page, look(page, "bar"), "another look");
  await expect(look(page, "bar")).toHaveAttribute("aria-pressed", "true");
  await expect(look(page, "bar")).toBeFocused();
  await tabTo(page, numberSeen(page), "the number");
  await page.keyboard.press("Space");
  await expect(numberSeen(page)).not.toBeChecked();
  await expectFocus(page, "the number");
  // The unit goes with the memory, and the focus is on what took it away.
  await tabTo(page, param(page, "measure"), "what it measures");
  await page.keyboard.press("p");
  await expect(param(page, "unit")).toHaveCount(0);
  await expectFocus(page, "a measure without a unit");

  await enterOn(page, small(page, "cpu"), "a text in the small panel");
  await enterOn(page, toWidget(page).locator("button"), "the one that makes it a widget, which goes with it");
  await expect(widgetPanel(page)).toBeVisible();
  await tabTo(page, look(page, "gauge"), "a look of the one that was a text");
  // What has the focus goes with the widget.
  await page.keyboard.press("Control+z");
  await expect(toWidget(page)).toHaveCount(1);
  await expectFocus(page, "undoing it from its own tab");
  await page.keyboard.press("Control+y");
  await expect(widgetPanel(page)).toBeVisible();
  await expectFocus(page, "doing it again");
  await enterOn(page, save(page), "Save");
});

/** `options` with only these buttons on its page: the list is as tall as what is in it, and it is not what is looked at. */
function only(options: ReturnType<typeof metered>, ...ids: string[]): ReturnType<typeof metered> {
  const template = options.editor?.template ?? METERED;
  const buttons = template.buttons.filter(({ id }) => id === "lock" || ids.includes(id));
  return { editor: { ...options.editor, template: { ...template, buttons } } };
}

/** What of this has the most to say, and how it is come to. */
const WHOLE: { name: string; options: (tag: UiLanguage) => ReturnType<typeof metered>; reach: (page: Page) => Promise<void> }[] = [
  {
    name: "the memory in gigabytes, off and with its name in another language",
    options: (tag) => only(metered({ gauge: { widget: meter("gauge", { measure: "memory", unit: "gb" }), labelLanguage: tag === "en" ? "es" : "en", changesEveryLanguage: true } }, { widgetsOff: true }), "gauge"),
    reach: async (page) => {
      await small(page, "gauge").click();
      await expect(param(page, "unit")).toBeVisible();
    },
  },
  {
    name: "a text with all that goes, with its name in another language",
    options: (tag) => only(metered({ cpu: { labelLanguage: tag === "en" ? "es" : "en" } }), "cpu"),
    reach: async (page) => {
      await small(page, "cpu").click();
      await expect(toWidget(page).locator("button")).toBeVisible();
    },
  },
  {
    name: "a page without a gap",
    options: () => full(),
    reach: async (page) => {
      await addWidget(page).click();
      await expect(page.getByRole("alert")).toBeVisible();
    },
  },
  {
    name: "the look of a widget, over a picture",
    options: () => only(metered({ radar: { look: { ...NO_LOOK, image: buttonOf("cpu").look.image, tone: "warning" } } }), "radar"),
    reach: async (page) => {
      await small(page, "radar").click();
      await tabs(page).last().click();
      await expect(page.locator(".look-panel__row").first()).toBeVisible();
    },
  },
];

for (const { tag } of TEN_LANGUAGES) {
  test(`nothing of a widget is cut in ${tag}`, async ({ context }) => {
    test.setTimeout(180_000);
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
          await openMetered(page, options(tag as UiLanguage), tag as UiLanguage);
          await reach(page);
          await expectFits(page, `${tag}: Buttons, ${name}${isWindows ? ", with the letters of Windows" : ""}`);
          await page.close();
        });
      }
    }
  });
}
