import type { StorybookConfig } from "@storybook/react-vite";

const config: StorybookConfig = {
  stories: ["../src/**/*.mdx", "../src/**/*.stories.@(ts|tsx)"],
  addons: ["@storybook/addon-vitest", "@storybook/addon-a11y", "@storybook/addon-docs"],
  framework: { name: "@storybook/react-vite", options: {} },
  // Plinth's icon for the header, served from the app's own icons, not copied.
  staticDirs: [{ from: "../../crates/plinth-tauri/icons", to: "/brand" }],
  // The stories of Night Shift, Contraband and Niebla read their moving pictures from the template's folder, and those of the
  // widgets their drawings from `plugins/`, which Vite only serves when told: they are outside `ui/`. Storybook drops the `server` of vite.config.ts, so it goes here.
  viteFinal: (vite) => ({
    ...vite,
    server: {
      ...vite.server,
      fs: {
        ...vite.server?.fs,
        allow: [".", "../crates/plinth-tauri/tests/reference", "../crates/plinth-tauri/bundled-templates/desktop/images", "../crates/plinth-tauri/bundled-templates/contraband/images", "../plugins"],
      },
    },
  }),
  // Storybook reports usage by default, even from test runs; Plinth never does.
  core: { disableTelemetry: true },
};

export default config;
