import type { Meta, StoryObj } from "@storybook/react-vite";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { expect, mocked, waitFor } from "storybook/test";

import type { RenderView, TemplateImages } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import cristal from "../testing/fixtures/reference/cristal.json";
import { appComponent, component, inRow, viewWith } from "../testing/views";
import { PanelMiniature } from "./PanelMiniature";

const sidebar = [
  appComponent("lock", "Lock", "toggle_lock"),
  appComponent("switch_side", "Switch side", "switch_sidebar", 1),
  appComponent("quit", "Quit", "quit", 2),
];
const view = viewWith([inRow([component("volume_up", "Volume up"), component("browser", "Browser")])], { sidebar });

/** What Rust answers: the view and its images, and nothing else, as the miniature asks for nothing else. */
function answering(answer: RenderView, images: TemplateImages = {}) {
  mocked(invoke).mockImplementation(async (cmd: string) => {
    if (cmd === "render_state") return answer;
    if (cmd === "template_images") return images;
    throw new Error(`unexpected command ${cmd}`);
  });
}

const meta = {
  title: "Views/PanelMiniature",
  component: PanelMiniature,
  parameters: { window: "settings" },
  args: { width: 900, height: 300, box: { width: 380, height: 250 } },
  beforeEach: () => {
    usePanelStore.setState(usePanelStore.getInitialState(), true);
    mocked(listen).mockReset();
    mocked(listen).mockResolvedValue(() => {});
    mocked(invoke).mockReset();
    answering(view);
  },
} satisfies Meta<typeof PanelMiniature>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Where the miniature and the panel in it are, once it is drawn. */
async function boxes(canvasElement: HTMLElement) {
  await waitFor(() => expect(canvasElement.querySelector(".panel-miniature .panel")).not.toBeNull());
  const boxOf = (selector: string) => canvasElement.querySelector(selector)!.getBoundingClientRect();
  return { root: boxOf(".panel-miniature"), panel: boxOf(".panel-miniature .panel") };
}

/** The panel is `width` by `height` on screen, and the miniature takes that room and no more. */
async function expectSize(canvasElement: HTMLElement, width: number, height: number) {
  const { root, panel } = await boxes(canvasElement);
  for (const box of [root, panel]) {
    await expect(Math.abs(box.width - width)).toBeLessThan(1);
    await expect(Math.abs(box.height - height)).toBeLessThan(1);
  }
  await expect(Math.abs(panel.left - root.left)).toBeLessThan(1);
  await expect(Math.abs(panel.top - root.top)).toBeLessThan(1);
}

/** The panel as a window: its width is what fills the box. */
export const AsAWindow: Story = {
  name: "Window",
  play: async ({ canvasElement }) => {
    await expectSize(canvasElement, 380, 380 / 3);
  },
};

/** All of a low touch screen. */
export const AllOfATouchScreen: Story = {
  name: "Touch screen",
  args: { width: 1920, height: 480 },
  play: async ({ canvasElement }) => {
    await expectSize(canvasElement, 380, 95);
  },
};

/** On a display standing on its side, its height is what fills the box. */
export const OnADisplayOnItsSide: Story = {
  name: "Portrait display",
  args: { width: 1080, height: 1920 },
  play: async ({ canvasElement }) => {
    await expectSize(canvasElement, 250 * (1080 / 1920), 250);
  },
};

/** A panel smaller than the box is drawn at its size, never larger. */
export const NeverLargerThanThePanel: Story = {
  tags: ["!dev", "!autodocs"],
  args: { width: 480, height: 200, box: { width: 800, height: 500 } },
  play: async ({ canvasElement }) => {
    await expectSize(canvasElement, 480, 200);
  },
};

/** A template with its own theme and its picture behind the panel. */
export const WithATemplate: Story = {
  name: "Cristal",
  beforeEach: () => {
    answering(cristal.view as unknown as RenderView, cristal.images);
  },
  play: async ({ canvasElement }) => {
    await expectSize(canvasElement, 380, 380 / 3);
    const panel = canvasElement.querySelector(".panel-miniature .panel")!;
    await expect(panel).toHaveAttribute("data-plinth-theme", "cristal");
    await expect(getComputedStyle(panel).backgroundImage).toMatch(/^url\("data:image\//);
  },
};

/** What is under the pointer is never the miniature, and none of its keys takes the focus. */
export const OutOfReach: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvasElement }) => {
    await boxes(canvasElement);
    const keys = [...canvasElement.querySelectorAll<HTMLElement>(".panel-miniature button")];
    await expect(keys).toHaveLength(5);
    for (const key of keys) {
      const { left, top, width, height } = key.getBoundingClientRect();
      const hit = document.elementFromPoint(left + width / 2, top + height / 2);
      await expect(hit).not.toBeNull();
      await expect(hit!.closest(".panel-miniature")).toBeNull();
      key.focus();
      await expect(document.activeElement).not.toBe(key);
    }
  },
};
