import type { StorybookConfig } from "@storybook/react-vite";

const config: StorybookConfig = {
  stories: ["../src/**/*.mdx", "../src/**/*.stories.@(ts|tsx)"],
  addons: ["@storybook/addon-vitest", "@storybook/addon-a11y", "@storybook/addon-docs"],
  framework: { name: "@storybook/react-vite", options: {} },
  // Plinth's icon for the header, served from the app's own icons, not copied.
  staticDirs: [{ from: "../../crates/plinth-tauri/icons", to: "/brand" }],
  // Storybook reports usage by default, even from test runs; Plinth never does.
  core: { disableTelemetry: true },
};

export default config;
