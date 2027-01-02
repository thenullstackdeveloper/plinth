import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import { CPU_46, CPU_74, CPU_91, RADAR, UNREAD } from "../../e2e/radar";
import type { ComponentDto, WidgetDto } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import { component, viewWith } from "../testing/views";
import { CATALOGUES, TextsProvider } from "../texts";
import type { UiLanguage } from "../texts/languages";
import { PanelButton } from "./PageView";
import { WidgetCell } from "./WidgetCell";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

beforeEach(() => {
  vi.mocked(invoke).mockReset();
  usePanelStore.setState(usePanelStore.getInitialState(), true);
});

const SVG = '<svg xmlns="http://www.w3.org/2000/svg"><circle class="dot" r="5"/></svg>';
const GIGABYTES: WidgetDto = { ...CPU_46, value: { text: "19,5", unit: "gb" } };

function cell(over: Partial<Parameters<typeof WidgetCell>[0]> = {}) {
  return <WidgetCell widget={CPU_46} look={SVG} label="CPU" hideLabel={false} motion="full" {...over} />;
}

const valueIn = (container: Element) => container.querySelector(".plinth-button__value")?.textContent;
/** The shadow root of the drawing in `container`, or nothing without one. */
const rootIn = (container: Element) => [...container.querySelectorAll("*")].find((each) => each.shadowRoot !== null)?.shadowRoot;

test.each<[UiLanguage, string, string]>([
  ["en", "46%", "19,5 GB"],
  ["es", "46 %", "19,5 GB"],
  ["pt-BR", "46%", "19,5 GB"],
  ["fr", "46 %", "19,5 Go"],
  ["de", "46 %", "19,5 GB"],
  ["pl", "46%", "19,5 GB"],
  ["ru", "46 %", "19,5 ГБ"],
  ["zh-Hans", "46%", "19,5 GB"],
  ["ja", "46%", "19,5 GB"],
  ["ko", "46%", "19,5GB"],
])("the unit goes as %s writes it, and the number as Rust sent it", (language, percent, gigabytes) => {
  // Whichever space the language puts between the two.
  const said = (widget: WidgetDto) => {
    const { container, unmount } = render(<TextsProvider language={language}>{cell({ widget })}</TextsProvider>);
    const text = valueIn(container)?.replace(/\s/g, " ");
    unmount();
    return text;
  };
  expect([said(CPU_46), said(GIGABYTES), said(UNREAD)]).toEqual([percent, gigabytes, "–"]);
});

test("the value is in the language of the template, as its number is, and not in that of the window", () => {
  const { container } = render(<TextsProvider language="en">{cell({ language: "es" })}</TextsProvider>);
  expect(valueIn(container)).toMatch(/^46\s%$/);
});

test("the drawing is put once, and a reading only changes what it is told", () => {
  const { container, rerender } = render(cell());
  const root = rootIn(container)!;
  const drawing = root.firstChild;
  expect(drawing).toBeInstanceOf(SVGElement);
  const host = root.host as HTMLElement;
  expect([host.dataset.level, host.dataset.points, host.style.getPropertyValue("--n-fill")]).toEqual(["ok", "4", "46"]);
  expect(host.style.getPropertyValue("--w-signal")).toBe(CPU_46.parts.signal);

  rerender(cell({ widget: CPU_91 }));
  expect(rootIn(container)).toBe(root);
  expect(root.firstChild).toBe(drawing);
  expect([host.dataset.level, host.dataset.points, host.style.getPropertyValue("--n-fill")]).toEqual(["alarm", "9", "91"]);

  rerender(cell({ look: SVG.replace("circle", "rect") }));
  expect(root.querySelectorAll("rect, circle")).toHaveLength(1);
  expect(root.querySelector("rect")).not.toBeNull();
});

test.each([
  ["nothing", ""],
  ["what is not closed", "<svg xmlns='http://www.w3.org/2000/svg'><g></svg>"],
  ["what is no drawing", "<p xmlns='http://www.w3.org/1999/xhtml'>a</p>"],
])("with %s for a drawing there are only the texts", (_, look) => {
  const { container } = render(cell({ look }));
  expect(rootIn(container)).toBeUndefined();
  expect(container.textContent).toBe("46%CPU");
});

