import { Fragment } from "react";

import type { ContrastFailure, Look } from "../../adapters/panelApi";
import { isBlank } from "../../look";
import { useNumbers, useTexts } from "../../texts";

export interface LookWarningsProps {
  look: Look;
  /** What reads badly, as Rust measured it. */
  failures: ContrastFailure[];
}

/** What can read badly, by how its tokens begin. */
const PARTS = [
  ["name", "color.button.text."],
  ["second", "color.button.secondary.text."],
  ["icon", "color.button.icon."],
  ["border", "color.button.border"],
] as const;

/**
 * What is wrong with how a button looks, which can be saved all the same: each thing that reads badly once,
 * by its worst; that over an image it is not known; and that nothing is seen on it. They go one after another, in
 * as few lines as they take.
 */
export function LookWarnings({ look, failures }: LookWarningsProps) {
  const { editor: say } = useTexts();
  const number = useNumbers();
  const bad = PARTS.flatMap(([part, begins]) => {
    const all = failures.filter(({ foreground }) => foreground.startsWith(begins));
    const worst = all.reduce<ContrastFailure | null>((worst, one) => (worst === null || one.ratio < worst.ratio ? one : worst), null);
    if (worst === null) return [];
    // Never rounded up: just short would be said as enough.
    const now = Math.floor(worst.ratio * 10 + 1e-9) / 10;
    return [say.readsBadly[part](number(now), number(worst.required))];
  });
  const all = [...(isBlank(look) ? [say.blankKey] : []), ...bad, ...(look.image === null ? [] : [say.notOverImage])];
  return (
    <div className="look-warnings" role="status">
      {all.map((text) => (
        <Fragment key={text}>
          <span className="look-warnings__one">{text}</span>{" "}
        </Fragment>
      ))}
    </div>
  );
}
