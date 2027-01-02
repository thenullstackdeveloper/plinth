// Gives the buttons of a template another look: `dress(source, sheet)` reads the YAML of one, such as the
// built-in `desktop/`, and writes that of another with the same buttons where the sheet says, with its
// pictures and its colours. What a button says and does is never written in a sheet: it is copied.
//
// It reads YAML as `desktop/template.yaml` is written, a button in braces for each item of `components`,
// and stops if it finds anything else. What it writes is checked by Plinth, as any template.

/**
 * Where a button goes and how it looks. What is not said is as in the source, and `null` takes away
 * what the source has.
 *
 * @typedef {object} Cell
 * @property {number[]} [at] its row, its column and, if it takes more than one, how many of each
 * @property {string | null} [image]
 * @property {Record<string, string> | null} [style]
 * @property {string | null} [icon]
 * @property {boolean} [hideLabel]
 * @property {string | null} [sublabel] as it is written in YAML
 * @property {string} [look] which drawing of its widget it has
 * @property {{ image?: string, style?: Record<string, string> }[] | null} [states] one for each of the source
 */

/**
 * @typedef {object} Sheet
 * @property {string} header the comment the file begins with
 * @property {string} name its title
 * @property {string} version
 * @property {string} panelBackground
 * @property {Record<string, string>} [effects]
 * @property {Record<string, string | number>} theme
 * @property {{ rows: number, cols: number, cells: Record<string, Cell> }} home
 * @property {Record<string, { rows: number, cols: number, cells: Record<string, Cell> }>} folders
 * @property {Record<string, Cell>} sidebar
 */

/** How long a line may be before what is in it goes on the next one. */
const WIDE = 170;

/** Where what opens at `from` in `text` closes. What is in quotes does not count. */
function closeOf(text, from) {
  let depth = 0;
  let isQuoted = false;
  for (let at = from; at < text.length; at++) {
    const letter = text[at];
    if (isQuoted) {
      if (letter === "\\") at++;
      else if (letter === '"') isQuoted = false;
    } else if (letter === '"') isQuoted = true;
    else if (letter === "{" || letter === "[") depth++;
    else if ((letter === "}" || letter === "]") && --depth === 0) return at;
  }
  throw new Error(`What opens in \`${text.slice(from, from + 40)}\` does not close`);
}

/** The fields of a map in braces, by their name, each as it is written. */
export function fieldsOf(map) {
  const inside = map.trim().slice(1, -1);
  const fields = new Map();
  let at = 0;
  while (inside.slice(at).trim() !== "") {
    const named = /^[\s,]*([\w.-]+):\s*/.exec(inside.slice(at));
    if (named === null) throw new Error(`\`${inside.slice(at).trim().slice(0, 40)}\` is not a field`);
    at += named[0].length;
    const from = at;
    if (inside[at] === "{" || inside[at] === "[") at = closeOf(inside, at) + 1;
    else if (inside[at] === '"') at = inside.indexOf('"', at + 1) + 1;
    else while (at < inside.length && inside[at] !== ",") at++;
    fields.set(named[1], inside.slice(from, at).replace(/\s*\n\s*/g, " ").trim());
  }
  return fields;
}

