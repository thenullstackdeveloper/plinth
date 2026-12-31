import type { LooksDto } from "../../adapters/panelApi";
import { propertyOf } from "../../look";
import { useTexts } from "../../texts";

export interface TonePickerProps {
  /** The colours of each tone, by its name. */
  tones: LooksDto["tones"];
  /** The tone there is, or null for none of its own. */
  chosen: string | null;
  /** In a state, the tone of the button, which is what it has without one of its own. */
  ofButton?: string | null;
  onPick: (tone: string | null) => void;
  disabled?: boolean;
}

/** The twelve, in the order of the format. */
const TONES = ["accent", "danger", "warning", "success", "info", "muted", "group-1", "group-2", "group-3", "group-4", "group-5", "group-6"];

/** The twelve tones and none, each by its name, to choose one. */
export function TonePicker({ tones, chosen, ofButton, onPick, disabled }: TonePickerProps) {
  const { editor: say } = useTexts();
  return (
    <div className="tone-picker">
      {[null, ...TONES].map((tone) => {
        const name = tone !== null ? say.tones[tone] : ofButton === undefined ? say.lookOfTemplate : say.likeTheButton;
        const seen = tone ?? ofButton;
        const vars = seen == null ? undefined : tones[seen];
        return (
          <button
            key={tone}
            type="button"
            className="tone-picker__one"
            title={name}
            aria-label={name}
            aria-pressed={tone === chosen}
            disabled={disabled}
            style={{
              backgroundColor: vars?.[propertyOf("color.button.background.rest")],
              borderColor: vars?.[propertyOf("color.button.border")],
            }}
            onClick={() => onPick(tone)}
          >
            {tone === null && "–"}
          </button>
        );
      })}
    </div>
  );
}
