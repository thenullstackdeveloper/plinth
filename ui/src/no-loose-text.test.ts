// @vitest-environment node
import { parseSync } from "vite";
import { expect, test } from "vitest";

/**
 * No text for people is written loose in the interface: they are all in `src/texts/`, where every
 * language has them. This reads the source of the rest and looks for literals written like a text.
 */

const SOURCES = import.meta.glob<string>(["./**/*.{ts,tsx}", "!./**/*.{test,stories}.{ts,tsx}", "!./**/*.d.ts"], {
  query: "?raw",
  import: "default",
  eager: true,
});

/** Files whose texts are still to be moved to `src/texts/`. */
const TO_TRANSLATE: string[] = [
  "actionError.ts",
  "components/ApplicationsView.tsx",
  "components/DisplayMap.tsx",
  "components/ImportView.tsx",
  "components/PageView.tsx",
  "components/SettingsMenu.tsx",
  "components/SettingsView.tsx",
  "components/Sidebar.tsx",
  "components/SidebarIndicator.tsx",
  "components/SwitchDialog.tsx",
  "components/TemplateErrorCard.tsx",
  "components/TemplatePicker.tsx",
];

/** Literals that nobody reads on a screen: the file, the literal and why. */
const NOT_FOR_PEOPLE: [file: string, text: string, why: string][] = [
  ["components/PageView.tsx", "longPress", "a gesture, as Rust names it"],
  ["components/PageView.tsx", "doubleTap", "a gesture, as Rust names it"],
  ["components/PageView.tsx", "popLayout", "how Motion takes a page away"],
  ["swipe.ts", "nextPage", "a move, as Rust names it"],
  ["swipe.ts", "prevPage", "a move, as Rust names it"],
];

/** Written like a text for people: a word that starts with a capital letter, or two words. */
const LIKE_A_TEXT = /[A-Z][a-z]|[a-z] [a-z]/;

type Node = { type: string } & Record<string, unknown>;

const isNode = (value: unknown): value is Node =>
  typeof value === "object" && value !== null && typeof (value as Node).type === "string";

/** Whether nothing under `node` is for people: an import, a type, or the classes of an element. */
function isApart(node: Node): boolean {
  if (/^(Import|ExportAll)|^TS(TypeAnnotation|TypeAlias|Interface|TypeParameterInst|LiteralType)/.test(node.type)) return true;
  if (node.type !== "JSXAttribute") return false;
  return (node.name as Node).name === "className";
}

/** The literals and the pieces of template of `source` that are written like a text. */
function looseTexts(file: string, source: string): string[] {
  const { program, errors } = parseSync(file, source);
  if (errors.length > 0) throw new Error(`${file}: ${errors[0].message}`);
  const found: string[] = [];
  const add = (text: unknown) => {
    // What JSX breaks in lines is one text.
    const said = typeof text === "string" ? text.trim().replace(/\s+/g, " ") : "";
    if (LIKE_A_TEXT.test(said)) found.push(said);
  };
  const look = (value: unknown): void => {
    if (Array.isArray(value)) return value.forEach(look);
    if (!isNode(value) || isApart(value)) return;
    if (value.type === "Literal" || value.type === "JSXText") return add(value.value);
    if (value.type === "TemplateElement") return add((value.value as { cooked: string }).cooked);
    Object.values(value).forEach(look);
  };
  look(program);
  return found;
}

/** Every loose text of the interface, with its file, by its path in `src/`. */
const LOOSE: { file: string; text: string }[] = Object.entries(SOURCES)
  .map(([path, source]) => ({ file: path.replace("./", ""), source }))
  .filter(({ file }) => !/^(texts|testing|docs)\//.test(file) && file !== "test-setup.ts")
  .flatMap(({ file, source }) => looseTexts(file, source).map((text) => ({ file, text })));

test("every text for people is in src/texts/", () => {
  const loose = LOOSE.filter(
    ({ file, text }) => !TO_TRANSLATE.includes(file) && !NOT_FOR_PEOPLE.some(([f, t]) => f === file && t === text),
  );
  expect(loose).toEqual([]);
});

test("nothing is listed that is no longer there", () => {
  expect(TO_TRANSLATE.filter((file) => !LOOSE.some((loose) => loose.file === file))).toEqual([]);
  expect(NOT_FOR_PEOPLE.filter(([file, text]) => !LOOSE.some((one) => one.file === file && one.text === text))).toEqual([]);
});

test("a loose text is found wherever it is written", () => {
  const source = `
    import { a } from "./Some File";
    export * from "./Another One";
    type Key = "Enter" | "Escape";
    // A Comment with "Quotes in it".
    const quit: string = "Quit";
    const line = (n: number) => \`\${n} rows fit \${n}\`;
    const ids = ["panel-changed", "quit", "WM_CLOSE", \`a-\${quit}\`];
    export const view = (
      <p className="Not This one" aria-label="Close">
        The panel closes
        and stops {"Sending keys"}
      </p>
    );
  `;
  expect(looseTexts("sample.tsx", source)).toEqual([
    "Quit",
    "rows fit",
    "Close",
    "The panel closes and stops",
    "Sending keys",
  ]);
});
