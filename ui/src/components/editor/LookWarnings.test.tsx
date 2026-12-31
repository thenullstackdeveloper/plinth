import { render } from "@testing-library/react";
import { expect, test } from "vitest";

import type { ContrastFailure } from "../../adapters/panelApi";
import { NO_LOOK } from "../../look";
import { saidBadly, sentencesIn } from "../../testing/readsBadly";
import { CATALOGUES, TextsProvider } from "../../texts";
import type { UiLanguage } from "../../texts/languages";
import { LookWarnings } from "./LookWarnings";

const failure = (foreground: string, ratio: number, required: number): ContrastFailure => ({
  component: null,
  tone: null,
  foreground: `color.button.${foreground}`,
  background: "color.button.background.rest",
  ratio,
  required,
});
const FOUR = [failure("text.rest", 1.23, 4.5), failure("secondary.text.rest", 1.47, 4.5), failure("icon.rest", 2.61, 3), failure("border", 2.99, 3)];
const FIGURES = ["1.2", "1.4", "2.6", "2.9"];

/** Every choice of some of the four, by their places. */
const SOME = Array.from({ length: 15 }, (_, one) => [0, 1, 2, 3].filter((at) => ((one + 1) >> at) & 1));

function said(language: UiLanguage, failures: ContrastFailure[]): string {
  const { container, unmount } = render(
    <TextsProvider language={language}>
      <LookWarnings look={NO_LOOK} failures={failures} />
    </TextsProvider>,
  );
  const text = container.textContent ?? "";
  unmount();
  return text.trim();
}

test.each(Object.keys(CATALOGUES) as UiLanguage[])("what reads badly is one sentence in %s, with the contrast of each thing", (language) => {
  const all = SOME.map((some) => {
    const text = said(language, some.map((at) => FOUR[at]));
    const why = `${some.join()}: ${text}`;
    expect(sentencesIn(text), why).toBe(1);
    const figures = (text.match(/\d+(?:[.,]\d+)?/g) ?? []).map((one) => one.replace(",", "."));
    // Each has its own, and what they take can be said once for several.
    expect(figures.filter((one) => FIGURES.includes(one)), why).toEqual(some.map((at) => FIGURES[at]));
    // There may be other numbers: the second text is the `2 つ目` in Japanese.
    const takes = new Set(some.map((at) => String(FOUR[at].required)));
    expect(new Set(figures.filter((one) => ["3", "4.5"].includes(one))), why).toEqual(takes);
    return text;
  });
  expect(new Set(all).size, "each choice of things is said in its own way").toBe(all.length);
});

test("in English each thing goes with its own figures", () => {
  const names = ["name", "second text", "icon", "border"];
  for (const some of SOME) {
    const text = said("en", some.map((at) => FOUR[at]));
    expect(saidBadly(text), text).toEqual(some.map((at) => [names[at], Number(FIGURES[at]), FOUR[at].required]));
  }
});

test("that on will not be noticed is said first, and with the rest", () => {
  const image = { ...NO_LOOK, image: { kind: "new", id: 7 } as const, hideLabel: true };
  const text = (sameWhenOn: boolean | undefined, failures: ContrastFailure[] = []) => {
    const { container, unmount } = render(
      <TextsProvider language="en">
        <LookWarnings look={image} failures={failures} sameWhenOn={sameWhenOn} />
      </TextsProvider>,
    );
    const said = container.textContent ?? "";
    unmount();
    return said;
  };
  const same = "On looks the same as off, so nobody will see when it is on. Change its image or its icon.";
  expect(text(true)).toContain(same);
  expect(text(true, [FOUR[3]])).toContain(same);
  expect(text(true, [FOUR[3]]), "and the others are said too").toMatch(/border/);
  expect(text(false)).not.toContain(same);
  expect(text(undefined)).not.toContain(same);
});
