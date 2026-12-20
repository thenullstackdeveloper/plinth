import type { Meta, StoryObj } from "@storybook/react-vite";
import { invoke } from "@tauri-apps/api/core";
import { expect, mocked, waitFor, within } from "storybook/test";

import type { ImportDone, ImportLauncher, ImportSummary } from "../adapters/panelApi";
import defaultTheme from "../testing/fixtures/themes/default.json";
import { ImportView } from "./ImportView";

/** A profile with a plugin's key and a text left out, and a shortcut whose Cmd became Ctrl. */
const SUMMARY: ImportSummary = {
  profile: "MESH LIVE",
  folderName: "MESH LIVE",
  pages: 2,
  buttons: 14,
  notes: [
    {
      kind: "lost",
      page: "page_1",
      position: "0,2",
      title: "Sky",
      reason: "An action of the plugin Weather (com.example.weather.now): Plinth does not run plugins.",
    },
    {
      kind: "lost",
      page: "page_2",
      position: null,
      title: "",
      reason: "The page had nothing Plinth can import, so it is left out.",
    },
    {
      kind: "changed",
      page: "page_1",
      position: "1,0",
      title: "Copy",
      reason: "Its Cmd became Ctrl (it was cmd+c): a shortcut of a macOS app may do something else here.",
    },
  ],
  launchers: [],
  contrast: [],
  reportOnly: false,
  error: null,
};

/** A link and a program the template opens, which the user has not got yet. */
const LAUNCHERS: ImportLauncher[] = [
  { name: "example-com", target: "https://example.com", kind: "link" },
  { name: "obs64", target: "C:\\Tools\\obs64.exe", kind: "program" },
];

const REFUSED: ImportSummary = {
  profile: "",
  folderName: "",
  pages: 0,
  buttons: 0,
  notes: [],
  launchers: [],
  contrast: [],
  reportOnly: false,
  error: "`old.streamDeckProfile` is a Stream Deck profile of version 1.0, which Plinth cannot import yet",
};

/** A profile of plugins only: nothing to import, so only its report, with every key left out. */
const REPORT_ONLY: ImportSummary = {
  profile: "Live: Plugins!",
  folderName: "Live Plugins",
  pages: 0,
  buttons: 0,
  notes: [
    {
      kind: "lost",
      page: "page_1",
      position: "0,0",
      title: "Sky",
      reason: "An action of the plugin Weather (com.example.weather.now): Plinth does not run plugins.",
    },
    {
      kind: "lost",
      page: "page_1",
      position: null,
      title: "",
      reason: "The page had nothing Plinth can import, so it is left out.",
    },
  ],
  launchers: [],
  contrast: [],
  reportOnly: true,
  error: null,
};

/** The report saved where the user picked. */
const REPORT_SAVED: ImportDone = {
  path: "D:\\Decks\\Live Plugins.import-report.json",
  inMyTemplates: false,
  launchersError: null,
};

/**
 * The backend as the Tauri commands answer: the summary, `done` for `import_accept`, `saved` for
 * `import_save_report`, and nothing for `import_cancel`.
 */
function backend(summary: ImportSummary, done: ImportDone, saved: ImportDone = REPORT_SAVED) {
  mocked(invoke).mockImplementation(async (cmd: string) => {
    if (cmd === "import_summary") return summary;
    if (cmd === "import_accept") return done;
    if (cmd === "import_save_report") return saved;
    if (cmd === "import_cancel") return undefined;
    throw new Error(`unexpected command ${cmd}`);
  });
}

/** Whether `cmd` was sent, and with what. */
function sent(cmd: string): unknown[] {
  return mocked(invoke)
    .mock.calls.filter(([c]) => c === cmd)
    .map(([, args]) => args);
}

const IN_MY_TEMPLATES: ImportDone = {
  path: "%APPDATA%\\plinth\\templates\\MESH LIVE",
  inMyTemplates: true,
  launchersError: null,
};

/** `#rrggbb` as the browser reports a colour it painted. */
function rgb(hex: string): string {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16));
  return `rgb(${r}, ${g}, ${b})`;
}

const meta = {
  title: "Views/ImportView",
  component: ImportView,
  // Inside the import window, on the settings window's frame.
  parameters: { window: "import" },
  decorators: [
    (Story) => (
      <main className="settings">
        <Story />
      </main>
    ),
  ],
  beforeEach: () => {
    mocked(invoke).mockReset();
    backend(SUMMARY, IN_MY_TEMPLATES);
  },
} satisfies Meta<typeof ImportView>;

export default meta;
type Story = StoryObj<typeof meta>;

