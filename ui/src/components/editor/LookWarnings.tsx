import type { ContrastFailure, Look } from "../../adapters/panelApi";
import { contrastSaid } from "../../contrast";
import { isBlank } from "../../look";
import { useNumbers, useTexts } from "../../texts";

export interface LookWarningsProps {
  look: Look;
  /** What reads badly, as Rust measured it. */
  failures: ContrastFailure[];
  /** Whether there is a picture behind the button, which is on a page. */
  isOverBackground?: boolean;
  /** Whether a picture is behind the sidebar and something of the button cannot be measured for that. */
  overPanelImage?: boolean;
  /** Whether it is of what the button is while it is on, and nobody would tell it from what it is while it is off. */
  sameWhenOn?: boolean;
  /** Whether it is of a button that quits: with nothing else to be seen, the panel says its name. */
  quits?: boolean;
  /** Whether it is of a button with a widget, whose drawing is always seen. */
  hasWidget?: boolean;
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
 * sidebar, it is not known. Of what reads badly over the background of a page it says that the picture is not measured.
 * They go one after another, in as few lines as they take.
 */
export function LookWarnings({
  look,
  failures,
  isOverBackground = false,
  overPanelImage = false,
  sameWhenOn = false,
  quits = false,
  hasWidget = false,
}: LookWarningsProps) {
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
    ...(isBlank(look) && !quits && !hasWidget ? [say.blankKey] : []),
    ...(bad.length === 0 ? [] : [say.readsBadly(bad), ...(isOverBackground ? [say.notOverBackground] : [])]),
    ...(look.image === null ? [] : [say.notOverImage]),
    ...(overPanelImage ? [say.overPanelImage] : []),
  ];
  return (
    <div className="look-warnings" role="status">
      {all.join(" ")}
    </div>
  );
}
