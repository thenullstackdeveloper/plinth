// Draws the images of the reference template `contraband-dev/` from `drawing.mjs`.
//
//   node ui/scripts/contraband-dev/render.mjs [--write] [name…]
//
// It draws the pictures named, such as `roof`, or all of them: in `.scratch/contraband-dev-pictures/`, or with
// `--write` in the template. What it needs is in `../template-pictures/encode.mjs`. Neither the build nor the
// tests run it. Then the fixtures are written again:
//
//   PLINTH_UPDATE_FIXTURES=1 cargo test -p plinth-tauri --test generated --test key_timeline --test look_before

import { renderAll } from "../template-pictures/encode.mjs";
import { CLEAR, folderOf, LOOPS, PICTURES, STARTS } from "./drawing.mjs";

/** The pictures that only change once a second: a cursor that is there or not. */
const ONCE_A_SECOND = ["panes"];

await renderAll(process.argv.slice(2), {
  pictures: PICTURES,
  loops: LOOPS,
  starts: STARTS,
  everySecond: ONCE_A_SECOND,
  clear: CLEAR,
  folderOf,
  template: "crates/plinth-tauri/tests/reference/contraband-dev",
  scratch: "contraband-dev-pictures",
});
