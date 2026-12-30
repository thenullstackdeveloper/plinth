import { type KeyboardEvent, memo, useEffect, useLayoutEffect, useRef, useState } from "react";

import { type EditorImage, findIcons, type FoundIcons, type Picked } from "../../adapters/panelApi";
import { useSay } from "../../keyNames";
import { ReasonText } from "../ReasonText";
import { ButtonIcon } from "./ButtonIcon";
import { usePick } from "./PictureField";

export interface IconPickerProps {
  /** The icon there is, by its name; null for none, or one that is not of Plinth. */
  chosen: string | null;
  onPick: (name: string, image: EditorImage) => void;
  /** A picture of the user instead of one of these. */
  onFile?: (picked: Picked) => void;
  onClose: () => void;
}

/** How near the end of the list more icons are asked for, in pixels: three rows of them. */
const NEAR = 180;

/**
 * Only the icons in sight are drawn, and as many as `MARGIN` around them: each drawing makes the next one slower,
 * and with all of them there the window would stop. `SEEN` is more than there is ever room for.
 */
const MARGIN = 48;
const SEEN = 80;
/** How often what is in sight is looked at while the list moves. */
const LOOK_MS = 100;

interface OneIconProps {
  name: string;
  uri: string;
  isChosen: boolean;
  /** Whether it is the one Tab comes to. */
  isStop: boolean;
  isDrawn: boolean;
  onPick: (name: string, image: EditorImage) => void;
}

/** There can be thousands: only those that change are drawn again. */
const OneIcon = memo(function OneIcon({ name, uri, isChosen, isStop, isDrawn, onPick }: OneIconProps) {
  const image = { uri, mask: true };
  return (
    <button
      type="button"
      className="icon-picker__one"
      aria-label={name}
      title={name}
      aria-pressed={isChosen}
      tabIndex={isStop ? 0 : -1}
      onClick={() => onPick(name, image)}
    >
      {isDrawn && <ButtonIcon image={image} />}
    </button>
  );
});

/**
 * The icons Plinth brings, with a search, to choose one. They come some at a time, as the end of the list gets
 * near. The list is one stop of Tab, and the arrows, Home and End go through it.
 */
