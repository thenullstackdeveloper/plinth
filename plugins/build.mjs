// Compiles the brain of each widget, `<name>/brain.ts`, to `<name>/brain.wasm`. It is versioned, as a template is:
// CI compiles it again and compares the bytes.
//
//   npm ci                 once, in this folder
//   node build.mjs         over the versioned ones
//   node build.mjs <dir>   into <dir>/<name>/brain.wasm, leaving those alone
import { existsSync } from "node:fs";
import { mkdir, readdir, writeFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import asc from "assemblyscript/asc";

const here = dirname(fileURLToPath(import.meta.url));
const out = process.argv[2] === undefined ? here : resolve(process.argv[2]);

const names = (await readdir(here)).filter((name) => existsSync(join(here, name, "brain.ts"))).sort();
if (names.length === 0) throw new Error("no widget has a brain.ts");

for (const name of names) {
  let wasm = null;
  const { error, stderr } = await asc.main(
    [
      `${name}/brain.ts`,
      "--baseDir", here,
      "--outFile", "brain.wasm",
      "-O3", "--shrinkLevel", "2", "--converge", "--noAssert",
      // Plinth gives a brain nothing: one that asked for `env.abort` would be refused.
      "--use", "abort=",
      // It runs once and is thrown away, so nothing is ever let go.
      "--runtime", "stub",
      // More than this it cannot have, whatever it asks for (4 MB).
      "--maximumMemory", "64",
    ],
    {
      writeFile: (_, contents) => {
        wasm = contents;
      },
    },
  );
  if (error !== null) throw new Error(`${name}: ${stderr.toString()}`, { cause: error });
  await mkdir(join(out, name), { recursive: true });
  await writeFile(join(out, name, "brain.wasm"), wasm);
  console.log(`${name}/brain.wasm: ${wasm.length} bytes`);
}