/** `PanelButton` with a widget and no tap, and what it sent. */
function tapless(over: Partial<ComponentDto>) {
  const onPress = vi.fn();
  const shown = { ...component("cpu", "CPU"), actionKind: "none" as const, enabled: false, widget: CPU_46, ...over };
  render(<PanelButton component={shown} label="CPU" allowImage onPress={onPress} />);
  return onPress;
}

test.each(["longPress", "doubleTap"] as const)("a widget with only a %s is a button whose tap sends nothing", (gesture) => {
  vi.useFakeTimers();
  try {
    usePanelStore.setState({ view: viewWith([[component("cpu", "CPU")]]) });
    const onPress = tapless({ [gesture]: { enabled: true } });
    const button = screen.getByRole("button", { name: /CPU/ });
    expect(button.getAttribute("aria-disabled")).toBeNull();
    fireEvent.pointerDown(button, { button: 0, pointerId: 1 });
    fireEvent.pointerUp(button, { button: 0, pointerId: 1 });
    act(() => void vi.advanceTimersByTime(2000));
    // Enter and Space, which tap at once.
    fireEvent.click(button, { detail: 0 });
    expect(onPress).not.toHaveBeenCalled();
  } finally {
    vi.useRealTimers();
  }
});

test.each(["longPress", "doubleTap"] as const)("a widget with only a %s that would do nothing now is dimmed, as any other", (gesture) => {
  tapless({ [gesture]: { enabled: false } });
  expect(screen.getByRole("button", { name: /CPU/ }).getAttribute("aria-disabled")).toBe("true");
});

/** With whichever space there is between a number and its unit. */
const spaced = (text: string | null) => text?.replace(/\s/g, " ") ?? null;

/** How the two levels are said, and that there is no reading, in `language`. */
const wordsIn = (language: UiLanguage) => {
  const { noValue, levelSaid } = CATALOGUES[language]!.panel;
  const words = { noValue, warn: levelSaid("warn"), alarm: levelSaid("alarm") };
  for (const [what, word] of Object.entries(words)) expect(word.trim(), `${what} in ${language}`).not.toBe("");
  return words;
};

const PERCENT: Record<UiLanguage, (n: number) => string> = {
  en: (n) => `${n}%`,
  es: (n) => `${n} %`,
  "pt-BR": (n) => `${n}%`,
  fr: (n) => `${n} %`,
  de: (n) => `${n} %`,
  pl: (n) => `${n}%`,
  ru: (n) => `${n} %`,
  "zh-Hans": (n) => `${n}%`,
  ja: (n) => `${n}%`,
  ko: (n) => `${n}%`,
};
const TAGS = Object.keys(PERCENT) as UiLanguage[];

/** The key `CPU` with `widget` in `language`, with a tap or only showing. */
function keyIn(language: UiLanguage, widget: WidgetDto, over: Partial<ComponentDto> = {}) {
  const shown = { ...component("cpu", "CPU"), widget, ...over };
  return render(
    <TextsProvider language={language}>
      <PanelButton component={shown} label="CPU" allowImage onPress={vi.fn()} />
    </TextsProvider>,
  );
}
/** What a screen reader calls the only button there is. */
function buttonName(): string {
  let name = "";
  screen.getByRole("button", { name: (said) => ((name = said), true) });
  return name;
}

const ONLY_SHOWS = { actionKind: "none", enabled: false } as const;

