// Draws the images of the built-in `contraband/` from `drawing.mjs`, and writes its `template.yaml` from
// the buttons of `desktop/` and `sheet.mjs`.
//
//   node ui/scripts/contraband/render.mjs [--write] [name…]
//   node ui/scripts/contraband/render.mjs --yaml
//
// The first draws the pictures named, such as `city`, or all of them: in `.scratch/contraband-pictures/`,
// or with `--write` in the template. The second writes the YAML alone. What it needs is in
// `../template-pictures/encode.mjs`. Neither the build nor the tests run it. Then the fixtures are written
// again:
//
//   PLINTH_UPDATE_FIXTURES=1 cargo test -p plinth-tauri --test generated --test key_timeline --test look_before

import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { dress } from "../template-pictures/dress.mjs";
import { renderAll } from "../template-pictures/encode.mjs";
import { CLEAR, folderOf, LOOPS, PICTURES } from "./drawing.mjs";
import { SHEET } from "./sheet.mjs";

const TEMPLATES = new URL("../../../crates/plinth-tauri/bundled-templates/", import.meta.url);

/**
 * The second of its loop a picture starts at, 0 if it is not here. The first frame is all that is seen
 * with Reduce motion: at 2 the freighter is whole, clear of the sign, which is lit, and the planet has land
 * in front.
 */
const STARTS = { city: 2, planet: 2 };

/** The colour of the city behind the planet, and how well it is saved: it is large and all of it turns. */
const BEHIND = { planet: "#1d4550" };
const QUALITIES = { planet: 55 };

const args = process.argv.slice(2);
if (args.includes("--yaml")) {
  const source = readFileSync(new URL("desktop/template.yaml", TEMPLATES), "utf8");
  writeFileSync(fileURLToPath(new URL("contraband/template.yaml", TEMPLATES)), dress(source, SHEET));
} else {
  await renderAll(args, {
    pictures: PICTURES,
    loops: LOOPS,
    starts: STARTS,
    clear: CLEAR,
    behind: BEHIND,
    qualities: QUALITIES,
    folderOf,
    template: "crates/plinth-tauri/bundled-templates/contraband",
    scratch: "contraband-pictures",
  });
}
