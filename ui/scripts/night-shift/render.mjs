// Draws the images of the built-in `desktop/`, `bundled-templates/desktop/images/`, from
// `drawing.mjs`: a still WebP of each, or an animated one of those that move (`LOOPS`). The two
// glasses of its meters go in the folder of their widget, `widgets/performance-meter/`.
//
//   node ui/scripts/night-shift/render.mjs [--write] [name…]
//
// It draws the ones named, such as `cabin`, or all of them. By default it writes to
// `.scratch/night-shift/`; `--write` writes the template's own. What it needs is in
// `../template-pictures/encode.mjs`. Neither the build nor the tests run it. Then the fixtures of the
// template are written again:
//
//   PLINTH_UPDATE_FIXTURES=1 cargo test -p plinth-tauri --test generated --test night_shift

import { renderAll } from "../template-pictures/encode.mjs";
import { folderOf, LOOPS, PICTURES } from "./drawing.mjs";

/** The pictures that only change once a second. */
const ONCE_A_SECOND = ["games", "windows"];

/**
 * The second of its loop a picture starts at, 0 if it is not here. The first frame is all that is seen
 * with Reduce motion: at 7 the cassette hangs straight, the mug steams, the dust is in the air, every
 * light is on and there is no lightning.
 */
const STARTS = { cabin: 7 };

await renderAll(process.argv.slice(2), {
  pictures: PICTURES,
  loops: LOOPS,
  starts: STARTS,
  everySecond: ONCE_A_SECOND,
  folderOf,
  template: "crates/plinth-tauri/bundled-templates/desktop",
  scratch: "night-shift",
});
