import { type KeyboardEvent, type PointerEvent, type RefObject, useEffect, useEffectEvent, useId, useRef, useState } from "react";

import type { PluginSetting, PluginValue } from "../../adapters/panelApi";
import { useLanguage, useTexts } from "../../texts";

/** How long a button is down before it goes on by itself, and how often it does then, in milliseconds. */
const WAIT_MS = 400;
const AGAIN_MS = 70;

/** What a row shows and asks for. */
interface SettingRowProps {
  setting: PluginSetting;
  /** The least and the most it can be now: what its card says, and the number it cannot cross. */
  limits: { min: number; max: number };
  /**
   * The user gives it `value`, or takes theirs away with `null`. Without `keep` a button is held down, so it is only to be seen on
   * the panel: the last one comes again with it.
   */
  onChange: (value: PluginValue | null, keep: boolean) => void;
}

/** A percentage in the language of now: all that there is to read of it, and the sign as it goes after a number. */
function usePercent(): { said: (n: number) => string; sign: string } {
  const language = useLanguage();
  const format = new Intl.NumberFormat(language, { style: "percent" });
  const parts = format.formatToParts(0.5);
  const after = parts.slice(parts.findIndex(({ type }) => type === "integer") + 1);
  return { said: (n) => format.format(n / 100), sign: after.map(({ value }) => value).join("") };
}

/**
 * A number with a button at each side, which go on while they are held down, with the mouse, a finger or the keyboard. It is
 * written too, and sent once it is whole: with Enter, or by leaving it. What it cannot be is the nearest it can.
 * Every number of the plugins is a percentage.
 */
function NumberField(props: SettingRowProps & { value: number; says: string; field: RefObject<HTMLInputElement | null> }) {
  const { value, limits, onChange, setting } = props;
  const { plugins: texts } = useTexts();
  const percent = usePercent();
  /** What is being written, `null` while nothing is. */
  const [draft, setDraft] = useState<string | null>(null);
  const written = useRef<string | null>(null);
  /** The number there is as the button goes on: what is drawn comes after it. */
  const now = useRef(value);
  /** What is down, and whether it has changed anything. */
  const hold = useRef<{ on: Element; timer: ReturnType<typeof setTimeout> | undefined; isChanged: boolean } | null>(null);
  useEffect(() => {
    if (hold.current === null) now.current = value;
  }, [value]);

  const within = (n: number) => Math.min(Math.max(n, limits.min), limits.max);
  const write = (text: string | null) => {
    written.current = text;
    setDraft(text);
  };
  /** The number that was being written, which is not any more; `null` if it is none. */
  const takeWritten = () => {
    const text = written.current?.trim() ?? "";
    write(null);
    return /^\d+$/.test(text) ? within(Number(text)) : null;
  };
  const step = (by: number) => {
    const next = within(now.current + by);
    if (next === now.current || hold.current === null) return;
    now.current = next;
    hold.current.isChanged = true;
    onChange(next, false);
  };
  const start = (on: Element, by: number) => {
    end();
    now.current = takeWritten() ?? value;
    hold.current = { on, timer: undefined, isChanged: now.current !== value };
    step(by);
  };
  /** It goes on until `end`. */
  const goOn = (by: number, wait = WAIT_MS) => {
    if (hold.current === null) return;
    hold.current.timer = setTimeout(() => {
      step(by);
      goOn(by, AGAIN_MS);
    }, wait);
  };
  const end = () => {
    const held = hold.current;
    hold.current = null;
    if (held === null) return;
    clearTimeout(held.timer);
    if (held.isChanged) onChange(now.current, true);
  };
  // Gone with a button down, as with the keyboard: what was seen is kept.
  const leave = useEffectEvent(end);
  useEffect(() => () => leave(), []);

  /** What is down goes up with the focus. */
  const endOn = (on: Element) => {
    if (hold.current?.on === on) end();
  };
  const send = () => {
    const next = takeWritten();
    if (next === null || next === value) return;
    now.current = next;
    onChange(next, true);
  };

  /** What both have: `by` is how much each one changes it. */
  const buttonFor = (by: 1 | -1) => ({
    type: "button" as const,
    className: "settings-window__button",
    // It keeps the focus where there is no more, so it is not `disabled`.
    "aria-disabled": within(value + by) === value || undefined,
    onPointerDown: (event: PointerEvent<HTMLButtonElement>) => {
      if (event.button !== 0) return;
      // Let go anywhere, this one knows.
      event.currentTarget.setPointerCapture(event.pointerId);
      start(event.currentTarget, by);
      goOn(by);
    },
    onPointerUp: end,
    onPointerCancel: end,
    onLostPointerCapture: end,
    onContextMenu: (event: React.MouseEvent) => event.preventDefault(),
    // The keyboard repeats it: each one is one more.
    onKeyDown: (event: KeyboardEvent) => {
      if (event.key !== "Enter" && event.key !== " ") return;
      event.preventDefault();
      if (event.repeat && hold.current !== null) step(by);
      else start(event.currentTarget, by);
    },
    onKeyUp: (event: KeyboardEvent) => {
      if (event.key !== "Enter" && event.key !== " ") return;
      event.preventDefault();
      end();
    },
    onBlur: (event: React.FocusEvent) => endOn(event.currentTarget),
    // Of who presses without a mouse nor a keyboard, as a screen reader does.
    onClick: (event: React.MouseEvent) => {
      if (event.detail !== 0) return;
      start(event.currentTarget, by);
      end();
    },
  });
  const arrows = (event: KeyboardEvent) => ({ ArrowUp: 1, ArrowDown: -1 })[event.key];

  return (
    <div className="plugin-setting__number">
      <button {...buttonFor(-1)} aria-label={texts.less(setting.label)}>
        −
      </button>
      <span className="plugin-setting__value">
        <input
          ref={props.field}
          className="plugin-setting__field"
          type="text"
          inputMode="numeric"
          role="spinbutton"
          autoComplete="off"
          maxLength={4}
          aria-label={setting.label}
          aria-describedby={props.says}
          aria-valuenow={value}
          aria-valuemin={limits.min}
          aria-valuemax={limits.max}
          aria-valuetext={percent.said(value)}
          value={draft ?? String(value)}
          onChange={(event) => write(event.target.value)}
          onBlur={(event) => {
            endOn(event.currentTarget);
            send();
          }}
          onKeyDown={(event) => {
            const by = arrows(event);
            if (event.key === "Enter") send();
            else if (event.key === "Escape") write(null);
            else if (by !== undefined) {
              event.preventDefault();
              if (event.repeat && hold.current !== null) step(by);
              else start(event.currentTarget, by);
            }
          }}
          onKeyUp={(event) => {
            if (arrows(event) !== undefined) end();
          }}
        />
        <span aria-hidden>{percent.sign}</span>
      </span>
      <button {...buttonFor(1)} aria-label={texts.more(setting.label)}>
        +
      </button>
    </div>
  );
}

