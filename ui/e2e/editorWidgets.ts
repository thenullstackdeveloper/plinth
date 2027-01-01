import { expect, type Locator, type Page } from "@playwright/test";

import type { EditButton, EditTemplate, WidgetDto } from "../src/adapters/panelApi";
import type { UiLanguage } from "../src/texts/languages";
import answered from "../src/testing/fixtures/editor-widgets.json" with { type: "json" };
import { calls, type FakeEditor, type FakeOptions, installFakeBackend, TEN_LANGUAGES } from "./fakeBackend";
import { leaveSection } from "./windowSize";

/**
 * What the tests ask of a widget in the section of the buttons, whatever the language. Each thing is found by what it is:
 *
 * - `.editor__add-widget`, the button beside «Add a button».
 * - `.to-widget`, in the card of a text that can be a widget: its only `button` makes it one, and the rest of it says what goes.
 * - `.widget-panel`, what the tab of the widget has: a `select` for each setting, with its name in `data-param`; a `button`
 *   for each look, with its name in `data-look` and `aria-pressed`; and the only checkbox, whether the number is seen.
 * - In the small panel a button has its `data-button`, as always, and its widget is a `WidgetCell`.
 */
export const addWidget = (page: Page): Locator => page.locator(".editor__add-widget");
export const toWidget = (page: Page): Locator => page.locator(".editor-card .to-widget");
export const widgetPanel = (page: Page): Locator => page.locator(".editor-card .widget-panel");
export const param = (page: Page, name: string): Locator => widgetPanel(page).locator(`select[data-param="${name}"]`);
export const look = (page: Page, name: string): Locator => widgetPanel(page).locator(`button[data-look="${name}"]`);
export const numberSeen = (page: Page): Locator => widgetPanel(page).locator('input[type="checkbox"]');

/** The button `id` in the small panel and in the list, and the tabs of the card: that of the widget is the first one. */
export const small = (page: Page, id: string): Locator => page.locator(`.editor-panel [data-button="${id}"]`);
export const row = (page: Page, name: string): Locator => page.locator(".editor-list__button").filter({ has: page.locator(".editor-list__name", { hasText: new RegExp(`^${name}$`) }) });
export const tabs = (page: Page): Locator => page.locator(".editor-card .editor-gestures__one");
export const chosenTab = (page: Page): Locator => page.locator('.editor-card .editor-gestures__one[aria-selected="true"]');
export const nameField = (page: Page): Locator => page.locator(".editor-card .editor__name");

/** Three rows of five cells: the CPU and the memory as texts, `cpu` and `memory`; the widgets `radar`, `gauge` and `bar`; and `map`. */
export const METERED = answered.opened as unknown as EditTemplate;
export const buttonOf = (id: string, template: EditTemplate = METERED): EditButton => {
  const button = template.buttons.find((one) => one.id === id);
  if (button === undefined) throw new Error(`there is no ${id}`);
  return button;
};

/** What the template changes of the drawings, each colour unlike any of the themes. */
export const PARTS = { radar: { signal: "#7dffa0", signal_alarm: "#ff7a5c", turn: "2000ms" }, gauge: { fill: "#33ccff" } };

const drawn = (colour: string) => ({ uri: `data:image/svg+xml;base64,${btoa(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><path fill="${colour}" d="M0 0h8v8H0z"/></svg>`)}`, mask: false });
const IMAGES = { "img/fire.svg": drawn("#c2410c"), "img/sword.svg": drawn("#402020"), "lucide:cpu": drawn("#ffffff") };

/** The options of `METERED` with `its` in the buttons of those names, and with `editor` over the rest. */
export function metered(its: Record<string, Partial<EditButton>> = {}, editor: FakeEditor = {}): FakeOptions {
  const buttons = METERED.buttons.map((button) => ({ ...button, ...its[button.id] }));
  return { editor: { template: { ...METERED, buttons }, images: IMAGES, widgetParts: PARTS, ...editor } };
}

/** Opens the section of the buttons in the language `tag`, with what it says of each kept to be looked at. */
export async function openMetered(page: Page, options: FakeOptions = metered(), tag: UiLanguage = "en"): Promise<void> {
  const active = { key: "editor.yaml", label: "editor" };
  await installFakeBackend(page, { language: { offered: TEN_LANGUAGES, system: tag }, templates: { user: [active], active }, ...options });
  await page.goto(`/?lang=${tag}#settings`);
  await leaveSection(page);
  // By its place: nothing here is looked for by its text.
  await page.locator(".settings-window__menu button").nth(2).click();
  await expect(page.locator(".editor-card")).toBeVisible();
  await expect(page.locator("html")).toHaveAttribute("lang", tag);
}

/** The draft that is sent when it is saved, the last time. */
export async function savedDraft(page: Page): Promise<EditTemplate> {
  const sent = async () => (await calls(page)).filter(({ cmd }) => cmd === "save_edit");
  const before = (await sent()).length;
  await page.locator(".editor__save").click();
  await expect.poll(async () => (await sent()).length).toBe(before + 1);
  return ((await sent()).at(-1)?.args as { draft: EditTemplate }).draft;
}

/** What the drawing of a key of the small panel is told, and what it says: null without one. It runs in the page. */
function drawingIn(key: Element) {
  const host = [...key.querySelectorAll<HTMLElement>("*")].find((each) => each.shadowRoot !== null);
  if (host === undefined || host.shadowRoot?.querySelector("svg") == null) return null;
  const property = (name: string) => host.style.getPropertyValue(`--w-${name}`).trim();
  const [of, its] = [host.shadowRoot.querySelector("svg")!.getBoundingClientRect(), key.getBoundingClientRect()];
  const text = (selector: string) => key.querySelector(selector)?.textContent ?? null;
  return {
    colour: property("signal") || property("fill"),
    level: host.dataset.level,
    fill: host.dataset.fill,
    value: text(".plinth-button__value"),
    name: text(".plinth-button__label"),
    isInside: of.width > 0 && of.left >= its.left && of.right <= its.right && of.top >= its.top && of.bottom <= its.bottom,
  };
}
export type Drawing = NonNullable<ReturnType<typeof drawingIn>>;
export const drawing = (page: Page, id: string): Promise<Drawing | null> => small(page, id).evaluate(drawingIn);

/** Waits until the drawing of `id` in the small panel is as `wanted` says. */
export async function expectDrawing(page: Page, id: string, wanted: Partial<Drawing> | null, why?: string): Promise<void> {
  const seen = async () => {
    const all = await drawing(page, id);
    if (all === null || wanted === null) return all;
    return Object.fromEntries(Object.keys(wanted).map((name) => [name, all[name as keyof Drawing]]));
  };
  await expect.poll(seen, { message: why ?? `the drawing of ${id}` }).toEqual(wanted);
}

/** A widget as `METERED` or the page writes it. */
export const meter = (look: string | null, params: Record<string, string> = {}, hideValue = false) => ({ name: "performance-meter", look, params, hideValue });

/** A value of a widget as it is written in English. */
export type Shown = WidgetDto["value"];
