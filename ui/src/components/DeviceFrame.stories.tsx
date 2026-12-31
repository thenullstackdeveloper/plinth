import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect } from "storybook/test";

import { cutTextsIn } from "../../e2e/cutTexts";
import type { RenderView, TemplateImages } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import fits from "../testing/fixtures/device-fits.json";
import maxTheme from "../testing/fixtures/max-theme.json";
import defaultTheme from "../testing/fixtures/themes/default.json";
import { appComponent, component, hidingLabel, inRow, viewWith, withIcon } from "../testing/views";
import type { UiLanguage } from "../texts/languages";
import { DeviceFrame, type DeviceFrameProps, type DeviceRefusedProps } from "./DeviceFrame";

/** The least a key of a page measures on a device, and a button of the sidebar: `device_fit.rs`. */
const SMALLEST_KEY = 48;
const SMALLEST_BAR_BUTTON = 44;
/** The layout is in 64ths of a pixel; 47.9 is still too small. */
const ROUNDING = 0.02;

type Fits = Omit<typeof fits, "doesNotFit">;

/** What Rust answers for a device (`device-fits.json`, written by `crates/plinth-tauri/tests/generated.rs`). */
function onDevice(name: keyof Fits) {
  const { view, screen, scale, images } = fits[name];
  return {
    args: { view: view as unknown as RenderView, screen, scale: scale / 100 },
    beforeEach: () => usePanelStore.setState({ images: images as TemplateImages }),
  };
}

const meta = {
  title: "Views/DeviceFrame",
  component: DeviceFrame,
  parameters: { window: "settings" },
  beforeEach: () => usePanelStore.setState(usePanelStore.getInitialState(), true),
} satisfies Meta<DeviceFrameProps>;

export default meta;
type Story = StoryObj<DeviceFrameProps>;

const boxOf = (element: Element) => element.getBoundingClientRect();
const isIn = (inner: DOMRect, outer: DOMRect) =>
  inner.left >= outer.left - 0.5 && inner.right <= outer.right + 0.5 && inner.top >= outer.top - 0.5 && inner.bottom <= outer.bottom + 0.5;

/** The panel of the device, its page and its sidebar, once it is drawn. */
function partsOf(root: HTMLElement) {
  const find = (selector: string) => {
    const found = root.querySelector(selector);
    if (found === null) throw new Error(`there is no ${selector}`);
    return found;
  };
  return {
    panel: find(".panel[data-side]"),
    page: find(".page"),
    bar: find(".sidebar"),
    keys: [...root.querySelectorAll(".page .plinth-button")],
    buttons: [...root.querySelectorAll(".sidebar > button")],
  };
}

/** The panel takes the whole screen and no more, with all of it in, and no key too small for a finger. */
async function expectToFit(root: HTMLElement, { view, screen }: DeviceFrameProps) {
  const { panel, page, bar, keys, buttons } = partsOf(root);
  await expect(boxOf(panel).width).toBeCloseTo(screen.width, 0);
  await expect(boxOf(panel).height).toBeCloseTo(screen.height, 0);
  await expect(keys).toHaveLength(view.view.page.components.length);
  await expect(buttons).toHaveLength(view.sidebar.length);
  for (const [all, area, least] of [[keys, page, SMALLEST_KEY], [buttons, bar, SMALLEST_BAR_BUTTON]] as const) {
    await expect(isIn(boxOf(area), boxOf(panel))).toBe(true);
    for (const button of all) {
      const { width, height } = boxOf(button);
      await expect(Math.min(width, height)).toBeGreaterThanOrEqual(least - ROUNDING);
      await expect(isIn(boxOf(button), boxOf(area))).toBe(true);
    }
  }
}

/**
 * The sidebar is a row across the panel, at its `side`, as high as Rust reserves for it: the padding,
 * the strip and its gap if there is one, and a button. The strip is over the buttons, which are in one
 * line in the order Rust sends them, from edge to edge; the page has the rest.
 */
