import type { Meta, StoryObj } from "@storybook/react-vite";
import { invoke } from "@tauri-apps/api/core";
import { expect, mocked, waitFor, within } from "storybook/test";

import type { ComponentDto, RenderView } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import arte from "../testing/fixtures/reference/arte.json";
import continuo from "../testing/fixtures/reference/continuo.json";
import cristal from "../testing/fixtures/reference/cristal.json";
import mosaico from "../testing/fixtures/reference/mosaico.json";
import neon from "../testing/fixtures/reference/neon.json";
import { contrabandPanel } from "../testing/contraband";
import { contrabandDevPanel } from "../testing/contrabandDev";
import { playContraband, playContrabandDev, playContrabandFullScreen, playContrabandStandsStill } from "../testing/contrabandPlay";
import { desktopPanel } from "../testing/desktop";
import { playDesktopMoves, playDesktopStandsStill } from "../testing/desktopPlay";
import { playDesktop } from "../testing/docsPlay";
import { playNiebla, playNieblaFullScreen, playNieblaStandsStill, playNieblaStandsStillInTheWindow } from "../testing/nieblaPlay";
import { appComponent, component, viewWith } from "../testing/views";
import { Panel } from "./Panel";

const sidebar = [
  appComponent("lock", "Lock", "toggle_lock"),
  appComponent("switch_side", "Switch side", "switch_sidebar"),
  appComponent("quit", "Quit", "quit"),
];
const pages = [[component("volume_up", "Volume up")], [component("browser", "Browser")]];
/** Two images that are not the same, for the panel's background and a page's. */
const PANEL_BACKGROUND = "data:image/png;base64,iVBORw0KGgo=";
const PAGE_BACKGROUND = "data:image/png;base64,ab+/";

function showing(overrides: Partial<RenderView> & { at?: number }) {
  return () => {
    usePanelStore.setState({ view: viewWith(pages, { sidebar, ...overrides }) });
  };
}

/**
 * Rust's answer to a press on the view on screen: Lock and Switch side give
 * the view they change, and any other key `null`, as a game key changes
 * nothing on the panel. Without it a press would answer the mock's
 * `undefined`, and the panel would draw nothing.
 */
async function answerAsRust(command: string, args?: unknown): Promise<RenderView | null> {
  const view = usePanelStore.getState().view;
  if (command !== "press" || !view) return null;
  switch ((args as { componentId: string }).componentId) {
    case "lock":
      return { ...view, locked: !view.locked };
    case "switch_side":
      return { ...view, sidebarSide: view.sidebarSide === "left" ? "right" : "left" };
    default:
      return null;
  }
}

const meta = {
  title: "Views/Panel",
  component: Panel,
  beforeEach: () => {
    usePanelStore.setState(usePanelStore.getInitialState(), true);
    mocked(invoke).mockReset();
    mocked(invoke).mockImplementation(answerAsRust);
  },
} satisfies Meta<typeof Panel>;

export default meta;
type Story = StoryObj<typeof meta>;

/** The panel as a template draws it: a page of keys next to the sidebar. */
export const Default: Story = {
  name: "Default",
  beforeEach: showing({}),
  play: async ({ canvas }) => {
    await expect(canvas.queryAllByRole("button").length).toBeGreaterThan(0);
  },
};

/**
 * A meter is called by its name and then by its number, `CPU, 46%`, and has the number over the name: both are in what it is
 * called, and in the other order.
 */
const WITH_METERS = { a11y: { config: { rules: [{ id: "label-content-name-mismatch", enabled: false }] } } };

/** The built-in `desktop/`, the template Plinth opens with the first time, on its page `home`. */
export const Desktop: Story = {
  name: "Desktop",
  parameters: WITH_METERS,
  beforeEach: async () => {
    usePanelStore.setState(await desktopPanel());
  },
  play: async (context) => {
    await playDesktop(context);
    await playDesktopMoves(context);
  },
};

/** With Reduce motion the cabin and the machines of its folders stand still, each on its first frame. */
export const DesktopStandsStill: Story = {
  tags: ["!dev", "!autodocs"],
  parameters: WITH_METERS,
  beforeEach: async () => {
    const { view, ...rest } = await desktopPanel();
    usePanelStore.setState({ view: { ...view, motion: "reduced" }, ...rest });
  },
  play: async (context) => {
    await playDesktop(context);
    await playDesktopStandsStill(context);
  },
};

