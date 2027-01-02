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
import { CLEAR, folderOf, PICTURES } from "./drawing.mjs";
import { SHEET } from "./sheet.mjs";

const TEMPLATES = new URL("../../../crates/plinth-tauri/bundled-templates/", import.meta.url);

const args = process.argv.slice(2);
if (args.includes("--yaml")) {
  const source = readFileSync(new URL("desktop/template.yaml", TEMPLATES), "utf8");
  writeFileSync(fileURLToPath(new URL("contraband/template.yaml", TEMPLATES)), dress(source, SHEET));
} else {
  await renderAll(args, {
    pictures: PICTURES,
    clear: CLEAR,
    folderOf,
    template: "crates/plinth-tauri/bundled-templates/contraband",
    scratch: "contraband-pictures",
  });
}