async function expectARow(root: HTMLElement, { view, scale }: DeviceFrameProps, side: "top" | "bottom") {
  const { panel, page, bar, buttons } = partsOf(root);
  const token = (name: string) => parseFloat((view.theme as Record<string, string>)[`--plinth-size-${name}`]);
  const [pad, gap] = [token("sidebar-padding"), token("sidebar-gap")];
  const strip = view.sidebarIndicator ? token("sidebar-indicator-height") + gap : 0;
  const [row, all, keys] = [boxOf(bar), boxOf(panel), boxOf(page)];
  await expect(panel).toHaveAttribute("data-side", side);
  await expect(row.width).toBeCloseTo(all.width, 0);
  await expect(row.height / scale).toBeCloseTo(2 * pad + strip + token("touch-target-min"), 0);
  await expect(keys.width).toBeCloseTo(all.width, 0);
  await expect(keys.height + row.height).toBeCloseTo(all.height, 0);
  await expect(row[side]).toBeCloseTo(all[side], 0);

  const boxes = buttons.map(boxOf);
  await expect(buttons.map((button) => button.textContent)).toEqual(view.sidebar.map(({ label }) => label));
  for (const [i, box] of boxes.entries()) {
    await expect(box.top).toBeCloseTo(row.top + (pad + strip) * scale, 0);
    await expect(box.left).toBeCloseTo(i === 0 ? row.left + pad * scale : boxes[i - 1].right + gap * scale, 0);
  }
  await expect(boxes.at(-1)!.right).toBeCloseTo(row.right - pad * scale, 0);
  const indicator = bar.querySelector(".sidebar-indicator");
  await expect(indicator !== null).toBe(view.sidebarIndicator);
  if (indicator !== null) {
    await expect(boxOf(indicator).top).toBeCloseTo(row.top + pad * scale, 0);
    await expect(boxOf(indicator).width).toBeCloseTo(row.width - 2 * pad * scale, 0);
  }
}

/** On its side and large enough: as in the window of the computer, with the sidebar beside the page. */
export const FullSize: Story = {
  name: "Full size",
  ...onDevice("fullSize"),
  play: async ({ canvasElement, args }) => {
    await expect(args.scale).toBe(1);
    await expectToFit(canvasElement, args);
    const { panel, page, bar } = partsOf(canvasElement);
    await expect(panel).toHaveAttribute("data-side", "right");
    await expect(boxOf(bar).width).toBeCloseTo(128, 1);
    await expect(boxOf(bar).height).toBeCloseTo(360, 0);
    await expect(boxOf(bar).left).toBeCloseTo(boxOf(page).right, 1);
  },
};

export const AtEighty: Story = {
  name: "At 80 %",
  ...onDevice("at80"),
  play: async ({ canvasElement, args }) => {
    await expect(args.scale).toBe(0.8);
    await expectToFit(canvasElement, args);
    await expectARow(canvasElement, args, "bottom");
  },
};

/** The smallest a template is drawn: its keys are 48 across, and those of the sidebar 44 high. */
export const AtSeventyFive: Story = {
  name: "At 75 %",
  ...onDevice("at75"),
  play: async ({ canvasElement, args }) => {
    await expect(args.scale).toBe(0.75);
    await expectToFit(canvasElement, args);
    await expectARow(canvasElement, args, "bottom");
    const { keys, buttons } = partsOf(canvasElement);
    for (const key of keys) await expect(boxOf(key).width).toBeCloseTo(48, 1);
    // 59 of the panel, as 58 would be 43.5.
    for (const button of buttons) await expect(boxOf(button).height).toBeCloseTo(44.25, 1);
  },
};

/** Not even at 75 %: it cannot be chosen, and the screen says why in the place of the panel. */
export const DoesNotFit: StoryObj<DeviceRefusedProps> = {
  name: "Does not fit",
  args: { screen: fits.doesNotFit.screen, reason: { message: fits.doesNotFit.message, original: null } },
  play: async ({ canvas, canvasElement, args: { screen } }) => {
    const said = canvas.getByText(/does not fit this display/);
    await expect(said).toHaveTextContent(/512.*480/);
    // Upright the sidebar is under the page, not next to it.
    await expect(said).not.toHaveTextContent("sidebar");
    const frame = canvasElement.querySelector(".device-frame")!;
    await expect(boxOf(frame).width).toBeCloseTo(screen.width, 0);
    await expect(boxOf(frame).height).toBeCloseTo(screen.height, 0);
    await expect(isIn(boxOf(said), boxOf(frame))).toBe(true);
    await expect(canvasElement.querySelector(".panel[data-side]")).toBeNull();
  },
};

/** With more than one page: the strip goes over the buttons, also at the top. */
export const BarOnTop: Story = {
  name: "Bar on top",
  ...onDevice("barOnTop"),
  play: async ({ canvasElement, args }) => {
    await expect(args.view.sidebarIndicator).toBe(true);
    await expectToFit(canvasElement, args);
    await expectARow(canvasElement, args, "top");
  },
};