test.each(TAGS)("in %s a widget that only shows is a meter that says its value, its unit and its level", (language) => {
  const words = wordsIn(language);
  for (const [widget, now, said] of [
    [CPU_46, 46, []],
    [CPU_74, 74, [words.warn]],
    [CPU_91, 91, [words.alarm]],
  ] as const) {
    const { unmount } = keyIn(language, widget, ONLY_SHOWS);
    const meter = screen.getByRole("meter", { name: "CPU" });
    const [least, most, at] = ["aria-valuemin", "aria-valuemax", "aria-valuenow"].map((name) => meter.getAttribute(name));
    expect([least, most, at]).toEqual(["0", "100", String(now)]);
    const text = spaced(meter.getAttribute("aria-valuetext")) ?? "";
    expect(text).toContain(PERCENT[language](now));
    for (const word of said) expect(text).toContain(word);
    if (said.length === 0) for (const word of [words.warn, words.alarm]) expect(text).not.toContain(word);
    unmount();
  }
});

test.each(TAGS)("in %s a widget with no reading is an image that says there is none", (language) => {
  const { noValue } = wordsIn(language);
  keyIn(language, UNREAD, ONLY_SHOWS);
  const image = screen.getByRole("img");
  const name = image.getAttribute("aria-label") ?? "";
  expect(name).toContain("CPU");
  expect(name).toContain(noValue);
  expect(name).not.toMatch(/[\d\u2013]/);
  // Nothing of a number that is not there.
  expect(image.getAttributeNames().filter((each) => each.startsWith("aria-value"))).toEqual([]);
  expect(screen.queryByRole("meter")).toBeNull();
});

test.each(TAGS)("in %s a widget with a tap is a button that says its value and its level", (language) => {
  const words = wordsIn(language);
  const named = (widget: WidgetDto) => {
    const { unmount } = keyIn(language, widget);
    const name = spaced(buttonName()) ?? "";
    expect(screen.queryByRole("meter")).toBeNull();
    unmount();
    return name;
  };
  const times = (name: string, what: string) => name.split(what).length - 1;
  const [calm, warned, alarmed, unread] = [CPU_46, CPU_74, CPU_91, UNREAD].map(named);
  // Each thing once, and nothing of the level while there is nothing to say.
  for (const [name, value] of [[calm, 46], [warned, 74], [alarmed, 91]] as const) {
    expect([times(name, "CPU"), times(name, PERCENT[language](value))], name).toEqual([1, 1]);
  }
  expect([times(calm, words.warn), times(calm, words.alarm)], calm).toEqual([0, 0]);
  expect(times(warned, words.warn), warned).toBe(1);
  expect(times(alarmed, words.alarm), alarmed).toBe(1);
  expect(unread).toContain("CPU");
  expect(unread).toContain(words.noValue);
  expect(unread).not.toMatch(/\d/);
});

test("the level is said in Spanish and in French as those who read them say it", () => {
  const said = (language: UiLanguage, widget: WidgetDto) => {
    const { unmount } = keyIn(language, widget, ONLY_SHOWS);
    const text = spaced(screen.getByRole("meter", { name: "CPU" }).getAttribute("aria-valuetext"));
    unmount();
    return text;
  };
  expect([said("es", CPU_46), said("es", CPU_74), said("es", CPU_91)]).toEqual(["46 %", "74 %, aviso", "91 %, alarma"]);
  expect([said("fr", CPU_74), said("fr", CPU_91)]).toEqual(["74 %, avertissement", "91 %, alarme"]);
  expect(said("es", { ...CPU_74, value: { text: "19,5", unit: "gb" } })).toBe("19,5 GB, aviso");
});

test.each(["longPress", "doubleTap"] as const)("a widget with only a %s says its value and its level, as a button", (gesture) => {
  keyIn("es", CPU_74, { ...ONLY_SHOWS, [gesture]: { enabled: true } });
  expect(screen.queryByRole("meter")).toBeNull();
  const name = spaced(buttonName());
  for (const what of ["CPU", "74 %", "aviso"]) expect(name).toContain(what);
});

test("what is not shown of a widget is said all the same", () => {
  const { unmount } = keyIn("es", { ...CPU_74, hideValue: true }, { ...ONLY_SHOWS, hideLabel: true });
  expect(spaced(screen.getByRole("meter", { name: "CPU" }).getAttribute("aria-valuetext"))).toBe("74 %, aviso");
  unmount();
  keyIn("es", { ...CPU_74, hideValue: true }, { hideLabel: true });
  const name = spaced(buttonName());
  for (const what of ["CPU", "74 %", "aviso"]) expect(name).toContain(what);
});

