import { invoke } from "@tauri-apps/api/core";
import { render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

import type { ComponentDto } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import { appComponent, hidingLabel, viewWith, withIcon } from "../testing/views";
import { Sidebar } from "./Sidebar";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const ICON = "data:image/png;base64,AA==";

beforeEach(() => {
  vi.mocked(invoke).mockReset();
  usePanelStore.setState({ ...usePanelStore.getInitialState(), images: { t1i0: ICON } }, true);
});

/** The sidebar with `lock` alone, `locked` or not. */
const sidebarWith = (lock: ComponentDto, locked: boolean) => (
  <Sidebar
    components={[lock]}
    locked={locked}
    mouseGuard={false}
    viewKey="root/p0"
    location={viewWith([[]]).view.location}
    indicator={false}
  />
);

const lock = appComponent("lock", "Cerrojo", "toggle_lock");

test.each<[string, ComponentDto, string]>([
  ["its label", lock, "Cerrojo"],
  ["its label, hidden behind its icon", hidingLabel(withIcon(lock, "t1i0")), "Cerrojo"],
  ["its id without a label", { ...lock, id: "my_lock", label: null }, "my_lock"],
])("the lock is called the same locked or not, by %s, and shows pressed while locked", (_, component, name) => {
  const { rerender } = render(sidebarWith(component, false));
  const button = screen.getByRole("button", { name });
  expect(button.textContent).toBe(name);
  expect(button.getAttribute("aria-pressed")).toBe("false");

  rerender(sidebarWith(component, true));
  expect(screen.getByRole("button", { name })).toBe(button);
  expect(button.textContent).toBe(name);
  expect(button.getAttribute("aria-pressed")).toBe("true");
});

test("a lock that hides its label shows only its icon", () => {
  render(sidebarWith(hidingLabel(withIcon(lock, "t1i0")), true));
  const button = screen.getByRole("button", { name: "Cerrojo" });
  expect(button.querySelector("img")?.getAttribute("src")).toBe(ICON);
  // Its name is there for a screen reader, and out of sight.
  expect(button.querySelector(".plinth-visually-hidden")?.textContent).toBe("Cerrojo");
  expect(button.querySelector(".plinth-button__label")).toBeNull();
});