const ICON = "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCA4IDgiPjxjaXJjbGUgY3g9IjQiIGN5PSI0IiByPSI0Ii8+PC9zdmc+";
const withoutName = (id: string, label: string, action: string) => hidingLabel(withIcon(appComponent(id, label, action), "icon"));
const icons = [
  withoutName("lock", "Lock", "toggle_lock"),
  withoutName("mouse", "Mouse", "toggle_mouse_guard"),
  withoutName("back", "Back", "back"),
  withoutName("home", "Home", "home"),
];

/** A phone held upright whose sidebar has the buttons `sidebar`. */
function upright(sidebar: RenderView["sidebar"], overrides: Partial<RenderView> = {}): DeviceFrameProps {
  const page = inRow(["one", "two", "three", "four"].map((id) => component(id, id)));
  const grid = { cols: 4, rows: 10, keySize: 64, mode: "fill" } as const;
  const view = viewWith([page], { sidebar, sidebarSide: "bottom", sidebarIndicator: false, grid, ...overrides });
  return { view, screen: { width: 360, height: 640 }, scale: 1 };
}

const withIcons = () => usePanelStore.setState({ images: { icon: ICON } });

/** A button with a long name takes more of the row than one with an icon, and no name is cut. */
export const TheRowIsSharedByWhatIsInIt: Story = {
  name: "Shared by content",
  args: upright([icons[0], appComponent("switch_side", "Switch side", "switch_sidebar"), icons[3], appComponent("quit", "Quit", "quit")]),
  beforeEach: withIcons,
  play: async ({ canvasElement, args }) => {
    await expectToFit(canvasElement, args);
    await expectARow(canvasElement, args, "bottom");
    const { bar, buttons } = partsOf(canvasElement);
    await expect(cutTextsIn(bar)).toEqual([]);
    const [lock, long, home, quit] = buttons.map((button) => boxOf(button).width);
    await expect(lock).toBeCloseTo(home, 0);
    // By the name, and not by a hair: "Switch side" is over 80 wide, and an icon 40.
    await expect(long).toBeGreaterThan(lock + 20);
    await expect(long).toBeGreaterThan(quit + 20);
  },
};

/** The names of Quit in the templates of Plinth. */
const QUIT: Record<UiLanguage, string> = {
  en: "Quit",
  es: "Salir",
  "pt-BR": "Sair",
  fr: "Quitter",
  de: "Beenden",
  pl: "Wyjdź",
  ru: "Выход",
  "zh-Hans": "退出",
  ja: "終了",
  ko: "종료",
};

/** Makes the letters of `label` a 4 % wider, as those of another font may be. */
function widen(label: HTMLElement) {
  const letters = document.createRange();
  letters.selectNodeContents(label);
  const { width } = letters.getBoundingClientRect();
  label.style.letterSpacing = `${(width * 0.04) / label.textContent!.length}px`;
}

/** The narrowest phone with Quit in `language`: low, so that the ten are in the window at once, where `cutTextsIn` looks. */
function quitIn(language: UiLanguage): DeviceFrameProps {
  const frame = upright([...icons, appComponent("quit", QUIT[language], "quit")], { language });
  return { ...frame, screen: { width: 360, height: 200 } };
}

/** Quit, the only one with a name, is read whole in a row of five on the narrowest phone. */
export const QuitInTenLanguages: Story = {
  name: "Quit, ten languages",
  args: upright(icons),
  beforeEach: withIcons,
  render: () => (
    <div style={{ display: "grid", gridTemplateColumns: "repeat(3, 360px)", alignContent: "start", gap: 8 }}>
      {(Object.keys(QUIT) as UiLanguage[]).map((language) => (
        <div key={language} data-language={language}>
          <DeviceFrame {...quitIn(language)} />
        </div>
      ))}
    </div>
  ),
  play: async ({ canvasElement }) => {
    const frames = [...canvasElement.querySelectorAll<HTMLElement>("[data-language]")];
    await expect(frames).toHaveLength(10);
    for (const frame of frames) {
      const language = frame.dataset.language as UiLanguage;
      const args = quitIn(language);
      const { bar, buttons } = partsOf(frame);
      widen(buttons[4].querySelector<HTMLElement>(".plinth-button__label")!);
      await expect({ language, cut: cutTextsIn(bar) }).toEqual({ language, cut: [] });
      await expectToFit(frame, args);
      await expectARow(frame, args, "bottom");
    }
  },
};

/** With the largest letters a theme can ask for, the row is no higher than Rust reserves, and the page keeps its room. */
export const TheRowKeepsItsHeight: Story = {
  tags: ["!dev", "!autodocs"],
  args: upright([icons[0], appComponent("quit", "Quit", "quit")], { theme: maxTheme, sidebarIndicator: true }),
  beforeEach: withIcons,
  play: async ({ canvasElement, args }) => {
    await expectARow(canvasElement, args, "bottom");
  },
};

