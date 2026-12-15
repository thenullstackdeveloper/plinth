import { invoke } from "@tauri-apps/api/core";
import { render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import type { DisplaySettings } from "../adapters/panelApi";
import { SettingsView } from "./SettingsView";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const invokeMock = vi.mocked(invoke);

/** The backend answers the settings with `fitRows` by `fitCols`, and no display. */
function backend(fitRows: number, fitCols: number) {
  const settings: DisplaySettings = {
    monitor: null,
    fullScreen: false,
    keySize: "medium",
    layout: "fill",
    motion: "always",
    fitRows,
    fitCols,
  };
  invokeMock.mockImplementation((command: string) => {
    if (command === "list_displays") return Promise.resolve([]);
    if (command === "display_settings") return Promise.resolve(settings);
    if (command === "fit_settings_window") return Promise.resolve();
    return Promise.reject(new Error(`unexpected command ${command}`));
  });
}

beforeEach(() => {
  invokeMock.mockReset();
});

test("the key size says the grid that fits the panel", async () => {
  backend(3, 8);
  render(<SettingsView />);
  const hint = await screen.findByText("Your panel fits up to 3 rows × 8 keys");
  expect(hint.id).toBe("fit-hint");
  expect(screen.getByRole("group", { name: "Key size" }).getAttribute("aria-describedby")).toBe(
    "key-size-hint fit-hint",
  );
});

test("one row and one key are named in the singular", async () => {
  backend(1, 1);
  render(<SettingsView />);
  expect(await screen.findByText("Your panel fits up to 1 row × 1 key")).toBeTruthy();
});
