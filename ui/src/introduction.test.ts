import { expect, test } from "vitest";

import introduction from "./docs/Introduction.mdx?raw";

const repo = "https://github.com/thenullstackdeveloper/plinth";

test("the introduction embeds the live panel, the version and its links", () => {
  // The live panel, from the panel's own stories.
  expect(introduction).toMatch(/import \* as PanelStories from "\.\.\/components\/Panel\.stories(\.tsx)?";/);
  expect(introduction).toContain("<Canvas of={PanelStories.Default}");
  // The version, from the package and never written by hand.
  expect(introduction).toMatch(/import \{ version \} from "\.\.\/\.\.\/package\.json";/);
  expect(introduction).toContain("{version}");
  // The repository, its licence, the template format and the releases.
  for (const url of [`${repo})`, `${repo}/blob/main/LICENSE)`, `${repo}/blob/main/docs/templates.md)`, `${repo}/releases)`]) {
    expect(introduction).toContain(`](${url}`);
  }
  // The ways into Foundations, Components and the theme gallery.
  expect(introduction).toMatch(/\]\(\?path=\/(docs|story)\/foundations-[a-z-]+--[a-z-]+\)/);
  expect(introduction).toMatch(/\]\(\?path=\/(docs|story)\/components-[a-z-]+--[a-z-]+\)/);
  expect(introduction).toMatch(/\]\(\?path=\/story\/foundations-theme-gallery--gallery\)/);
});
