import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, within } from "storybook/test";

import type { RenderView } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import { appComponent, component, viewWith } from "../testing/views";
import { Panel } from "./Panel";

const sidebar = [
  appComponent("lock", "Lock", "toggle_lock"),
  appComponent("switch_side", "Switch side", "switch_sidebar"),
  appComponent("quit", "Quit", "quit"),
];
const pages = [[component("world_map", "World map")], [component("bags", "Bags")]];

function showing(overrides: Partial<RenderView> & { at?: number }) {
  return () => {
    usePanelStore.setState({ view: viewWith(pages, { sidebar, ...overrides }) });
  };
}

const meta = {
  title: "Views/Panel",
  component: Panel,
  beforeEach: () => {
    usePanelStore.setState(usePanelStore.getInitialState(), true);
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
    await expect(canvas.getByRole("button", { name: "Unlock" })).toBeVisible();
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
    await expect(canvas.getByRole("button", { name: "Bags" })).toBeVisible();
    await expect(canvas.queryByRole("button", { name: "World map" })).toBeNull();
  },
};

/** The dialog's buttons are as large as a button of the sidebar, Quit's there, each way. */
export const QuitDialogMatchesTheSidebar: Story = {
  name: "Quit dialog",
  beforeEach: showing({}),
  play: async ({ canvas, canvasElement, userEvent }) => {
    const aside = canvas.getByRole("complementary", { name: "Sidebar" });
    const sidebarQuit = within(aside).getByRole("button", { name: "Quit" });
    await userEvent.click(sidebarQuit);
    await Promise.all(canvasElement.getAnimations({ subtree: true }).map((a) => a.finished));
    const quit = sidebarQuit.getBoundingClientRect();
    const dialog = canvas.getByRole("alertdialog", { name: "Quit Plinth?" });
    for (const button of within(dialog).getAllByRole("button")) {
      const b = button.getBoundingClientRect();
      await expect(Math.abs(b.width - quit.width)).toBeLessThanOrEqual(1);
      await expect(Math.abs(b.height - quit.height)).toBeLessThanOrEqual(1);
    }
  },
};
