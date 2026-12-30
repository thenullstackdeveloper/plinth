import type { Meta, StoryObj } from "@storybook/react-vite";

import { Sign } from "./Signs";

const NAMES = ["up", "down", "copy", "remove", "list", "grip", "import", "reload", "folder"] as const;

const meta = {
  title: "Components/Signs",
  component: Sign,
  parameters: { window: "settings" },
  args: { name: "up" },
  render: () => (
    <main className="settings-window">
      {NAMES.map((name) => (
        <Sign key={name} name={name} />
      ))}
    </main>
  ),
} satisfies Meta<typeof Sign>;

export default meta;

export const Every: StoryObj<typeof meta> = {};
