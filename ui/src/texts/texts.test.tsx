import { cleanup, render, screen } from "@testing-library/react";
import type { ReactNode } from "react";
import { describe, expect, test } from "vitest";

import { QuitDialog } from "../components/QuitDialog";
import { cases, sameAsEnglish, sameInSeveral } from "./cases";
import { CATALOGUES, languageOf, plural, TextsProvider } from "./index";
import { LANGUAGES, type UiLanguage } from "./languages";

/** The texts and the functions of `catalogue`, each by its path: `settings.fits`. */
function leavesOf(catalogue: object, under = ""): Map<string, unknown> {
  const leaves = new Map<string, unknown>();
  for (const [key, value] of Object.entries(catalogue)) {
    if (typeof value === "object" && value !== null) {
      for (const [path, leaf] of leavesOf(value, `${under}${key}.`)) leaves.set(path, leaf);
    } else leaves.set(`${under}${key}`, value);
  }
  return leaves;
}

/** What `said` reads on screen, a text or what JSX draws: a text is as it is, and there are thousands. */
function drawn(said: unknown): string {
  if (typeof said === "string") return said;
  const { container } = render(<>{said as ReactNode}</>);
  const text = container.textContent;
  cleanup();
  return text;
}

/** The arguments of a call that have to come out in the text. */
const marksOf = (args: unknown[]): string[] =>
  args.filter((arg) => typeof arg === "number" || (typeof arg === "string" && /^‹.+›$/.test(arg))).map(String);

/** What is wrong in `catalogue`, a line each: nothing when it says all that `english` does. */
function problemsOf(
  catalogue: object,
  english: object,
  calls: Record<string, unknown[][]>,
  same: string[] | "is English",
): string[] {
  const [leaves, original] = [leavesOf(catalogue), leavesOf(english)];
  const problems: string[] = [];
  for (const path of original.keys()) if (!leaves.has(path)) problems.push(`${path}: is missing`);
  for (const [path, leaf] of leaves) {
    if (!original.has(path)) {
      problems.push(`${path}: is not in English`);
      continue;
    }
    const isFunction = typeof leaf === "function";
    if (isFunction !== (typeof original.get(path) === "function")) {
      problems.push(`${path}: is not of the same kind`);
      continue;
    }
    const tried = isFunction ? (calls[path] ?? []) : [[]];
    if (tried.length === 0) problems.push(`${path}: has no cases`);
    let differs = false;
    for (const args of tried) {
      const said = (from: Map<string, unknown>) => {
        const text = from.get(path);
        return drawn(typeof text === "function" ? text(...args) : text);
      };
      const text = said(leaves);
      const call = `${path}(${args.map(String).join(", ")})`;
      if (text.trim() === "") problems.push(`${call}: is empty`);
      for (const mark of marksOf(args)) if (!text.includes(mark)) problems.push(`${call}: does not say ${mark}`);
      if (same !== "is English" && text !== said(original)) differs = true;
    }
    if (same === "is English" || tried.length === 0) continue;
    if (!differs && !same.includes(path)) problems.push(`${path}: is as in English`);
    if (differs && same.includes(path)) problems.push(`${path}: is listed as in English, and is not`);
  }
  if (same === "is English") {
    for (const path of Object.keys(calls)) {
      if (typeof original.get(path) !== "function") problems.push(`${path}: has cases, and is no function`);
    }
  } else {
    for (const path of same) if (!original.has(path)) problems.push(`${path}: is listed as in English, and is not there`);
  }
  return problems;
}

/** The texts that several of `catalogues` say in the same way and `english` does not: their languages, and their path. */
function repeatedIn(catalogues: [string, object][], english: object, calls: Record<string, unknown[][]>): string[] {
  const original = leavesOf(english);
  const all = catalogues.map(([tag, catalogue]) => [tag, leavesOf(catalogue)] as const);
  const found = new Set<string>();
  for (const [path, first] of original) {
    for (const args of typeof first === "function" ? (calls[path] ?? []) : [[]]) {
      const said = (leaf: unknown) => drawn(typeof leaf === "function" ? leaf(...args) : leaf);
      const by = new Map<string, string[]>();
      for (const [tag, leaves] of all) {
        const text = said(leaves.get(path));
        by.set(text, [...(by.get(text) ?? []), tag]);
      }
      by.delete(said(first));
      for (const tags of by.values()) if (tags.length > 1) found.add(`${tags.join(",")} ${path}`);
    }
  }
  return [...found].sort();
}