/**
 * A setting of a plugin: its name, its value, which is changed here, and who says it. One of the user has the way back to what
 * there would be without it. One that Plinth moved says what it was.
 */
export function SettingRow(props: SettingRowProps) {
  const { setting, onChange } = props;
  const { value, back } = setting;
  const { plugins: texts } = useTexts();
  const id = useId();
  const [name, says] = [`${id}name`, `${id}says`];
  const control = useRef<HTMLElement>(null);
  /** A value as it is read: that of a choice is its name. */
  const read = (one: PluginValue): string => {
    if (typeof one === "boolean") return one ? texts.on : texts.off;
    return setting.of?.find((option) => option.id === one)?.label ?? String(one);
  };
  const isMine = setting.from === "user";
  const who = { builtIn: texts.asItComes, template: texts.ofTemplate(setting.fromTitle ?? ""), user: texts.yours }[setting.from];
  return (
    <fieldset className="plugin-setting">
      <legend id={name} className="settings-window__label plugin-setting__name">
        {setting.label}
      </legend>
      {typeof value === "number" && <NumberField {...props} value={value} says={says} field={control as RefObject<HTMLInputElement | null>} />}
      {typeof value === "boolean" && (
        <input
          ref={control as RefObject<HTMLInputElement | null>}
          className="settings-window__switch"
          type="checkbox"
          aria-labelledby={name}
          aria-describedby={says}
          checked={value}
          onChange={(event) => onChange(event.target.checked, true)}
        />
      )}
      {typeof value === "string" && (
        <select
          ref={control as RefObject<HTMLSelectElement | null>}
          className="settings-window__select plugin-setting__choice"
          aria-labelledby={name}
          aria-describedby={says}
          value={value}
          onChange={(event) => onChange(event.target.value, true)}
        >
          {setting.of?.map((option) => (
            <option key={option.id} value={option.id}>
              {option.label}
            </option>
          ))}
        </select>
      )}
      <div className="plugin-setting__from" data-mine={isMine || undefined}>
        <span id={says}>
          {who}
          {setting.moved && <span className="plugin-setting__moved"> {isMine ? texts.yoursMoved : texts.moved(read(back))}</span>}
        </span>
        {isMine && (
          <>
            {" · "}
            <button
              type="button"
              className="plugin-setting__back"
              aria-describedby={name}
              onClick={() => {
                // It goes with what it takes away: the focus stays in the row.
                control.current?.focus();
                onChange(null, true);
              }}
            >
              {texts.backTo(read(back))}
            </button>
          </>
        )}
      </div>
    </fieldset>
  );
}