export const LossesAndChanges: Story = {
  name: "Summary",
  play: async ({ canvas, canvasElement }) => {
    await expect(await canvas.findByText("MESH LIVE", { selector: "strong:first-child" })).toBeVisible();
    // In the import window, 560 wide, not in the panel's frame, on a canvas of the theme.
    await expect(canvasElement.querySelector(".panel")).toBeNull();
    await expect(canvasElement.querySelector("main.settings")?.getBoundingClientRect().width).toBe(560);
    await expect(getComputedStyle(document.body).backgroundColor).toBe(rgb(defaultTheme.vars["--plinth-color-surface-raised"]));
    await expect(canvas.getByText(/with 2 pages and 14 buttons/)).toBeVisible();
    const lost = within(canvas.getByRole("region", { name: "Left out" }));
    await expect(lost.getAllByRole("listitem")).toHaveLength(2);
    await expect(lost.getByText("Sky")).toBeVisible();
    await expect(lost.getByText("page_1, row 0, column 2")).toBeVisible();
    await expect(lost.getByText(/Plinth does not run plugins/)).toBeVisible();
    // A page has no cell, and a note with no title says so.
    await expect(lost.getByText("Untitled")).toBeVisible();
    await expect(lost.getByText("page_2")).toBeVisible();
    const changed = within(canvas.getByRole("region", { name: "Changed" }));
    await expect(changed.getByText(/Its Cmd became Ctrl/)).toBeVisible();
    await expect(canvas.getByRole("button", { name: "Import" })).toBeEnabled();
    await expect(canvas.getByRole("button", { name: "Cancel" })).toBeEnabled();
  },
};

export const Refused: Story = {
  name: "Refused",
  beforeEach: () => {
    backend(REFUSED, IN_MY_TEMPLATES);
  },
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("alert")).toHaveTextContent("which Plinth cannot import yet");
    await expect(canvas.queryByRole("button", { name: "Import" })).toBeNull();
    await expect(canvas.queryByRole("region")).toBeNull();
    await expect(canvas.getByRole("button", { name: "Close" })).toBeEnabled();
  },
};

export const Imported: Story = {
  name: "Imported",
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("button", { name: "Import" }));
    await waitFor(() => expect(sent("import_accept")).toEqual([{ launchers: [] }]));
    const status = await canvas.findByRole("status");
    await expect(status).toHaveTextContent(IN_MY_TEMPLATES.path!);
    await expect(status).toHaveTextContent("It is in My templates, in the tray menu.");
    await expect(canvas.queryByRole("button", { name: "Import" })).toBeNull();
    await expect(canvas.queryByRole("region")).toBeNull();
    await userEvent.click(canvas.getByRole("button", { name: "Close" }));
    await waitFor(() => expect(sent("import_cancel")).toHaveLength(1));
  },
};

export const ImportedElsewhere: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend(SUMMARY, { path: "D:\\Decks\\MESH LIVE", inMyTemplates: false, launchersError: null });
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("button", { name: "Import" }));
    const status = await canvas.findByRole("status");
    await expect(status).toHaveTextContent("D:\\Decks\\MESH LIVE");
    await expect(status).toHaveTextContent("move it to My templates");
  },
};

export const FolderNotPicked: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend(SUMMARY, { path: null, inMyTemplates: false, launchersError: null });
  },
  play: async ({ canvas, userEvent }) => {
    const accept = await canvas.findByRole("button", { name: "Import" });
    await userEvent.click(accept);
    await waitFor(() => expect(sent("import_accept")).toHaveLength(1));
    // Nothing was written: the summary and Import stay.
    await waitFor(() => expect(accept).toBeEnabled());
    await expect(canvas.queryByRole("status")).toBeNull();
    await expect(canvas.getByRole("region", { name: "Left out" })).toBeVisible();
  },
};

export const Launchers: Story = {
  name: "Launchers",
  beforeEach: () => {
    backend({ ...SUMMARY, launchers: LAUNCHERS }, IN_MY_TEMPLATES);
  },
  play: async ({ canvas, userEvent }) => {
    const launchers = within(await canvas.findByRole("region", { name: "Launchers" }));
    const items = launchers.getAllByRole("listitem");
    await expect(items).toHaveLength(2);
    // Each one with exactly what it opens and the warning, unticked.
    for (const [index, launcher] of LAUNCHERS.entries()) {
      const item = within(items[index]);
      await expect(item.getByText(launcher.target, { exact: true })).toBeVisible();
      await expect(item.getByText("Opens something outside Plinth")).toBeVisible();
      await expect(item.getByRole("checkbox", { name: launcher.name })).not.toBeChecked();
    }
    await userEvent.click(launchers.getByRole("checkbox", { name: "obs64" }));
    await expect(launchers.getByRole("checkbox", { name: "obs64" })).toBeChecked();
    await userEvent.click(canvas.getByRole("button", { name: "Import" }));
    await waitFor(() => expect(sent("import_accept")).toEqual([{ launchers: ["obs64"] }]));
  },
};

