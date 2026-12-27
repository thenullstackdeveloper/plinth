import type { StorybookConfig } from "@storybook/react-vite";

const config: StorybookConfig = {
  stories: ["../src/**/*.mdx", "../src/**/*.stories.@(ts|tsx)"],
  addons: ["@storybook/addon-vitest", "@storybook/addon-a11y", "@storybook/addon-docs"],
  framework: { name: "@storybook/react-vite", options: {} },
  // Plinth's icon for the header, served from the app's own icons, not copied.
  staticDirs: [{ from: "../../crates/plinth-tauri/icons", to: "/brand" }],
  // Niebla's stories read its moving pictures from the template's folder, which Vite only serves
  // when told: it is outside `ui/`. Storybook drops the `server` of vite.config.ts, so it goes here.
  viteFinal: (vite) => ({
    ...vite,
    server: {
      ...vite.server,
      fs: { ...vite.server?.fs, allow: [".", "../crates/plinth-tauri/tests/reference"] },
    },
  }),
  // Storybook reports usage by default, even from test runs; Plinth never does.
  core: { disableTelemetry: true },
};

export default config;
