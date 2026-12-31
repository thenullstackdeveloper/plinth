import type { KeyboardEvent } from "react";

import type { ThemeSample } from "../../adapters/panelApi";
import { propertyOf } from "../../look";
import { useTexts } from "../../texts";

export interface ThemeChoiceProps {
  /** Every theme, in its order. */
  themes: ThemeSample[];
  /** The one chosen, by its name. */
  chosen: string;
  disabled?: boolean;
  onChoose: (name: string) => void;
}

/** The themes of Plinth, each with a sample of a button on its panel, to choose one. */
export function ThemeChoice({ themes, chosen, disabled, onChoose }: ThemeChoiceProps) {
  const { editor: say } = useTexts();
  const names = themes.map(({ name }) => name);
  // The group is one stop of Tab: the one chosen, and the first if it is none of them.
  const stop = names.includes(chosen) ? chosen : names[0];

  const choose = (name: string) => {
    if (name !== chosen) onChoose(name);
  };
  const press = (event: KeyboardEvent<HTMLElement>, at: number) => {
    if (event.ctrlKey || event.altKey || event.metaKey) return;
    const to: Record<string, number> = {
      ArrowRight: at + 1,
      ArrowDown: at + 1,
      ArrowLeft: at - 1,
      ArrowUp: at - 1,
      Home: 0,
      End: names.length - 1,
    };
    if (!Object.hasOwn(to, event.key)) return;
    event.preventDefault();
    // They go round.
    const next = (to[event.key] + names.length) % names.length;
    event.currentTarget.parentElement?.querySelectorAll<HTMLElement>("[role=radio]")[next]?.focus();
    choose(names[next]);
  };
  return (
    <div className="theme-choice" role="radiogroup" aria-label={say.theme}>
      {themes.map(({ name, vars }, at) => {
        const of = (token: string) => vars[propertyOf(token)];
        return (
          <button
            key={name}
            type="button"
            role="radio"
            className="theme-choice__one"
            aria-checked={name === chosen}
            tabIndex={name === stop ? 0 : -1}
            disabled={disabled}
            onClick={() => choose(name)}
            onKeyDown={(event) => press(event, at)}
          >
            <span className="theme-choice__panel" aria-hidden="true" style={{ backgroundColor: of("color.panel.background") }}>
              <span
                className="theme-choice__key"
                style={{
                  backgroundColor: of("color.button.background.rest"),
                  borderColor: of("color.button.border"),
                  borderWidth: of("size.button.border-width"),
                  borderRadius: of("size.button.radius"),
                  color: of("color.button.text.rest"),
                }}
              >
                {say.sampleLetters}
              </span>
            </span>
            {say.themes[name] ?? name}
          </button>
        );
      })}
    </div>
  );
}