/** The buttons in `text`, each by its id with its fields, in the order they are. */
function buttonsIn(text) {
  const buttons = new Map();
  for (const item of text.matchAll(/^ *- (?=\{ id: )/gm)) {
    const from = item.index + item[0].length;
    const fields = fieldsOf(text.slice(from, closeOf(text, from) + 1));
    const id = fields.get("id");
    if (buttons.has(id)) throw new Error(`\`${id}\` is twice in the same place`);
    buttons.set(id, fields);
  }
  return buttons;
}

/** What follows the line `name:` of the first level, up to the next one. */
function partOf(source, name) {
  const part = new RegExp(`^${name}:\\n([\\s\\S]*?)(?=^\\w|^#|(?![\\s\\S]))`, "m").exec(source);
  if (part === null) throw new Error(`There is no \`${name}\``);
  return part[1];
}

/** The folders of `source`: the id of each, its lines before its pages and its buttons. */
function foldersOf(source) {
  return partOf(source, "folders")
    .split(/^ {2}- (?=id: )/m)
    .slice(1)
    .map((folder) => {
      const [head, pages] = folder.split(/^ {4}pages:\n/m);
      if (pages === undefined || (pages.match(/^ {6}- id: /gm) ?? []).length !== 1) {
        throw new Error(`\`${folder.slice(0, 20).trim()}\` has to have one page`);
      }
      return { id: /^id: (\w+)/.exec(head)[1], head: head.trimEnd(), buttons: buttonsIn(pages) };
    });
}

const inQuotes = (value) => `"${value}"`;
const braces = (fields) => `{ ${fields.join(", ")} }`;
const styled = (style) => braces(Object.entries(style).map(([token, value]) => `${token}: ${inQuotes(value)}`));
const themed = (value) => (typeof value === "number" ? `${value}` : inQuotes(value));

/** `position`, as `at` says it. */
function placed([row, col, rows = 1, cols = 1]) {
  const spans = [rows > 1 ? [`row_span: ${rows}`] : [], cols > 1 ? [`col_span: ${cols}`] : []].flat();
  return braces([`row: ${row}`, `col: ${col}`, ...spans]);
}

/** The `show` of a button with the looks of its states changed. */
function shown(show, states, id) {
  const fields = fieldsOf(show);
  const list = fields.get("states");
  const faces = [];
  for (let at = list?.indexOf("{") ?? -1; at !== -1; at = list.indexOf("{", at)) {
    const end = closeOf(list, at);
    faces.push(fieldsOf(list.slice(at, end + 1)));
    at = end;
  }
  if (states !== null && states.length !== faces.length) {
    throw new Error(`\`${id}\` has ${faces.length} states, and its sheet ${states.length}`);
  }
  faces.forEach((face, index) => {
    face.delete("image");
    face.delete("style");
    const { image, style } = states?.[index] ?? {};
    if (image !== undefined) face.set("image", inQuotes(image));
    if (style !== undefined) face.set("style", styled(style));
  });
  fields.set("states", `[${faces.map((face) => braces([...face].map(([name, value]) => `${name}: ${value}`))).join(", ")}]`);
  return braces([...fields].map(([name, value]) => `${name}: ${value}`));
}

/** The lines of the button `id`, with its `fields` and the look of `cell`, `indent` in. */
function written(id, fields, cell, indent) {
  const all = new Map(fields);
  const change = (name, value, as) => {
    if (value === null) all.delete(name);
    else if (value !== undefined) all.set(name, as(value));
  };
  change("position", cell.at, placed);
  change("image", cell.image, inQuotes);
  change("style", cell.style, styled);
  change("icon", cell.icon, inQuotes);
  change("sublabel", cell.sublabel, (value) => value);
  change("hide_label", cell.hideLabel === false ? null : cell.hideLabel, String);
  if (cell.look !== undefined) all.set("widget", all.get("widget").replace(/look: \w+/, `look: ${cell.look}`));
  if (cell.states !== undefined) all.set("show", shown(all.get("show"), cell.states, id));
  const first = ["id", "position", "image", "style"].filter((name) => all.has(name));
  const ordered = [...first, ...[...all.keys()].filter((name) => !first.includes(name))];
  const lines = [""];
  for (const name of ordered) {
    const text = `${name}: ${all.get(name)}`;
    const line = lines.at(-1);
    if (name === "style" || (line !== "" && line.length + text.length > WIDE)) lines.push(text);
    else lines[lines.length - 1] = line === "" ? text : `${line}, ${text}`;
  }
  // The names in ten languages take two lines, as in every template here.
  const wrapped = lines.flatMap((line) => (line.length > WIDE ? line.split(/(?<=, )(?=ru: )/).map((half) => half.trimEnd()) : [line]));
  const joined = wrapped.map((line, index) => (index === wrapped.length - 1 || line.endsWith(",") ? line : `${line},`));
  return `${" ".repeat(indent)}- { ${joined.join(`\n${" ".repeat(indent + 4)}`)} }`;
}

/** The buttons of a page as the cells of a sheet say, in their order. `place` names it in what goes wrong. */
function page(place, buttons, cells, { cols, rows }, indent) {
  const without = [...buttons.keys()].filter((id) => !Object.hasOwn(cells, id));
  const unknown = Object.keys(cells).filter((id) => !buttons.has(id));
  if (without.length > 0) throw new Error(`The sheet does not say where ${without.join(", ")} of \`${place}\` goes`);
  if (unknown.length > 0) throw new Error(`\`${place}\` has no ${unknown.join(", ")}`);
  const taken = new Map();
  for (const [id, { at }] of Object.entries(cells)) {
    if (at === undefined) throw new Error(`The sheet does not say where ${id} of \`${place}\` goes`);
    const [row, col, high = 1, wide = 1] = at;
    if (row + high > rows || col + wide > cols) throw new Error(`\`${id}\` is out of \`${place}\``);
    for (let r = row; r < row + high; r++) {
      for (let c = col; c < col + wide; c++) {
        const other = taken.get(`${r},${c}`);
        if (other !== undefined) throw new Error(`\`${other}\` and \`${id}\` of \`${place}\` are both at ${r},${c}`);
        taken.set(`${r},${c}`, id);
      }
    }
  }
  return Object.entries(cells).map(([id, cell]) => written(id, buttons.get(id), cell, indent));
}

/** The sidebar of the sheet: the same buttons in the same order, each with its look. */
function bar(buttons, cells) {
  const unknown = Object.keys(cells).filter((id) => !buttons.has(id));
  if (unknown.length > 0) throw new Error(`The sidebar has no ${unknown.join(", ")}`);
  const without = [...buttons.keys()].filter((id) => !Object.hasOwn(cells, id));
  if (without.length > 0) throw new Error(`The sheet does not say how ${without.join(", ")} of the sidebar looks`);
  return [...buttons].map(([id, fields]) => written(id, fields, cells[id], 4));
}

/** The YAML of the template that has the buttons of `source` and the look of `sheet`. */
export function dress(source, sheet) {
  const folders = foldersOf(source);
  const unknown = Object.keys(sheet.folders).filter((id) => !folders.some((folder) => folder.id === id));
  const without = folders.filter(({ id }) => !Object.hasOwn(sheet.folders, id)).map(({ id }) => id);
  if (unknown.length > 0) throw new Error(`There is no folder ${unknown.join(", ")}`);
  if (without.length > 0) throw new Error(`The sheet does not have the folder ${without.join(", ")}`);
  const field = (name) => new RegExp(`^  ${name}: (.+)$`, "m").exec(partOf(source, "metadata"))[1];
  const lines = [
    ...sheet.header.trim().split("\n").map((line) => `# ${line}`.trimEnd()),
    'schema_version: "1"',
    "metadata:",
    `  name: ${inQuotes(sheet.name)}`,
    `  game: ${field("game")}`,
    `  version: ${inQuotes(sheet.version)}`,
    `  author: ${field("author")}`,
    `grid: { rows: ${sheet.home.rows}, cols: ${sheet.home.cols} }`,
    `panel_background: { image: ${inQuotes(sheet.panelBackground)} }`,
    ...(sheet.effects === undefined ? [] : [`effects: ${braces(Object.entries(sheet.effects).map(([name, value]) => `${name}: ${value}`))}`]),
    "theme:",
    ...Object.entries(sheet.theme).map(([token, value]) => `  ${token}: ${themed(value)}`),
    "pages:",
    "  - id: home",
    "    components:",
    ...page("home", buttonsIn(partOf(source, "pages")), sheet.home.cells, sheet.home, 6),
    "folders:",
    ...folders.flatMap(({ id, head, buttons }) => {
      const { rows, cols, cells } = sheet.folders[id];
      return [
        `  - ${head}`,
        "    pages:",
        "      - id: main",
        `        grid: { rows: ${rows}, cols: ${cols} }`,
        "        components:",
        ...page(id, buttons, cells, { rows, cols }, 10),
      ];
    }),
    "sidebar:",
    "  default_side: right",
    "  components:",
    ...bar(buttonsIn(partOf(source, "sidebar")), sheet.sidebar),
  ];
  return `${lines.join("\n")}\n`;
}
