import type { ContrastFailure, Look } from "../../adapters/panelApi";
import { contrastSaid } from "../../contrast";
import { isBlank } from "../../look";
import { useNumbers, useTexts } from "../../texts";

export interface LookWarningsProps {
  look: Look;
  /** What reads badly, as Rust measured it. */
  failures: ContrastFailure[];
  /** Whether there is a picture behind the button, of the panel or of its page. */
  isOverBackground?: boolean;
}

/** What can read badly, by how its tokens begin. */
const PARTS = [
  ["name", "color.button.text."],
  ["second", "color.button.secondary.text."],
  ["icon", "color.button.icon."],
  ["border", "color.button.border"],
] as const;

/**
 * What is wrong with how a button looks, which can be saved all the same: that nothing is seen on it; what
 * reads badly, in one sentence, each thing once and by its worst; and that over an image it is not known. Of what reads
 * badly over a background it says that the picture is not measured. They go one after another, in as few lines as they take.
 */
export function LookWarnings({ look, failures, isOverBackground = false }: LookWarningsProps) {
  const { editor: say } = useTexts();
  const number = useNumbers();
  const bad = PARTS.flatMap(([part, begins]) => {
    const all = failures.filter(({ foreground }) => foreground.startsWith(begins));
    const worst = all.reduce<ContrastFailure | null>((worst, one) => (worst === null || one.ratio < worst.ratio ? one : worst), null);
    if (worst === null) return [];
    return [say.badThings[part](number(contrastSaid(worst.ratio)), number(worst.required))];
  });
  const all = [
    ...(isBlank(look) ? [say.blankKey] : []),
    ...(bad.length === 0 ? [] : [say.readsBadly(bad), ...(isOverBackground ? [say.notOverBackground] : [])]),
    ...(look.image === null ? [] : [say.notOverImage]),
  ];
  return (
    <div className="look-warnings" role="status">
      {all.join(" ")}
    </div>
  );
}
