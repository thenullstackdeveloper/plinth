// @vitest-environment node
import { parseSync } from "vite";
import { expect, test } from "vitest";

/**
 * Rust closes Plinth only with `confirmed`, which says that the user was asked and said yes. Only two files
 * have to know of it: the one that sends it and the one that keeps the question.
 */

const SOURCES = import.meta.glob<string>(["./**/*.{ts,tsx}", "!./**/*.{test,stories}.{ts,tsx}", "!./**/*.d.ts", "!./testing/**"], {
  query: "?raw",
  import: "default",
  eager: true,
});

/** How many times `source` names or writes `confirmed`, out of its comments. */
function marks(file: string, source: string): number {
  const { program, errors } = parseSync(file, source);
  if (errors.length > 0) throw new Error(`${file}: ${errors[0].message}`);
  let found = 0;
  const look = (value: unknown): void => {
    if (Array.isArray(value)) return value.forEach(look);
    if (typeof value !== "object" || value === null) return;
    const { type, name, value: literal } = value as { type?: string; name?: unknown; value?: unknown };
    if ((type === "Identifier" && name === "confirmed") || (type === "Literal" && literal === "confirmed")) found += 1;
    Object.values(value).forEach(look);
  };
  look(program);
  return found;
}

test("the mark that closes Plinth is only in the question and in what sends it", () => {
  const files = Object.entries(SOURCES).filter(([path, source]) => marks(path, source) > 0);
  expect(files.map(([path]) => path).sort()).toEqual(["./adapters/panelApi.ts", "./store/panelStore.ts"]);
});

test("the mark is found wherever it is written, and not in a comment", () => {
  expect(marks("a.ts", "// confirmed\n/* confirmed: true */ const a = 1;")).toBe(0);
  expect(marks("a.ts", "press({ confirmed: true });")).toBe(1);
  expect(marks("a.ts", 'press({ ["confirmed"]: true });')).toBe(1);
  expect(marks("a.tsx", "const a = <A onPress={(confirmed) => b(confirmed)} />;")).toBe(2);
});