/** Each call of a function that says the same as in English, though the function is not listed as one that does. */
function callsInEnglish(catalogue: object, english: object, calls: Record<string, unknown[][]>, same: string[]): string[] {
  const [leaves, original] = [leavesOf(catalogue), leavesOf(english)];
  return Object.entries(calls).flatMap(([path, tried]) => {
    const [here, there] = [leaves.get(path), original.get(path)];
    if (same.includes(path) || typeof here !== "function" || typeof there !== "function") return [];
    return tried.filter((args) => drawn(here(...args)) === drawn(there(...args))).map((args) => `${path}(${args.join(", ")})`);
  });
}

describe("the catalogues", () => {
  const tags = Object.keys(CATALOGUES) as UiLanguage[];

  test.each(tags)("%s says everything", (tag) => {
    const same = tag === "en" ? "is English" : (sameAsEnglish[tag] ?? []);
    expect(problemsOf(CATALOGUES[tag]!, CATALOGUES.en, cases, same)).toEqual([]);
  });

  test("no text is copied from one language to another", () => {
    const listed = Object.entries(sameInSeveral).flatMap(([languages, paths]) => paths.map((path) => `${languages} ${path}`));
    const others = tags.filter((tag) => tag !== "en").map((tag): [string, object] => [tag, CATALOGUES[tag]!]);
    expect(repeatedIn(others, CATALOGUES.en, cases)).toEqual(listed.sort());
  });

  // A count has several forms, and one of them can be left as it was.
  test.each(tags.filter((tag) => tag !== "en"))("%s leaves no form of a text in English", (tag) => {
    expect(callsInEnglish(CATALOGUES[tag]!, CATALOGUES.en, cases, sameAsEnglish[tag] ?? [])).toEqual([]);
  });

  test("Spanish has one", () => {
    expect(tags).toContain("es");
  });

  const ENGLISH = { quit: "Quit", ok: "OK", fits: (n: number) => `Up to ${n}`, zone: { ask: (name: string) => <b>Close {name}?</b> } };
  const SPANISH = { quit: "Salir", ok: "OK", fits: (n: number) => `Hasta ${n}`, zone: { ask: (name: string) => <b>¿Cerrar {name}?</b> } };
  const CALLS = { fits: [[1], [7]], "zone.ask": [["‹name›"]] };

  test.each<[string, object, Record<string, unknown[][]>, string[], string[]]>([
    ["nothing", {}, {}, ["ok"], []],
    ["a text that is as in English", {}, {}, [], ["ok: is as in English"]],
    ["one that is listed and is not", {}, {}, ["ok", "quit"], ["quit: is listed as in English, and is not"]],
    ["one that is listed and is not there", {}, {}, ["ok", "gone"], ["gone: is listed as in English, and is not there"]],
    ["an empty text", { quit: " " }, {}, ["ok"], ["quit(): is empty"]],
    ["one too many", { more: "Más" }, {}, ["ok"], ["more: is not in English"]],
    ["a zone without its text", { zone: {} }, {}, ["ok"], ["zone.ask: is missing"]],
    ["a text in place of a function", { fits: "Hasta" }, {}, ["ok"], ["fits: is not of the same kind"]],
    ["a value that is not said", { fits: () => "Hasta uno" }, {}, ["ok"], ["fits(1): does not say 1", "fits(7): does not say 7"]],
    ["a name that is not drawn", { zone: { ask: () => <b>¿Cerrar?</b> } }, {}, ["ok"], ["zone.ask(‹name›): does not say ‹name›"]],
    ["a function with no cases", {}, { fits: [] }, ["ok"], ["fits: has no cases"]],
  ])("what is wrong is told: %s", (_, change, calls, same, expected) => {
    expect(problemsOf({ ...SPANISH, ...change }, ENGLISH, { ...CALLS, ...calls }, same)).toEqual(expected);
  });

  test("what is the same in two languages, or in one of its forms, is told", () => {
    const PORTUGUESE = { quit: "Sair", ok: "OK", fits: (n: number) => `Até ${n}`, zone: { ask: (name: string) => <b>Fechar {name}?</b> } };
    const told = (change: object) => repeatedIn([["es", SPANISH], ["pt-BR", { ...PORTUGUESE, ...change }]], ENGLISH, CALLS);
    expect(told({})).toEqual([]);
    expect(told({ quit: "Salir", fits: (n: number) => (n === 1 ? "Até 1" : `Hasta ${n}`) })).toEqual(["es,pt-BR fits", "es,pt-BR quit"]);
    const halfway = { ...SPANISH, fits: (n: number) => (n === 1 ? "Hasta 1" : `Up to ${n}`) };
    expect(callsInEnglish(halfway, ENGLISH, CALLS, ["ok"])).toEqual(["fits(7)"]);
    expect(callsInEnglish(SPANISH, ENGLISH, CALLS, ["ok"])).toEqual([]);
  });

  test("a case for what is not a function is told", () => {
    expect(problemsOf(ENGLISH, ENGLISH, { ...CALLS, quit: [[1]] }, "is English")).toEqual([
      "quit: has cases, and is no function",
    ]);
  });
});

