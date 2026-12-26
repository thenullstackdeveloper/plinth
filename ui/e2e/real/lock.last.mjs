import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { expect, test } from "@playwright/test";

import { DATA_ROOT, drawn, drawsAgain, startPlinth, stopsDrawing } from "./plinth.mjs";
import { lockSession, tellSession, UNLOCKED } from "./windows.mjs";

/** Lights that move behind the whole panel, at 15 frames a second. */
const LIGHTS = fileURLToPath(
  new URL("../../../crates/plinth-tauri/tests/reference/theme-cristal-motion/bokeh.webp", import.meta.url),
);

const TEMPLATE = `schema_version: "1.0"
metadata: { game: "Desktop", version: "lock", author: "plinth" }
panel_background: { image: "bokeh.webp" }
pages:
  - id: main
    components:
      - { id: key, position: { row: 0, col: 0 }, keys: "m", label: "Key" }
sidebar:
  default_side: right
  components:
    - { id: lock, position: { row: 0, col: 0 }, action: "app.toggle_lock", label: "Lock" }
`;

test.describe.configure({ timeout: 120_000 });

// The session stays locked: this is the last of all the tests, and nothing here presses anything.
test("with the session locked for real the panel is not drawn", async () => {
  const dir = mkdtempSync(join(DATA_ROOT, "lock-"));
  const template = join(dir, "lock");
  mkdirSync(template);
  writeFileSync(join(template, "template.yaml"), TEMPLATE);
  cpSync(LIGHTS, join(template, "bokeh.webp"));
  let plinth;
  try {
    plinth = await startPlinth({ template, prefs: { motion: "always" } });
    const { page, child } = plinth;
    expect(await drawn(page, 3_000)).toBeGreaterThan(60);

    // Windows gives the notice of this one.
    await lockSession();
    await stopsDrawing(page);
    expect(await drawn(page, 3_000)).toBeLessThan(10);

    // Nobody can type the password here, so the way back is only told.
    await tellSession(child.pid, UNLOCKED);
    await drawsAgain(page);
    expect(await drawn(page, 3_000)).toBeGreaterThan(60);
  } finally {
    await plinth?.stop();
    rmSync(dir, { recursive: true, force: true, maxRetries: 20, retryDelay: 250 });
  }
});