/** The built-in `contraband/`, the keys of `desktop/` on a roof in the rain, on its page `home`. */
export const Contraband: Story = {
  name: "Contraband",
  parameters: WITH_METERS,
  beforeEach: async () => {
    usePanelStore.setState(await contrabandPanel());
  },
  play: playContraband,
};

/** «Contraband» in full screen on a touch screen of 1920 × 480, the size it was drawn for. */
export const ContrabandFullScreen: Story = {
  name: "Contraband, full screen",
  parameters: { ...WITH_METERS, window: "display" },
  beforeEach: async () => {
    usePanelStore.setState(await contrabandPanel());
  },
  play: playContrabandFullScreen,
};

/** With Reduce motion the city and the pieces stand still, each on its first frame. */
export const ContrabandStandsStill: Story = {
  tags: ["!dev", "!autodocs"],
  parameters: WITH_METERS,
  beforeEach: async () => {
    const { view, ...rest } = await contrabandPanel();
    usePanelStore.setState({ view: { ...view, motion: "reduced" }, ...rest });
  },
  play: playContrabandStandsStill,
};

/** The reference template `contraband-dev/`, for who works with agents in herdr-app. It does not come with Plinth. */
export const ContrabandDev: Story = {
  name: "Contraband Dev",
  parameters: { ...WITH_METERS, window: "display", caption: "For herdr-app. It is copied by hand to the folder of templates, and its keys send the shortcuts of who made it." },
  beforeEach: async () => {
    usePanelStore.setState(await contrabandDevPanel());
  },
  play: playContrabandDev,
};

/** What loads each picture of the sidebar of `desktop/`, by its path: nothing for a file that is not there. */
const CONTROLS = import.meta.glob<string>("../../../crates/plinth-tauri/bundled-templates/desktop/images/bar-*.webp", {
  query: "?inline",
  import: "default",
});
const controlPicture = async (name: string): Promise<string | undefined> =>
  CONTROLS[`../../../crates/plinth-tauri/bundled-templates/desktop/images/bar-${name}.webp`]?.();

/**
 * The sidebar of the built-in `desktop/`, the controls of a ship, with the panel locked and the mouse kept off: the
 * key is turned and the lever is up. Back and Quit are dimmed, as the lock leaves them.
 */
export const NightShiftControls: Story = {
  name: "Night Shift controls",
  parameters: WITH_METERS,
  beforeEach: async () => {
    const { view, images, looks } = await desktopPanel();
    // The fixture has the panel unlocked: the lock is as it is on, like the mouse button.
    const onStyle = view.sidebar.find(({ id }) => id === "mouse")?.style;
    const seen: Record<string, Partial<ComponentDto>> = {
      back: { enabled: false },
      lock: { imageId: "lock-on", style: onStyle },
      quit: { enabled: false },
    };
    const turned = await controlPicture("lock-on");
    usePanelStore.setState({
      view: { ...view, locked: true, mouseGuard: true, sidebar: view.sidebar.map((button) => ({ ...button, ...seen[button.id] })) },
      images: { ...images, ...(turned !== undefined && { "lock-on": turned }) },
      looks,
    });
  },
  play: async ({ canvas }) => {
    const sidebar = within(canvas.getByRole("complementary", { name: "Sidebar" }));
    const controls = sidebar.getAllByRole("button");
    // Nothing is read on them, and a screen reader says each by its name, in the order they always had.
    await expect(controls).toHaveLength(4);
    for (const [at, [name, picture]] of [["Back", "back"], ["Lock", "lock-on"], ["Mouse", "mouse-on"], ["Quit", "quit"]].entries()) {
      const button = controls[at];
      await expect(button).toHaveAccessibleName(name);
      await expect(button.querySelector(".plinth-button__label"), name).toBeNull();
      await expect(button.querySelector(".plinth-button__icon"), name).toBeNull();
      const image = button.querySelector<HTMLImageElement>("img.plinth-button__image");
      const its = await controlPicture(picture);
      await expect(its, `bar-${picture}.webp is there`).toBeDefined();
      await expect(image?.src === its, `${name} has its picture`).toBe(true);
      await image!.decode();
      await expect([image!.naturalWidth, image!.naturalHeight]).toEqual([246, 297]);
    }
    await expect(controls.map((button) => button.getAttribute("aria-pressed"))).toEqual([null, "true", "true", null]);
  },
};