test("the ten languages are in their order, each by its own name", () => {
  expect(LANGUAGES).toEqual([
    { tag: "en", name: "English" },
    { tag: "es", name: "Español" },
    { tag: "pt-BR", name: "Português (Brasil)" },
    { tag: "fr", name: "Français" },
    { tag: "de", name: "Deutsch" },
    { tag: "pl", name: "Polski" },
    { tag: "ru", name: "Русский" },
    { tag: "zh-Hans", name: "简体中文" },
    { tag: "ja", name: "日本語" },
    { tag: "ko", name: "한국어" },
  ]);
});

test.each([
  ["?lang=es", "es"],
  ["?lang=en", "en"],
  ["?a=1&lang=es", "es"],
  ["", "en"],
  ["?lang=", "en"],
  ["?lang=tlh", "en"],
  ["?language=es", "en"],
])("the language of the page %j is %s", (search, language) => {
  expect(languageOf(search)).toBe(language);
});

test.each<[UiLanguage, Record<number, string>]>([
  ["en", { 0: "other", 1: "one", 2: "other", 21: "other" }],
  ["fr", { 0: "one", 1: "one", 2: "other" }],
  ["pl", { 1: "one", 3: "few", 5: "many", 22: "few" }],
  ["ru", { 1: "one", 3: "few", 5: "many", 21: "one" }],
  ["ja", { 1: "other", 2: "other" }],
])("a count takes its form in %s", (language, expected) => {
  const forms = { one: "one", few: "few", many: "many", other: "other" };
  const taken = Object.keys(expected).map((n) => [n, plural(language, Number(n), forms)]);
  expect(Object.fromEntries(taken)).toEqual(expected);
});

test("a form that is not written is the one for the rest", () => {
  expect(plural("es", 1, { one: "tecla", other: "teclas" })).toBe("tecla");
  // `many` in Spanish.
  expect(plural("es", 1_000_000, { one: "tecla", other: "teclas" })).toBe("teclas");
});

describe("what is drawn", () => {
  const dialog = <QuitDialog onConfirm={() => {}} onCancel={() => {}} />;

  /** The dialog is `title`, with its two buttons, and nothing in it says any of `not`. */
  function expectDialog(title: string, buttons: string[], not: RegExp) {
    const drawnDialog = screen.getByRole("alertdialog", { name: title });
    expect(screen.getAllByRole("button").map((button) => button.textContent)).toEqual(buttons);
    expect(drawnDialog.textContent).not.toMatch(not);
  }

  test("is in English without a provider", () => {
    render(dialog);
    expectDialog("Quit Plinth?", ["Cancel", "Quit"], /Salir/);
  });

  test("is in the language of its provider, and changes with it", () => {
    const { rerender } = render(<TextsProvider language="es">{dialog}</TextsProvider>);
    expectDialog("¿Salir de Plinth?", ["Cancelar", "Salir"], /Quit|Cancel\b|panel closes/);
    rerender(<TextsProvider language="en">{dialog}</TextsProvider>);
    expectDialog("Quit Plinth?", ["Cancel", "Quit"], /Salir/);
  });
});

