import type { ContrastFailure, Look } from "../../adapters/panelApi";
import { contrastSaid } from "../../contrast";
import { isBlank } from "../../look";
import { useNumbers, useTexts } from "../../texts";

export interface LookWarningsProps {
  look: Look;
  /** What reads badly, as Rust measured it. */
  failures: ContrastFailure[];
  /** Whether a picture is behind the sidebar and something of the button cannot be measured for that. */
  overPanelImage?: boolean;
  /** Whether it is of what the button is while it is on, and nobody would tell it from what it is while it is off. */
  sameWhenOn?: boolean;
  /** Whether it is of a button that quits: with nothing else to be seen, the panel says its name. */
  quits?: boolean;
}

/** What can read badly, by how its tokens begin. */
const PARTS = [
  ["name", "color.button.text."],
  ["second", "color.button.secondary.text."],
  ["icon", "color.button.icon."],
  ["border", "color.button.border"],
] as const;

/**
 * What is wrong with how a button looks, which can be saved all the same: that nobody will see when it is on; that nothing is seen on it; what
 * reads badly, in one sentence, each thing once and by its worst; and that over an image, its own or the one behind the
 * sidebar, it is not known. They go one after another, in as few lines as they take.
 */
export function LookWarnings({ look, failures, overPanelImage = false, sameWhenOn = false, quits = false }: LookWarningsProps) {
  const { editor: say } = useTexts();
  const number = useNumbers();
  const bad = PARTS.flatMap(([part, begins]) => {
    const all = failures.filter(({ foreground }) => foreground.startsWith(begins));
    const worst = all.reduce<ContrastFailure | null>((worst, one) => (worst === null || one.ratio < worst.ratio ? one : worst), null);
    if (worst === null) return [];
    return [say.badThings[part](number(contrastSaid(worst.ratio)), number(worst.required))];
  });
  const all = [
    ...(sameWhenOn ? [say.sameWhenOn] : []),
    ...(isBlank(look) && !quits ? [say.blankKey] : []),
    ...(bad.length === 0 ? [] : [say.readsBadly(bad)]),
    ...(look.image === null ? [] : [say.notOverImage]),
    ...(overPanelImage ? [say.overPanelImage] : []),
  ];
  return (
    <div className="look-warnings" role="status">
      {all.join(" ")}
    </div>
  );
}