export function IconPicker({ chosen, onPick, onFile, onClose }: IconPickerProps) {
  const say = useSay();
  const dialog = useRef<HTMLDialogElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const [looked, setLooked] = useState("");
  const [found, setFound] = useState<FoundIcons | null>(null);
  /** The first icon in sight, by its number, to the nearest `MARGIN` before it. */
  const [first, setFirst] = useState(0);
  /** The icon the focus was on last. */
  const [reached, setReached] = useState<string | null>(null);
  /** The search there is: the answer to an older one is not shown. */
  const search = useRef(0);
  /** The search `found` is of. */
  const foundIn = useRef(0);
  /** Whether the last ones asked for could not be read. */
  const [failed, setFailed] = useState(false);
  const field = useRef<HTMLInputElement>(null);
  const isAsking = useRef(false);
  /** Whether End was pressed, and the end is still to come. */
  const toEnd = useRef(false);
  // Closed while it is still in the page, it gives the focus back to what opened it.
  useLayoutEffect(() => {
    const open = dialog.current;
    open?.showModal();
    return () => open?.close();
  }, []);

  /** Asks for the icons that go after `before`, or for the first ones. */
  const ask = async (before: FoundIcons["icons"]) => {
    const turn = search.current;
    isAsking.current = true;
    try {
      const { total, icons } = await findIcons(looked, before.length);
      if (turn !== search.current) return;
      if (before.length === 0) {
        list.current?.scrollTo(0, 0);
        setFirst(0);
      }
      foundIn.current = turn;
      setFound({ total, icons: [...before, ...icons] });
      setFailed(false);
    } catch {
      if (turn !== search.current) return;
      // Those of another search are not of this one, and the end is not going to come.
      if (before.length === 0) setFound(null);
      stay();
      setFailed(true);
    } finally {
      if (turn === search.current) isAsking.current = false;
    }
  };
  const more = () => {
    // After a failure they are asked for by hand, and what was said of it stays until then.
    if (!isAsking.current && !failed && found !== null && found.icons.length < found.total) void ask(found.icons);
  };
  useEffect(() => {
    search.current += 1;
    toEnd.current = false;
    void ask([]);
  }, [looked]);

  const buttons = () => [...(list.current?.querySelectorAll("button") ?? [])];
  // Each time some more come, the end is further.
  useEffect(() => {
    if (!toEnd.current) return;
    buttons().at(-1)?.focus();
    more();
  }, [found]);

  const looking = useRef<ReturnType<typeof setTimeout>>(undefined);
  useEffect(() => () => clearTimeout(looking.current), []);
  /** The first one in sight when it was last looked at. */
  const passing = useRef(0);
  /** Draws what is in sight now; or, while more goes by than there is room for, looks again in a moment. */
  const look = () => {
    looking.current = undefined;
    if (list.current === null) return;
    const { scrollTop, scrollHeight, childElementCount } = list.current;
    const at = Math.floor((scrollTop / scrollHeight) * childElementCount);
    const isPassing = Math.abs(at - passing.current) > SEEN;
    passing.current = at;
    if (isPassing) looking.current = setTimeout(look, LOOK_MS);
    else setFirst(at - (at % MARGIN));
  };

  /** The end is no longer waited for. */
  const stay = () => {
    toEnd.current = false;
  };
  const go = (event: KeyboardEvent) => {
    const all = buttons();
    const at = all.findIndex((one) => one === document.activeElement);
    const across = all.filter((one) => one.offsetTop === all[0].offsetTop).length;
    const to: Record<string, { at: number; andOn?: true }> = {
      ArrowLeft: { at: at - 1 },
      ArrowRight: { at: at + 1 },
      ArrowUp: { at: at - across },
      ArrowDown: { at: at + across },
      Home: { at: 0 },
      End: { at: all.length - 1, andOn: true },
    };
    const next = to[event.key];
    stay();
    if (at === -1 || next === undefined) return;
    event.preventDefault();
    all[next.at]?.focus();
    if (next.andOn) {
      toEnd.current = true;
      more();
    }
  };

  /** The same one all the while, so that the icons there are not drawn again. */
  const pick = useRef<OneIconProps["onPick"]>(() => {});
  pick.current = (name, image) => {
    onPick(name, image);
    onClose();
  };
  const [pickOne] = useState((): OneIconProps["onPick"] => (name, image) => pick.current(name, image));

  const { pick: pickFile, refused } = usePick("icon", (picked) => {
    onFile?.(picked);
    onClose();
  });

  const icons = found?.icons ?? [];
  const has = (name: string | null) => icons.some((icon) => icon.name === name);
  const stop = has(reached) ? reached : has(chosen) ? chosen : icons[0]?.name;
  return (
    <dialog
      ref={dialog}
      className="icon-picker"
      aria-label={say.chooseIcon}
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
    >
      <div className="key-picker__head">
        <input
          ref={field}
          type="search"
          className="editor__search"
          aria-label={say.searchIcon}
          placeholder={say.searchIcon}
          value={looked}
          onChange={(event) => setLooked(event.target.value)}
        />
        {onFile !== undefined && (
          <button type="button" className="settings-window__button" onClick={() => void pickFile()}>
            {say.chooseFile}
          </button>
        )}
        <button type="button" className="settings-window__button" onClick={onClose}>
          {say.close}
        </button>
      </div>
      <p className="editor__hint icon-picker__help">{say.iconsInEnglish}</p>
      {refused !== null && (
        <p className="look-warnings__one" role="alert">
          <ReasonText reason={refused} />
        </p>
      )}
      {failed && (
        <div className="icon-picker__failed" role="alert">
          <span>{say.iconsNotRead}</span>
          <button
            type="button"
            className="settings-window__button"
            onClick={() => {
              // It goes once they come, and the focus would go with it.
              field.current?.focus();
              // After another search was written, those there are not of it: the first ones are asked for.
              void ask(foundIn.current === search.current ? (found?.icons ?? []) : []);
            }}
          >
            {say.tryAgain}
          </button>
        </div>
      )}
      {found?.total === 0 && (
        <p className="icon-picker__none" role="status">
          {say.noIconFound}
        </p>
      )}
      <div
        ref={list}
        className="icon-picker__icons"
        onKeyDown={go}
        onPointerDown={stay}
        onWheel={stay}
        onBlur={({ currentTarget, relatedTarget }) => {
          if (!currentTarget.contains(relatedTarget)) stay();
        }}
        onFocus={(event) => setReached(event.target.getAttribute("aria-label"))}
        onScroll={({ currentTarget: { scrollTop, clientHeight, scrollHeight } }) => {
          looking.current ??= setTimeout(look, LOOK_MS);
          if (scrollTop + clientHeight > scrollHeight - NEAR) more();
        }}
      >
        {icons.map(({ name, uri }, at) => (
          <OneIcon
            key={name}
            name={name}
            uri={uri}
            isChosen={name === chosen}
            isStop={name === stop}
            isDrawn={at >= first - MARGIN && at < first + MARGIN + SEEN + MARGIN}
            onPick={pickOne}
          />
        ))}
      </div>
    </dialog>
  );
}