export const SidebarLeft: Story = {
  name: "Sidebar left",
  beforeEach: showing({ sidebarSide: "left" }),
  play: async ({ canvas }) => {
    const aside = canvas.getByRole("complementary", { name: "Sidebar" });
    const page = canvas.getByRole("region", { name: "Page" });
    await expect(aside.compareDocumentPosition(page) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  },
};

export const SidebarRight: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: showing({ sidebarSide: "right" }),
  play: async ({ canvas }) => {
    const aside = canvas.getByRole("complementary", { name: "Sidebar" });
    const page = canvas.getByRole("region", { name: "Page" });
    await expect(aside.compareDocumentPosition(page) & Node.DOCUMENT_POSITION_PRECEDING).toBeTruthy();
  },
};

export const Locked: Story = {
  name: "Locked",
  beforeEach: showing({ locked: true }),
  play: async ({ canvas, canvasElement }) => {
    await expect(canvasElement.querySelector(".panel[data-locked]")).toHaveAttribute("data-locked", "true");
    await expect(canvas.getByRole("button", { name: "Lock" })).toHaveAttribute("aria-pressed", "true");
  },
};

export const CarriesTheMotion: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: showing({}),
  play: async ({ canvasElement }) => {
    // The default, "always": the stylesheet reads it to sink a pressed key.
    // The panel's own `.panel`, not the frame the stories draw it in.
    await expect(canvasElement.querySelector(".panel[data-side]")).toHaveAttribute("data-motion", "always");
  },
};

export const ShowsTheCurrentPage: Story = {
  name: "Second page",
  beforeEach: showing({ at: 1 }),
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("button", { name: "Browser" })).toBeVisible();
    await expect(canvas.queryByRole("button", { name: "Volume up" })).toBeNull();
  },
};

/** A sidebar of `count` buttons, the last of them Quit. */
const sidebarOf = (count: number) => [
  ...Array.from({ length: count - 1 }, (_, at) => appComponent(`lock_${at}`, `Lock ${at + 1}`, "toggle_lock")),
  appComponent("quit", "Quit", "quit"),
];

/**
 * The dialog's buttons have a size of their own, 64px tall in this window. They were as tall as a button
 * of the sidebar, which grows the fewer it has.
 */
export const QuitDialogKeepsItsSizeWhateverTheSidebar: Story = {
  name: "Quit dialog",
  beforeEach: showing({ sidebar: sidebarOf(2) }),
  play: async ({ canvas, canvasElement, userEvent }) => {
    /** How tall Quit is in the sidebar, and each button of the dialog it opens. */
    const heights = async () => {
      const aside = canvas.getByRole("complementary", { name: "Sidebar" });
      const quit = within(aside).getByRole("button", { name: "Quit" });
      await userEvent.click(quit);
      await Promise.all(canvasElement.getAnimations({ subtree: true }).map((a) => a.finished));
      const dialog = canvas.getByRole("alertdialog", { name: "Quit Plinth?" });
      const heightOf = (el: Element) => Math.round(el.getBoundingClientRect().height);
      return { sidebar: heightOf(quit), dialog: within(dialog).getAllByRole("button").map(heightOf) };
    };
    const withTwo = await heights();
    // It takes no answer for the time of a double tap.
    await new Promise((done) => setTimeout(done, 340));
    await userEvent.click(canvas.getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(canvas.queryByRole("alertdialog")).toBeNull());
    usePanelStore.setState({ view: viewWith(pages, { sidebar: sidebarOf(5) }) });
    await canvas.findByRole("button", { name: "Lock 4" });
    const withFive = await heights();

    await expect(withTwo.sidebar).toBeGreaterThan(withFive.sidebar);
    await expect({ withTwo: withTwo.dialog, withFive: withFive.dialog }).toEqual({ withTwo: [64, 64], withFive: [64, 64] });
  },
};