test("a brain that has said nothing is no reading either", () => {
  keyIn("en", { ...CPU_46, numbers: {}, value: null }, ONLY_SHOWS);
  expect(screen.getByRole("img").getAttribute("aria-label")).toContain(wordsIn("en").noValue);
});

/** The name of the only button as it is seen, or nothing when it is out of sight. */
const nameSeen = () => screen.getByRole("button").querySelector(".plinth-button__label")?.textContent;
const HIDDEN: WidgetDto = { ...UNREAD, look: "nobody/nothing", hideValue: true };

test.each([
  ["nothing of it can be seen", HIDDEN, "CPU"],
  ["all there is to see is a dash", { ...HIDDEN, hideValue: false }, "CPU"],
  ["its value is seen", { ...CPU_46, look: "nobody/nothing" }, undefined],
  ["its drawing is seen", { ...HIDDEN, look: RADAR }, undefined],
] as const)("a Quit with a widget and its name hidden is never blank: %s", (_, widget, seen) => {
  usePanelStore.setState({ looks: { [RADAR]: SVG } });
  keyIn("en", widget, { appAction: "quit", hideLabel: true });
  expect(nameSeen()).toBe(seen);
});

test("a picture is enough for the name of a button with a widget to stay hidden", () => {
  usePanelStore.setState({ images: { own: "data:image/png;base64,iVBORw0KGgo=" } });
  keyIn("en", HIDDEN, { appAction: "quit", hideLabel: true, imageId: "own" });
  expect(nameSeen()).toBeUndefined();
});

test.each([
  ["4000ms", "40"],
  ["20000ms", "200"],
  ["1000ms", "10"],
])("a turn of %s is told in %s steps, ten each second", (turn, steps) => {
  const { container } = render(cell({ widget: { ...CPU_46, parts: { ...CPU_46.parts, turn } }, motion: "steps" }));
  const host = rootIn(container)!.host as HTMLElement;
  expect(host.style.getPropertyValue("--w-steps")).toBe(steps);
});

test.each([
  ["full", "2500ms", "38", 2533.333],
  ["full", "4000ms", "60", 4000],
  ["steps", "1250ms", "13", 1300],
  ["still", "2500ms", "", 2500],
] as const)("with %s a turn of %s is told in a whole number of steps, %s, and as long as they are", (motion, turn, steps, ms) => {
  const { container } = render(cell({ widget: { ...CPU_46, parts: { ...CPU_46.parts, turn } }, motion }));
  const { style } = rootIn(container)!.host as HTMLElement;
  expect(style.getPropertyValue("--w-steps")).toBe(steps);
  expect(parseFloat(style.getPropertyValue("--w-turn"))).toBeCloseTo(ms, 2);
});

test.each([
  ["as they are drawn", "always", "quality", "full"],
  ["slowed", "always", "balanced", "steps"],
  ["still", "always", "performance", "still"],
  ["still by less motion", "reduced", "quality", "still"],
] as const)("the drawing moves as the pictures of the panel do: %s", (_, motion, movingPictures, told) => {
  usePanelStore.setState({ looks: { [RADAR]: SVG }, view: { ...viewWith([[component("cpu", "CPU")]]), motion, movingPictures } });
  const { container } = render(<PanelButton component={{ ...component("cpu", "CPU"), widget: CPU_46 }} label="CPU" allowImage onPress={vi.fn()} />);
  expect((rootIn(container)!.host as HTMLElement).dataset.motion).toBe(told);
});

test("only the drawings that are texts are kept", async () => {
  const sent = { [RADAR]: SVG, "performance-meter/gauge": 7, "performance-meter/bar": null };
  vi.mocked(invoke).mockImplementation((command) => Promise.resolve(command === "widget_looks" ? sent : command === "template_images" ? {} : viewWith([[]])));
  await usePanelStore.getState().load();
  expect(usePanelStore.getState().looks).toEqual({ [RADAR]: SVG });
});
