import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";

import type { Location } from "../adapters/panelApi";
import { TextsProvider } from "../texts";
import type { UiLanguage } from "../texts/languages";
import { SidebarIndicator } from "./SidebarIndicator";

/** Page `page` of `count`, called `pageName`, inside the folders `names`, outermost first. */
function at(page: number, count: number, pageName: string | null = null, names: string[] = []): Location {
  const trail = names.map((name) => ({ id: name.toLowerCase(), name }));
  return { deck: trail.at(-1)?.id ?? "root", pageIndex: page - 1, pageCount: count, trail, pageName };
}

const MARKS = ["Tools", "Marks"];

test.each<[UiLanguage, string, Location]>([
  ["en", "Page 2 of 3", at(2, 3)],
  ["en", "Page 1 of 3: World", at(1, 3, "World")],
  ["en", "Folder Tools › Marks", at(1, 1, null, MARKS)],
  ["en", "Folder Tools › Marks: Party", at(1, 1, "Party", MARKS)],
  ["en", "Folder Tools › Marks, page 2 of 4", at(2, 4, null, MARKS)],
  ["en", "Folder Tools › Marks, page 2 of 4: Party", at(2, 4, "Party", MARKS)],
  ["es", "Página 2 de 3", at(2, 3)],
  ["es", "Página 1 de 3: World", at(1, 3, "World")],
  ["es", "Carpeta Tools › Marks", at(1, 1, null, MARKS)],
  ["es", "Carpeta Tools › Marks: Party", at(1, 1, "Party", MARKS)],
  ["es", "Carpeta Tools › Marks, página 2 de 4", at(2, 4, null, MARKS)],
  ["es", "Carpeta Tools › Marks, página 2 de 4: Party", at(2, 4, "Party", MARKS)],
])("in %s a screen reader hears %j", (language, name, location) => {
  render(
    <TextsProvider language={language}>
      <SidebarIndicator location={location} />
    </TextsProvider>,
  );
  expect(screen.getByRole("img").getAttribute("aria-label")).toBe(name);
});

test("the names of the folders are in the language of the template, and read as it is", () => {
  const { container } = render(<SidebarIndicator location={at(1, 1, null, ["כלים"])} language="he" />);
  const path = container.querySelector(".sidebar-indicator__path");
  expect(path?.textContent).toBe("כלים");
  expect([path?.getAttribute("lang"), path?.getAttribute("dir")]).toEqual(["he", "auto"]);
});