/** A press answers as Rust does: a game key leaves the panel as it is, Lock and Switch side change it. */
export const PressesAnswerAsRust: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: showing({ sidebarSide: "left" }),
  play: async ({ canvas, canvasElement, userEvent }) => {
    await userEvent.click(canvas.getByRole("button", { name: "Volume up" }));
    await expect(await canvas.findByRole("button", { name: "Volume up" })).toBeVisible();
    await userEvent.click(canvas.getByRole("button", { name: "Switch side" }));
    await waitFor(() => expect(canvasElement.querySelector(".panel[data-side]")).toHaveAttribute("data-side", "right"));
    await userEvent.click(canvas.getByRole("button", { name: "Lock" }));
    await waitFor(() => expect(canvasElement.querySelector(".panel[data-side]")).toHaveAttribute("data-locked", "true"));
  },
};

/**
 * The reference template of the theme `neon` as Rust draws it: the view and
 * the images its panel answers (`fixtures/reference/neon.json`, written by
 * `crates/plinth-tauri/tests/generated.rs`), not a view built here.
 */
export const Neon: Story = {
  name: "Neon",
  beforeEach: () => {
    usePanelStore.setState({ view: neon.view as unknown as RenderView, images: neon.images });
  },
  play: async ({ canvas, canvasElement }) => {
    await expect(canvasElement.querySelector(".panel[data-side]")).toHaveAttribute("data-plinth-theme", "neon");
    const drawn = neon.view.view.page.components.length + neon.view.sidebar.length;
    await expect(canvas.getAllByRole("button")).toHaveLength(drawn);
    // Copy is a `group-3` key: the theme's dark key at 85 %, edged in the tone's neon #ff4fd8.
    const copy = getComputedStyle(canvas.getByRole("button", { name: "Copy" }));
    await expect(copy.backgroundColor).toBe("rgba(5, 6, 10, 0.85)");
    await expect(copy.borderTopColor).toBe("rgb(255, 79, 216)");
  },
};

/**
 * The reference template of the theme `mosaico` as Rust draws it, from
 * `fixtures/reference/mosaico.json` like «Neon»: flat keys coloured by
 * function, with no border, and white text and icons.
 */
export const Mosaico: Story = {
  name: "Mosaico",
  beforeEach: () => {
    usePanelStore.setState({ view: mosaico.view as unknown as RenderView, images: mosaico.images });
  },
  play: async ({ canvas, canvasElement }) => {
    await expect(canvasElement.querySelector(".panel[data-side]")).toHaveAttribute("data-plinth-theme", "mosaico");
    // Close is a `danger` key: the tone's solid red, with the theme's radius of 20px.
    const close = canvas.getByRole("button", { name: "Close" });
    const key = getComputedStyle(close);
    await expect(key.backgroundColor).toBe("rgb(179, 38, 30)");
    await expect(key.borderTopLeftRadius).toBe("20px");
    // Its named icon, a mask painted in the tone's white icon colour.
    const glyph = close.querySelector(".plinth-button__icon > .plinth-button__icon--mask");
    await expect(glyph).not.toBeNull();
    await expect(getComputedStyle(glyph as Element).backgroundColor).toBe("rgb(255, 255, 255)");
  },
};

/**
 * The reference template of the theme `continuo` as Rust draws it, from
 * `fixtures/reference/continuo.json` like «Neon»: one picture across the
 * whole panel, behind the page and the sidebar, with clear keys over it.
 */
export const Continuo: Story = {
  name: "Continuo",
  beforeEach: () => {
    usePanelStore.setState({ view: continuo.view as unknown as RenderView, images: continuo.images });
  },
  play: async ({ canvas, canvasElement }) => {
    const panel = canvasElement.querySelector(".panel[data-side]");
    await expect(panel).toHaveAttribute("data-plinth-theme", "continuo");
    await expect(panel).toHaveAttribute("data-panel-background");
    const page = within(canvas.getByRole("region", { name: "Page" }));
    await expect(page.getAllByRole("button")).toHaveLength(17);
    // Copy has no tone: the theme's nearly clear key, at 35 %, so the picture shows through.
    const copy = getComputedStyle(page.getByRole("button", { name: "Copy" }));
    await expect(copy.backgroundColor).toBe("rgba(10, 13, 26, 0.35)");
  },
};

/**
 * The reference template of the theme `arte` as Rust draws it, from
 * `fixtures/reference/arte.json` like «Neon»: every key a tile of the same
 * gold frame, its image, with an icon of game-icons.net drawn over it.
 */
