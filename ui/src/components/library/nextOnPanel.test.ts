import { expect, test } from "vitest";

import type { TemplateChoice, TemplateList } from "../../adapters/panelApi";
import { named } from "../../testing/templates";
import { nextOnPanel } from "./DeleteDialog";

const DESKTOP = named("builtin:desktop/", "Night Shift");
const problem = { message: "It does not fit.", original: null };
const of = (key: string, label: string, ...applications: string[]): TemplateChoice => ({ ...named(key, label), applications });

/** `raid/` on the panel, in the game, and `mist/` the one the user chose. */
const list = (more: Partial<TemplateList>): TemplateList => ({
  active: named("raid/", "Raid"),
  app: "The game",
  waiting: named("mist/", "Mist"),
  locked: false,
  panelOff: false,
  question: null,
  builtin: [DESKTOP],
  user: [named("mist/", "Mist"), of("raid/", "Raid", "The game"), of("fog/", "Fog", "The chat")],
  embedded: "Built in",
  ...more,
});

test("that of an application gives way to the one the user chose", () => {
  expect(nextOnPanel("raid/", list({}))).toBe("Mist");
  expect(nextOnPanel("raid/", list({ waiting: null }))).toBe("Night Shift");
});

test("one put there by hand gives way to that of the application", () => {
  const user = [named("mist/", "Mist"), named("raid/", "Raid"), of("fog/", "Fog", "The game")];
  expect(nextOnPanel("raid/", list({ user }))).toBe("Fog");
  expect(nextOnPanel("raid/", list({ user: [user[0], user[1], { ...user[2], problem }] }))).toBe("Mist");
});

test("the one the user chose gives way to Night Shift, and so does one that cannot be there", () => {
  expect(nextOnPanel("raid/", list({ app: null, waiting: null }))).toBe("Night Shift");
  const user = [{ ...named("mist/", "Mist"), problem }, of("raid/", "Raid", "The game")];
  expect(nextOnPanel("raid/", list({ user }))).toBe("Night Shift");
  expect(nextOnPanel("raid/", list({ user, builtin: [] }))).toBe("Built in");
});

test("with two applications called the same nobody knows", () => {
  const user = [of("mist/", "Mist", "The game"), of("raid/", "Raid", "The game")];
  expect(nextOnPanel("raid/", list({ user }))).toBeNull();
});

test("with the panel off that of the application waits, and the one the user chose comes", () => {
  const byHand = [named("mist/", "Mist"), named("raid/", "Raid"), of("fog/", "Fog", "The game")];
  expect(nextOnPanel("raid/", list({ user: byHand, panelOff: true }))).toBe("Mist");
  expect(nextOnPanel("raid/", list({ user: byHand, waiting: null, panelOff: true }))).toBe("Night Shift");
  // Nor does it matter that two applications are called the same.
  const twice = [of("mist/", "Mist", "The game"), of("raid/", "Raid", "The game")];
  expect(nextOnPanel("raid/", list({ user: twice, panelOff: true }))).toBe("Mist");
});
