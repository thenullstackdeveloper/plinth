import { invoke } from "@tauri-apps/api/core";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import { CPU_46, CPU_91, RADAR, UNREAD } from "../../e2e/radar";
import type { ComponentDto, WidgetDto } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import { component, viewWith } from "../testing/views";
import { TextsProvider } from "../texts";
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

test("a widget that only shows says its value in its name", () => {
  tapless({});
  expect(screen.getByRole("img").getAttribute("aria-label")).toBe("CPU 46%");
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