export const Arte: Story = {
  name: "Arte",
  beforeEach: () => {
    usePanelStore.setState({ view: arte.view as unknown as RenderView, images: arte.images });
  },
  play: async ({ canvas, canvasElement }) => {
    const panel = canvasElement.querySelector(".panel[data-side]");
    await expect(panel).toHaveAttribute("data-plinth-theme", "arte");
    const page = within(canvas.getByRole("region", { name: "Page" }));
    const keys = page.getAllByRole("button");
    await expect(keys).toHaveLength(17);
    for (const key of keys) {
      await expect(key.querySelector(".plinth-button__image")).not.toBeNull();
      await expect(key.querySelector(".plinth-button__icon")).not.toBeNull();
    }
    // Strike has no tone: its icon, a named one, paints the theme's gold.
    const strike = page.getByRole("button", { name: "Strike" });
    const glyph = strike.querySelector(".plinth-button__icon--mask");
    await expect(glyph).not.toBeNull();
    await expect(getComputedStyle(glyph as Element).backgroundColor).toBe("rgb(232, 184, 74)");
    // The frame keeps one border on its four sides whatever the key's shape:
    // drawn at 290×150, as a key of the 1920×480 panel, the gold runs as far in
    // from the left edge as from the top one. A frame that scaled its border
    // would give twice as much at the sides.
    const frame = strike.querySelector<HTMLImageElement>("img.plinth-button__image");
    await expect(frame).not.toBeNull();
    await waitFor(() => expect((frame as HTMLImageElement).complete).toBe(true));
    const [width, height] = [290, 150];
    const drawn = document.createElement("canvas");
    drawn.width = width;
    drawn.height = height;
    const context = drawn.getContext("2d") as CanvasRenderingContext2D;
    context.drawImage(frame as HTMLImageElement, 0, 0, width, height);
    const pixels = context.getImageData(0, 0, width, height).data;
    const gold = (x: number, y: number) => {
      const at = (y * width + x) * 4;
      return pixels[at] + pixels[at + 1] + pixels[at + 2] > 150;
    };
    let fromLeft = 0;
    while (fromLeft < width && gold(fromLeft, Math.floor(height / 2))) fromLeft++;
    let fromTop = 0;
    while (fromTop < height && gold(Math.floor(width / 2), fromTop)) fromTop++;
    await expect(fromTop).toBeGreaterThan(0);
    await expect(Math.abs(fromLeft - fromTop)).toBeLessThanOrEqual(1);
  },
};

/**
 * A template of one page and no folder, so the sidebar has no indicator
 * strip: with `Fill screen`, its first button is as high as the first row of
 * keys and its last as low as the last row, as both margins come from the one
 * role `size.panel.padding`.
 */
export const SidebarAlignedWithThePage: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    const keys = Array.from({ length: 3 }, (_, row) =>
      Array.from({ length: 4 }, (_, col) => component(`k${row}${col}`, `K${row}${col}`, { row, col })),
    ).flat();
    usePanelStore.setState({
      view: viewWith([keys], {
        sidebar: sidebar.map((button, row) => ({ ...button, row })),
        sidebarIndicator: false,
        grid: { cols: 10, rows: 4, keySize: 64, mode: "fill" },
      }),
    });
  },
  play: async ({ canvas, canvasElement }) => {
    await Promise.all(canvasElement.getAnimations({ subtree: true }).map((a) => a.finished));
    const aside = canvas.getByRole("complementary", { name: "Sidebar" });
    const buttons = within(aside).getAllByRole("button");
    await expect(buttons).toHaveLength(3);
    const first = buttons[0].getBoundingClientRect();
    const last = buttons[buttons.length - 1].getBoundingClientRect();
    const page = within(canvas.getByRole("region", { name: "Page" }));
    const firstRow = page.getByRole("button", { name: "K00" }).getBoundingClientRect();
    const lastRow = page.getByRole("button", { name: "K20" }).getBoundingClientRect();
    await expect(Math.abs(first.top - firstRow.top)).toBeLessThanOrEqual(0.5);
    await expect(Math.abs(last.bottom - lastRow.bottom)).toBeLessThanOrEqual(0.5);
  },
};