describe("what is said of a button of the sidebar and of the one that quits", () => {
  const tags = Object.keys(CATALOGUES) as UiLanguage[];
  /** The text `key` of the editor in `tag`, nothing if there is none. */
  const editor = (tag: UiLanguage, key: string): unknown => (CATALOGUES[tag].editor as unknown as Record<string, unknown>)[key];

  test("in English and in Spanish it is as it was agreed", () => {
    expect([editor("en", "onlyInPages"), editor("es", "onlyInPages")]).toEqual([
      "In the sidebar the size cannot be changed: its buttons share the height.",
      "En la barra lateral no se cambia el tamaño: los botones se reparten el alto.",
    ]);
    expect([editor("en", "overPanelImage"), editor("es", "overPanelImage")]).toEqual([
      "There is an image behind the sidebar: Plinth cannot measure whether the button stands out on it.",
      "Detrás de la barra hay una imagen: Plinth no puede medir si el botón se verá bien sobre ella.",
    ]);
  });

  test("each language says it in its own way", () => {
    for (const key of ["onlyInPages", "overPanelImage"]) {
      const said = tags.map((tag) => editor(tag, key));
      expect(said.filter((text) => typeof text !== "string" || text === ""), key).toEqual([]);
      expect(new Set(said).size, key).toBe(tags.length);
    }
    // The name of Plinth is the same in all of them.
    for (const tag of tags) expect(editor(tag, "overPanelImage"), tag).toContain("Plinth");
  });

  test.each(tags)("nobody says any more in %s that the one that quits looks always the same", (tag) => {
    expect(["quitLook", "quitSame", "quitSize"].filter((key) => editor(tag, key) !== undefined)).toEqual([]);
  });

  test("what a state goes back to is not said as if it were taken from the button", () => {
    const said = String(editor("en", "lookOfState"));
    expect(said).not.toContain("What you remove is the button");
    // It says what of it: it was cut to a line while the window was taken for one that does not grow.
    for (const each of ["size", "name", "icon", "image", "tone"]) expect(said).toContain(each);
  });

  // The verb, as the rest of its buttons: it was a noun for the icon and the image to fit in a row, and each has its own now.
  test("in Russian to choose is said in one form", () => {
    expect([editor("ru", "chooseIt"), editor("ru", "chooseFile")]).toEqual(["Выбрать…", "Выбрать файл…"]);
  });
});

describe("what is said of the lock and of the mouse button while they are on", () => {
  const tags = Object.keys(CATALOGUES) as UiLanguage[];
  const editor = (tag: UiLanguage, key: string): unknown => (CATALOGUES[tag].editor as unknown as Record<string, unknown>)[key];
  const AGREED = {
    alwaysDoes: [
      "On or off, this button does the same: its keys cannot be changed here.",
      "Encendido o apagado, este botón hace lo mismo: aquí no se cambian las teclas.",
    ],
    onNotPressed: [
      "While it is on, its background does not change when it is touched.",
      "Mientras está encendido, el fondo no cambia al tocarlo.",
    ],
    sameWhenOn: [
      "On looks the same as off, so nobody will see when it is on. Change its image or its icon.",
      "Encendido se ve igual que apagado: no se notará cuándo está encendido. Cambia su imagen o su icono.",
    ],
    restAsOff: ["The rest looks as in “Off”.", "Lo demás se ve como en «Apagado»."],
    losesOn: ["Its look when on is gone. You can undo it.", "Se ha quitado su aspecto de encendido. Puedes deshacerlo."],
  };

  test.each(Object.entries(AGREED))("%s is as it was agreed in English and in Spanish", (key, agreed) => {
    expect([editor("en", key), editor("es", key)]).toEqual(agreed);
  });

  test("each language says it in its own way", () => {
    for (const key of Object.keys(AGREED)) {
      const said = tags.map((tag) => editor(tag, key));
      expect(said.filter((text) => typeof text !== "string" || text.trim() === ""), key).toEqual([]);
      expect(new Set(said).size, key).toBe(tags.length);
    }
  });

  test("the state the rest is as is called as over the tabs", () => {
    for (const tag of tags) {
      const { stateOff } = CATALOGUES[tag].editor;
      expect(String(editor(tag, "restAsOff")).toLowerCase(), tag).toContain(stateOff.toLowerCase());
    }
  });
});
