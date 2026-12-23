import { expect, test } from "vitest";

import errorStrip from "./components/ErrorStrip.tsx?raw";
import * as ErrorStripStories from "./components/ErrorStrip.stories";
import pageView from "./components/PageView.tsx?raw";
import * as PanelButtonStories from "./components/PanelButton.stories";
import quitDialog from "./components/QuitDialog.tsx?raw";
import * as QuitDialogStories from "./components/QuitDialog.stories";
import sidebar from "./components/Sidebar.tsx?raw";
import * as SidebarStories from "./components/Sidebar.stories";
import sidebarIndicator from "./components/SidebarIndicator.tsx?raw";
import * as SidebarIndicatorStories from "./components/SidebarIndicator.stories";
import templateErrorCard from "./components/TemplateErrorCard.tsx?raw";
import * as TemplateErrorCardStories from "./components/TemplateErrorCard.stories";

/** The components of «Components», each with its source and its stories. */
const documented = [
  { name: "PanelButton", source: pageView, stories: PanelButtonStories },
  { name: "Sidebar", source: sidebar, stories: SidebarStories },
  { name: "SidebarIndicator", source: sidebarIndicator, stories: SidebarIndicatorStories },
  { name: "QuitDialog", source: quitDialog, stories: QuitDialogStories },
  { name: "TemplateErrorCard", source: templateErrorCard, stories: TemplateErrorCardStories },
  { name: "ErrorStrip", source: errorStrip, stories: ErrorStripStories },
];

/**
 * The members of `export interface <name> { … }` in `source`, each with
 * whether a `/** … *\/` comment stands right before it; `null` when there is
 * no such interface. A member is a line that opens `key:` or `key?:` at the
 * interface's own depth, so the fields of a nested type are not members.
 */
function membersOf(source: string, name: string): { key: string; described: boolean }[] | null {
  const opening = `export interface ${name} {`;
  const start = source.indexOf(opening);
  if (start === -1) return null;
  const lines = source.slice(start + opening.length).split("\n");
  const members: { key: string; described: boolean }[] = [];
  let depth = 0;
  let previous = "";
  for (const line of lines) {
    const trimmed = line.trim();
    if (depth === 0 && trimmed.startsWith("}")) break;
    const member = depth === 0 ? /^(?:readonly\s+)?([A-Za-z_$][\w$]*)\??\s*:/.exec(trimmed) : null;
    if (member) members.push({ key: member[1], described: previous.endsWith("*/") });
    for (const char of trimmed) {
      if ("{([".includes(char)) depth += 1;
      if ("})]".includes(char)) depth -= 1;
    }
    if (trimmed !== "") previous = trimmed;
  }
  return members;
}

/** Whether the JSDoc block that ends right before `index` in `source` opens with `/**`. */
function jsdocBefore(source: string, index: number): boolean {
  const before = source.slice(0, index).trimEnd();
  if (!before.endsWith("*/")) return false;
  const open = before.lastIndexOf("/*");
  return open !== -1 && before.startsWith("/**", open);
}

test("every documented component has a props interface with a description per prop", () => {
  const problems = documented.flatMap(({ name, source }) => {
    const props = `${name}Props`;
    const members = membersOf(source, props);
    if (members === null) return [`${name}: no \`export interface ${props} {\``];
    if (members.length === 0) return [`${name}: \`${props}\` has no props`];
    const found: string[] = [];
    for (const member of members.filter((m) => !m.described)) found.push(`${name}: \`${member.key}\` has no /** */`);
    // The component takes that interface, so the docs read its props from it,
    // and has its own description.
    const signature = new RegExp(`export function ${name}\\((?:props|\\{[^}]*\\}): ${props}\\)`).exec(source);
    if (signature === null) found.push(`${name}: does not take \`${props}\``);
    else if (!jsdocBefore(source, signature.index)) found.push(`${name}: has no /** */`);
    return found;
  });
  expect(problems).toEqual([]);
});

test("every documented component has autodocs", () => {
  const without = documented
    .filter(({ stories }) => !((stories.default as { tags?: string[] }).tags ?? []).includes("autodocs"))
    .map(({ name }) => name);
  expect(without).toEqual([]);
});

/**
 * The props of `export interface <name>Props` in `source` typed by one Rust
 * DTO (`key: ComponentDto;`), with that type's name. Storybook would spell
 * the whole type out in the docs, every field and its comment, in one cell.
 */
function dtoProps(source: string, name: string): { key: string; type: string }[] {
  const opening = `export interface ${name}Props {`;
  const start = source.indexOf(opening);
  if (start === -1) return [];
  const body = source.slice(start + opening.length, source.indexOf("\n}", start));
  return [...body.matchAll(/^\s+([A-Za-z_$][\w$]*)\??:\s*([A-Z]\w*Dto);$/gm)].map(([, key, type]) => ({ key, type }));
}

test("a prop typed by a Rust DTO shows the type's name in the docs, not its fields", () => {
  const props = documented.flatMap(({ name, source, stories }) =>
    dtoProps(source, name).map(({ key, type }) => {
      const argTypes = (stories.default as { argTypes?: Record<string, { table?: { type?: { summary?: string } } }> })
        .argTypes;
      return { prop: `${name}.${key}`, summary: argTypes?.[key]?.table?.type?.summary ?? null, type };
    }),
  );
  expect(props.length).toBeGreaterThan(0);
  expect(props.map(({ prop, summary }) => [prop, summary])).toEqual(props.map(({ prop, type }) => [prop, type]));
});