/**
 * A template with a panel background and a page with its own: the panel's
 * image is on the panel itself, outside the page that slides, so it stays
 * still when the page changes, and runs on behind the sidebar, which paints
 * no colour of its own; the page's is drawn over it, in the page's area.
 */
export const PanelBackgroundSpansThePanel: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    const view = viewWith(pages, { sidebar, panelBackgroundId: "t1i0" });
    usePanelStore.setState({
      view: { ...view, view: { ...view.view, page: { ...view.view.page, backgroundId: "t1i1" } } },
      images: { t1i0: PANEL_BACKGROUND, t1i1: PAGE_BACKGROUND },
    });
  },
  play: async ({ canvasElement }) => {
    // The panel's own `.panel`, not the frame the stories draw it in.
    const panel = canvasElement.querySelector<HTMLElement>(".panel[data-side]");
    if (!panel) throw new Error("no .panel[data-side]");
    await expect(getComputedStyle(panel).backgroundImage).toContain(PANEL_BACKGROUND);
    await expect(getComputedStyle(panel).backgroundSize).toBe("cover");
    await expect(panel.closest(".page-slide")).toBeNull();
    // The page's background is on the element that slides with the page.
    const page = canvasElement.querySelector<HTMLElement>(".page-slide");
    if (!page) throw new Error("no .page-slide");
    await expect(getComputedStyle(page).backgroundImage).toContain(PAGE_BACKGROUND);
    await expect(page.closest(".page-slide")).toBe(page);
    await expect(panel.contains(page)).toBe(true);
    const aside = canvasElement.querySelector<HTMLElement>(".sidebar");
    if (!aside) throw new Error("no .sidebar");
    await expect(getComputedStyle(aside).backgroundColor).toBe("rgba(0, 0, 0, 0)");
  },
};

/**
 * The reference template of the theme `cristal` as Rust draws it, from
 * `fixtures/reference/cristal.json` like «Neon»: dark glass keys that blur
 * a night picture across the whole panel, with readings and shortcuts in
 * a sublabel under the label, and a tinted chip behind each tone's icon.
 */
export const Cristal: Story = {
  name: "Cristal",
  beforeEach: () => {
    usePanelStore.setState({ view: cristal.view as unknown as RenderView, images: cristal.images });
  },
  play: async ({ canvas, canvasElement }) => {
    const panel = canvasElement.querySelector(".panel[data-side]");
    await expect(panel).toHaveAttribute("data-plinth-theme", "cristal");
    await expect(panel).toHaveAttribute("data-panel-background");
    const page = within(canvas.getByRole("region", { name: "Page" }));
    // Copy has no tone: the theme's dark glass at 40 %, which blurs the
    // picture behind it, with its soft drop shadow.
    const copy = getComputedStyle(page.getByRole("button", { name: "Copy" }));
    await expect(copy.backdropFilter).toBe("blur(14px)");
    await expect(copy.backgroundColor).toBe("rgba(11, 16, 32, 0.4)");
    await expect(copy.boxShadow).toContain("rgba(0, 0, 0, 0.45) 0px 4px 12px");
    // The CPU reading, with no tap: its figure is the label, and its name
    // the sublabel under it and its description.
    const cpu = page.getByRole("img", { name: "–%" });
    await expect(cpu.querySelector(".plinth-button__sublabel")).toHaveTextContent("CPU");
    await expect(cpu).toHaveAttribute("aria-description", "CPU");
    // Save is a `success` key: a chip of the tone's colour at 22 % behind its icon.
    const chip = page.getByRole("button", { name: "Save" }).querySelector(".plinth-button__chip");
    await expect(chip).not.toBeNull();
    await expect(getComputedStyle(chip as Element).backgroundColor).toBe("rgba(127, 230, 168, 0.22)");
  },
};

/**
 * The reference template `theme-cristal-motion`, loaded only by its stories: its picture, over a
 * megabyte of text, would come with every other one.
 */
async function showCristalMotion(motion: RenderView["motion"]): Promise<void> {
  const { default: moving } = await import("../testing/fixtures/reference/cristal-motion.json");
  usePanelStore.setState({ view: { ...(moving.view as unknown as RenderView), motion }, images: moving.images });
}

