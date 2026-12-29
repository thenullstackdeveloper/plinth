import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";

import type { ActionError } from "../actionError";
import { TextsProvider } from "../texts";
import type { UiLanguage } from "../texts/languages";
import { ErrorStrip } from "./ErrorStrip";

test.each<[UiLanguage, ActionError["failed"], string]>([
  ["en", { what: "press", button: "Música" }, '"Música" did not work'],
  ["en", { what: "page" }, "The page did not change"],
  ["en", { what: "load" }, "The panel did not load"],
  ["es", { what: "press", button: "Música" }, "«Música» no funcionó"],
  ["es", { what: "page" }, "La página no cambió"],
  ["es", { what: "load" }, "El panel no se cargó"],
])("in %s, what did not work is told: %j", (language, failed, title) => {
  render(
    <TextsProvider language={language}>
      <ErrorStrip error={{ failed, reason: "why" }} onDismiss={() => {}} />
    </TextsProvider>,
  );
  // The reason is Rust's, as it came.
  expect([...screen.getByRole("alert").children].map((line) => line.textContent)).toEqual([title, "why"]);
});