const PICTURE = { imageId: "picture" };

/**
 * A row dressed as the one of Night Shift: pictures without a name, a lock with an icon alone, one with its icon and its
 * name, and Quit with a picture of its own. There is nothing to measure an icon against but the height of its button.
 */
function dressed(letters: string): DeviceFrameProps {
  const quit = appComponent("quit", "Quit", "quit");
  const sidebar = [
    hidingLabel({ ...appComponent("back", "Back", "back"), ...PICTURE }),
    withoutName("lock", "Lock", "toggle_lock"),
    { ...withIcon(appComponent("mouse", "Mouse", "toggle_mouse_guard"), "icon"), ...PICTURE },
    hidingLabel({ ...quit, ...PICTURE }),
  ];
  return upright(sidebar, { theme: { ...defaultTheme.vars, "--plinth-font-label-size": letters } });
}
const withPictures = () => usePanelStore.setState({ images: { icon: ICON, picture: ICON } });

async function expectDressed(root: HTMLElement, args: DeviceFrameProps, sizes: { alone: number; named: number }) {
  await expectToFit(root, args);
  await expectARow(root, args, "bottom");
  const { buttons } = partsOf(root);
  const [, lock, mouse] = buttons;
  const iconOf = (button: Element) => boxOf(button.querySelector(".plinth-button__icon")!);
  await expect(iconOf(lock).height).toBeCloseTo(sizes.alone, 0);
  await expect(iconOf(lock).width).toBeCloseTo(sizes.alone, 0);
  await expect(iconOf(mouse).height).toBeCloseTo(sizes.named, 0);
  const name = boxOf(mouse.querySelector(".plinth-button__label")!);
  await expect(iconOf(mouse).right, "the icon goes before its name").toBeLessThanOrEqual(name.left);
  await expect(Math.abs((iconOf(mouse).top + iconOf(mouse).bottom) / 2 - (name.top + name.bottom) / 2)).toBeLessThan(2);
  for (const button of [lock, mouse]) await expect(isIn(iconOf(button), boxOf(button))).toBe(true);
  for (const at of [0, 2, 3]) {
    const [picture, button] = [boxOf(buttons[at].querySelector(".plinth-button__image")!), boxOf(buttons[at])];
    await expect(picture.width).toBeGreaterThan(button.width - 6);
    await expect(picture.height).toBeGreaterThan(button.height - 6);
  }
}

export const ADressedRow: Story = {
  name: "Dressed",
  args: dressed("16px"),
  beforeEach: withPictures,
  play: async ({ canvasElement, args }) => expectDressed(canvasElement, args, { alone: 40, named: 24 }),
};

/** An icon goes with the letters, and does not measure itself against the page or the window. */
export const ADressedRowWithSmallLetters: Story = {
  tags: ["!dev", "!autodocs"],
  args: dressed("12px"),
  beforeEach: withPictures,
  play: async ({ canvasElement, args }) => expectDressed(canvasElement, args, { alone: 30, named: 18 }),
};

/** And with the largest ones it is no larger than its button. */
export const ADressedRowWithLargeLetters: Story = {
  tags: ["!dev", "!autodocs"],
  args: dressed("36px"),
  beforeEach: withPictures,
  play: async ({ canvasElement, args }) => {
    await expectARow(canvasElement, args, "bottom");
    for (const button of partsOf(canvasElement).buttons.slice(1, 3)) {
      await expect(isIn(boxOf(button.querySelector(".plinth-button__icon")!), boxOf(button))).toBe(true);
    }
  },
};

/** Six on the narrowest phone do not all fit as they are: the icons give way, down to 44, and the name does not. */
export const TheIconsGiveWayToTheName: Story = {
  tags: ["!dev", "!autodocs"],
  args: upright([...icons, withoutName("side", "Side", "switch_sidebar"), appComponent("quit", "Beenden", "quit")]),
  beforeEach: withIcons,
  play: async ({ canvasElement, args }) => {
    await expectToFit(canvasElement, args);
    await expectARow(canvasElement, args, "bottom");
    const { bar, buttons } = partsOf(canvasElement);
    await expect(cutTextsIn(bar)).toEqual([]);
    for (const button of buttons.slice(0, -1)) {
      await expect(isIn(boxOf(button.querySelector(".plinth-button__icon")!), boxOf(button))).toBe(true);
    }
  },
};