/** The panel's `background-image`. */
const panelPicture = (canvasElement: HTMLElement) => {
  const panel = canvasElement.querySelector(".panel[data-side]");
  if (!panel) throw new Error("no panel");
  return getComputedStyle(panel).backgroundImage;
};

/**
 * `cristal` with its lights in motion, as Rust draws it from
 * `fixtures/reference/cristal-motion.json`: the keys of «Cristal» over an
 * animated WebP, whose lights go once round their places in eight seconds.
 * With Reduce motion it stands still.
 */
export const CristalMotion: Story = {
  name: "Cristal, moving",
  beforeEach: () => showCristalMotion("always"),
  play: async ({ canvas, canvasElement }) => {
    await expect(canvasElement.querySelector(".panel[data-side]")).toHaveAttribute("data-plinth-theme", "cristal");
    await expect(panelPicture(canvasElement)).toMatch(/^url\("data:image\/webp;base64,/);
    // The glass of «Cristal», which blurs the picture as it moves.
    const page = within(canvas.getByRole("region", { name: "Page" }));
    await expect(getComputedStyle(page.getByRole("button", { name: "Copy" })).backdropFilter).toBe("blur(14px)");
  },
};

/** With Reduce motion the lights stand still: the picture is its first frame, a PNG. */
export const CristalMotionStandsStill: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => showCristalMotion("reduced"),
  play: async ({ canvasElement }) => {
    await expect(panelPicture(canvasElement)).toMatch(/^url\("data:image\/png;base64,/);
  },
};

/** Said wherever Niebla is shown: what it is for and whose it is not. */
const NIEBLA_NOTICE =
  "For Enshrouded. Unofficial fan template, free, not affiliated with or endorsed by Keen Games. Enshrouded is a trademark of Keen Games GmbH. All the drawings are original.";

/**
 * The reference template `niebla` as Rust draws it, with `time` on its clock, which Rust draws
 * with no reading. Its moving pictures come from the template's own folder, by the paths of
 * `files`: they weigh megabytes, so nothing else loads them and no fixture copies them.
 */
async function showNiebla(motion: RenderView["motion"], time: string): Promise<void> {
  const [{ default: niebla }, { default: mist }, { default: bonfire }] = await Promise.all([
    import("../testing/fixtures/reference/niebla.json"),
    import("../../../crates/plinth-tauri/tests/reference/niebla/images/mist.webp?inline"),
    import("../../../crates/plinth-tauri/tests/reference/niebla/images/bonfire.webp?inline"),
  ]);
  const pictures: Record<string, string> = { "images/mist.webp": mist, "images/bonfire.webp": bonfire };
  const files: Record<string, string> = niebla.files;
  const moving = Object.entries(files).map(([id, path]) => [id, pictures[path]]);
  const view = { ...(niebla.view as unknown as RenderView), motion };
  const { page } = view.view;
  const components = page.components.map((key) => (key.id === "clock" ? { ...key, label: time } : key));
  usePanelStore.setState({
    view: { ...view, view: { ...view.view, page: { ...page, components } } },
    images: { ...niebla.images, ...Object.fromEntries(moving) },
  });
}

/**
 * A whole template for a game, Enshrouded: a mist that moves behind the panel, a bonfire that
 * burns on one of its keys, drawings of its own and a clock.
 */
export const Niebla: Story = {
  name: "Niebla",
  parameters: { caption: NIEBLA_NOTICE },
  beforeEach: () => showNiebla("always", "21:36"),
  play: playNiebla,
};

/** «Niebla» in full screen on a touch screen of 1920 × 480, the size it was drawn for. */
export const NieblaFullScreen: Story = {
  name: "Niebla, full screen",
  parameters: { window: "display", caption: NIEBLA_NOTICE },
  beforeEach: () => showNiebla("always", "21:36"),
  play: playNieblaFullScreen,
};

/** With Reduce motion the mist and the bonfire stand still, each on its first frame. */
export const NieblaStandsStill: Story = {
  tags: ["!dev", "!autodocs"],
  parameters: { window: "display" },
  beforeEach: () => showNiebla("reduced", "21:36"),
  play: playNieblaStandsStill,
};

/** The smallest its keys get: every label still takes one line. */
export const NieblaStandsStillInTheWindow: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => showNiebla("reduced", "21:36"),
  play: playNieblaStandsStillInTheWindow,
};