export const LaunchersNotAdded: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend(
      { ...SUMMARY, launchers: LAUNCHERS },
      {
        ...IN_MY_TEMPLATES,
        launchersError: "launchers.json is not valid: expected value at line 1 column 1; its launchers were not added.",
      },
    );
  },
  play: async ({ canvas, userEvent }) => {
    await userEvent.click(await canvas.findByRole("button", { name: "Import" }));
    await expect(await canvas.findByRole("status")).toHaveTextContent("It is in My templates");
    await expect(canvas.getByRole("alert")).toHaveTextContent("launchers.json is not valid");
    await expect(canvas.queryByRole("region", { name: "Launchers" })).toBeNull();
  },
};

export const ReportOnly: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend(REPORT_ONLY, IN_MY_TEMPLATES);
  },
  play: async ({ canvas, userEvent }) => {
    await expect(await canvas.findByText(/has nothing Plinth can import/)).toBeVisible();
    const lost = within(canvas.getByRole("region", { name: "Left out" }));
    await expect(lost.getAllByRole("listitem")).toHaveLength(2);
    await expect(lost.getByText("page_1, row 0, column 0")).toBeVisible();
    await expect(lost.getByText(/Plinth does not run plugins/)).toBeVisible();
    await expect(canvas.queryByRole("button", { name: "Import" })).toBeNull();
    await expect(canvas.getByRole("button", { name: "Cancel" })).toBeEnabled();
    await userEvent.click(canvas.getByRole("button", { name: "Save report…" }));
    await waitFor(() => expect(sent("import_save_report")).toHaveLength(1));
    await expect(sent("import_accept")).toHaveLength(0);
    const status = await canvas.findByRole("status");
    await expect(status).toHaveTextContent(`Saved to ${REPORT_SAVED.path!}`);
    await expect(canvas.queryByRole("button", { name: "Save report…" })).toBeNull();
    await expect(canvas.queryByRole("region")).toBeNull();
    await userEvent.click(canvas.getByRole("button", { name: "Close" }));
    await waitFor(() => expect(sent("import_cancel")).toHaveLength(1));
  },
};

export const ReportNotSaved: Story = {
  tags: ["!dev", "!autodocs"],
  beforeEach: () => {
    backend(REPORT_ONLY, IN_MY_TEMPLATES, { path: null, inMyTemplates: false, launchersError: null });
  },
  play: async ({ canvas, userEvent }) => {
    const save = await canvas.findByRole("button", { name: "Save report…" });
    await userEvent.click(save);
    await waitFor(() => expect(sent("import_save_report")).toHaveLength(1));
    // Nothing was written: the notes and Save report… stay.
    await waitFor(() => expect(save).toBeEnabled());
    await expect(canvas.queryByRole("status")).toBeNull();
    await expect(canvas.getByRole("region", { name: "Left out" })).toBeVisible();
  },
};

export const ContrastProblems: Story = {
  name: "Contrast warning",
  beforeEach: () => {
    // A key whose title colour is dark grey, over the default theme's dark button.
    backend(
      {
        ...SUMMARY,
        contrast: [
          {
            component: "page_1_r0_c0",
            tone: null,
            foreground: "color.button.text.rest",
            background: "color.button.background.rest",
            ratio: 1.13,
            required: 4.5,
          },
        ],
      },
      IN_MY_TEMPLATES,
    );
  },
  play: async ({ canvas }) => {
    const contrast = await canvas.findByRole("region", { name: "Contrast" });
    await expect(within(contrast).getByRole("listitem")).toHaveTextContent(
      "page_1_r0_c0 · color.button.text.rest on color.button.background.rest · 1.1:1 (needs 4.5:1)",
    );
    // A warning: the template is still offered.
    await expect(canvas.getByRole("button", { name: "Import" })).toBeEnabled();
  },
};

export const NoContrastSectionWhenAllIsReadable: Story = {
  tags: ["!dev", "!autodocs"],
  play: async ({ canvas }) => {
    await expect(await canvas.findByRole("region", { name: "Changed" })).toBeVisible();
    await expect(canvas.queryByRole("region", { name: "Contrast" })).toBeNull();
  },
};
