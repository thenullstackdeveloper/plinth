import type { Meta, StoryObj } from "@storybook/react-vite";
import { expect, fn, mocked, within } from "storybook/test";

import { DEFAULT_EDITOR } from "../../../e2e/fakeBackend";
import type { EditButton, EditTemplate } from "../../adapters/panelApi";
import type { Gone, Leaving } from "../../pagePlaces";
import { placeKey } from "../../store/editorStore";
import { GoneDialog } from "./GoneDialog";

const { template } = DEFAULT_EDITOR;
const COMBAT = template.pages[1].place;

const button = (id: string): EditButton => {
  const found = template.buttons.find((one) => one.id === id);
  if (found === undefined) throw new Error(`no ${id}`);
  return found;
};

/** What goes with the pages `gone`, by their keys: what is on them, and `links`. */
const without = (from: EditTemplate, gone: string[], links: Gone[] = []): Leaving => {
  const goes = ({ place }: { place: EditButton["place"] }) => gone.includes(placeKey(place));
  const isWhole = ({ id }: EditButton) => links.some(({ button, what }) => what === "all" && button.id === id);
  const pages = from.pages.filter((page) => !goes(page));
  const stays = (id: string) => pages.some(({ place }) => place.kind === "page" && place.folder === id);
  return {
    template: {
      ...from,
      pages,
      folders: from.folders.filter(({ id }) => stays(id)),
      buttons: from.buttons.filter((one) => !goes(one) && !isWhole(one)),
    },
    buttons: from.buttons.filter(goes),
    folders: from.folders.filter(({ id }) => !stays(id)),
    links,
  };
};

const meta = {
  title: "Components/GoneDialog",
  component: GoneDialog,
  parameters: { window: "settings" },
  args: { template, target: { page: COMBAT }, leaving: without(template, ["/combat"]), onDelete: fn(), onClose: fn() },
  render: (args) => (
    <main className="settings-window">
      <GoneDialog {...args} />
    </main>
  ),
} satisfies Meta<typeof GoneDialog>;

export default meta;
type Story = StoryObj<typeof meta>;

const asked = (canvas: Pick<ReturnType<typeof within>, "findByRole">) => canvas.findByRole("dialog", { name: /^Delete the page .*\?$/ });
const linesOf = (dialog: HTMLElement) => within(dialog).getAllByRole("listitem").map((line) => line.textContent);

export const OnlyItsButtons: Story = {
  play: async ({ canvas }) => {
    const dialog = await asked(canvas);
    await expect(dialog).toBeVisible();
    await expect(dialog).toHaveAccessibleName(expect.stringContaining("Combat"));
    await expect(linesOf(dialog)).toEqual([expect.stringMatching(/Combat.*\b1 button$/)]);
    // It says that it can come back.
    await expect(dialog).toHaveTextContent(/\bundo\b/i);
  },
};

export const WithItsFolder: Story = {
  args: { target: { page: template.pages[0].place }, leaving: without(template, ["/menus", "raid/marks"]) },
  play: async ({ canvas }) => {
    const lines = linesOf(await asked(canvas));
    await expect(lines).toEqual([expect.stringMatching(/Menus.*\b4 buttons$/), expect.stringMatching(/Raid › Marks.*\b2 buttons$/)]);
  },
};

export const WithWhatLeadsThere: Story = {
  name: "What leads there",
  args: {
    leaving: without(
      template,
      ["/combat"],
      [
        { button: button("map"), what: "all" },
        { button: button("build"), what: "longPress" },
        { button: button("heal"), what: "doubleTap" },
        { button: button("wolf"), what: "step" },
        { button: button("lock"), what: "all" },
      ],
    ),
  },
  play: async ({ canvas }) => {
    const [, ...links] = linesOf(await asked(canvas));
    await expect(links).toEqual([
      expect.stringMatching(/Map.*Menus/),
      expect.stringMatching(/long press.*Build.*Menus/i),
      expect.stringMatching(/double tap.*Heal.*Menus/i),
      expect.stringMatching(/step.*Wolf.*Raid › Marks/i),
      expect.stringMatching(/Lock.*sidebar/),
    ]);
  },
};

const MANY = Array.from({ length: 40 }, (_, at): Gone => ({ button: { ...button("map"), id: `m${at}`, label: `Map ${at}` }, what: "all" }));

/** What answers is always in sight, and only the list scrolls. */
export const ALongList: Story = {
  name: "Long list",
  args: { leaving: without(template, ["/combat"], MANY) },
  play: async ({ canvas }) => {
    const dialog = await asked(canvas);
    await expect(linesOf(dialog)).toHaveLength(41);
    const { top, bottom } = dialog.getBoundingClientRect();
    await expect(top).toBeGreaterThanOrEqual(0);
    await expect(bottom).toBeLessThanOrEqual(innerHeight);
    await expect(dialog.scrollHeight).toBeLessThanOrEqual(dialog.clientHeight);
    for (const one of within(dialog).getAllByRole("button")) {
      await expect(one.getBoundingClientRect().bottom).toBeLessThanOrEqual(bottom);
    }
  },
};

export const EachAnswerCallsItsOwn: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ args, canvas, userEvent }) => {
    const dialog = await asked(canvas);
    const deletes = within(dialog).getByRole("button", { name: "Delete" });
    await expect(deletes, "Enter deletes nothing").not.toHaveFocus();
    await userEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    await expect(mocked(args.onClose)).toHaveBeenCalledOnce();
    await expect(mocked(args.onDelete)).not.toHaveBeenCalled();
    await userEvent.click(deletes);
    await expect(mocked(args.onDelete)).toHaveBeenCalledOnce();
  },
};
