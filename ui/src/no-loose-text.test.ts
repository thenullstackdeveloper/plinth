// @vitest-environment node
import { parseSync } from "vite";
import { expect, test } from "vitest";

import { KEY_BY_CODE } from "./keyCapture";

/**
 * No text for people is written loose in the interface: they are all in `src/texts/`, where every
 * language has them. This reads the source of the rest and looks for literals written like a text.
 */

const SOURCES = import.meta.glob<string>(["./**/*.{ts,tsx}", "!./**/*.{test,stories}.{ts,tsx}", "!./**/*.d.ts"], {
  query: "?raw",
  import: "default",
  eager: true,
});

/** Literals that nobody reads on a screen: the file, the literal and why. */
const NOT_FOR_PEOPLE: [file: string, text: string, why: string][] = [
  ["components/PageView.tsx", "longPress", "a gesture, as Rust names it"],
  ["components/PageView.tsx", "doubleTap", "a gesture, as Rust names it"],
  ["components/PageView.tsx", "popLayout", "how Motion takes a page away"],
  ["buttonAction.ts", "noLauncher", "a reason, as Rust names it"],
  ["buttonAction.ts", "leadsNowhere", "a reason, as Rust names it"],
  ["components/editor/ButtonCard.tsx", "longPress", "a gesture, as Rust names it"],
  ["components/editor/ButtonCard.tsx", "doubleTap", "a gesture, as Rust names it"],
  ["components/editor/RecordButton.tsx", "altGr", "the name of a text"],
  ["components/editor/UnsavedDialog.tsx", "Tab", "a key, as the browser names it"],
  ["components/library/DeleteDialog.tsx", "Escape", "a key, as the browser names it"],
  ["components/library/DeleteDialog.tsx", "Tab", "a key, as the browser names it"],
  ["components/library/LibraryView.tsx", "noBin", "what came of deleting, as Rust names it"],
  ["components/library/NewTemplateDialog.tsx", "Tab", "a key, as the browser names it"],
  ["components/library/TemplateRow.tsx", "Escape", "a key, as the browser names it"],
  ["components/plugins/SettingRow.tsx", "Enter", "a key, as the browser names it"],
  ["components/plugins/SettingRow.tsx", "Escape", "a key, as the browser names it"],
  ["store/editorStore.ts", "noRoomForFolder", "why a folder is not added, by the name of its text"],
  ["store/editorStore.ts", "noGapForWidget", "why a widget is not added, by the name of its text"],
  ["widgets.ts", "secondText", "what a button loses, by the name of its text"],
  ["widgets.ts", "Go", "a gigabyte in French, as a name of the user says it"],
  ["widgets.ts", "Gt", "a gigabyte in Finnish, as a name of the user says it"],
  ["pointerDrag.ts", "Escape", "a key, as the browser names it"],
  ["components/QuitDialog.tsx", "Escape", "a key, as the browser names it"],
  ["swipe.ts", "nextPage", "a move, as Rust names it"],
  ["swipe.ts", "prevPage", "a move, as Rust names it"],
];

/** Files with nothing anybody reads: the setup of the tests, and why a gesture does not take something, a button does not go somewhere or a page stays, by its text. */
const NOTHING_FOR_PEOPLE = ["test-setup.ts", "editorRules.ts", "buttonPlaces.ts", "pagePlaces.ts"];

/** Whether `text`, of `file`, is what the browser calls a key, or the start of it. */
const isKeyCode = (file: string, text: string): boolean =>
  file === "keyCapture.ts" &&
  (Object.hasOwn(KEY_BY_CODE, text) || ["Key", "Digit", "Numpad", "AltGraph"].includes(text));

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
  .filter(({ file }) => !/^(texts|testing|docs)\//.test(file) && !NOTHING_FOR_PEOPLE.includes(file))
  .flatMap(({ file, source }) => looseTexts(file, source).filter((text) => !isKeyCode(file, text)).map((text) => ({ file, text })));

test("every text for people is in src/texts/", () => {
  const loose = LOOSE.filter(({ file, text }) => !NOT_FOR_PEOPLE.some(([f, t]) => f === file && t === text));
  expect(loose).toEqual([]);
});

test("nothing is listed that is no longer there", () => {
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
