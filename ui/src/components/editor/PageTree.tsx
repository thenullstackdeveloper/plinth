import { type KeyboardEvent, useEffect, useLayoutEffect, useRef, useState } from "react";

import type { EditPlace, EditTemplate } from "../../adapters/panelApi";
import { buttonsOn } from "../../buttonPlaces";
import { type Branch, inTree } from "../../pagePlaces";
import { placeKey } from "../../store/editorStore";
import { useTexts } from "../../texts";
import { Sign, type SignProps } from "./Signs";

export interface PageTreeProps {
  template: EditTemplate;
  /** What is chosen: a page by its `placeKey`, a folder as `folder:<id>`, and all of it as `template`. */
  chosen: string;
  /** What has something wrong, by the same key. */
  faulty?: string | null;
  onChoose: (key: string) => void;
  /** A page goes before or after the one beside it. Without it, none can be moved. */
  onMove?: (place: EditPlace, by: -1 | 1) => void;
}

/** What a folder is chosen by, among the pages. */
export const folderKey = (id: string): string => `folder:${id}`;

/** What the template as a whole is chosen by, among its pages. */
export const TEMPLATE_KEY = "template";

/** A line of the tree: how far in it is, and where it goes among those of its place, if it is a page. */
type Line = { key: string; sign: SignProps["name"]; level: number; name: string; more: string; page: { place: EditPlace; first: boolean; last: boolean } | null };

/** The template as a whole and every page and folder of it, each folder under the page that opens it, to choose one and put them in order. */
export function PageTree({ template, chosen, faulty = null, onChoose, onMove }: PageTreeProps) {
  const { editor: say } = useTexts();
  const tree = useRef<HTMLDivElement>(null);

  const ofPages = (pages: Branch[], level: number): Line[] =>
    pages.flatMap(({ page: { place, name }, folders }, at) => [
      {
        key: placeKey(place),
        sign: "page",
        level,
        name: name ?? say.pageNumber(at + 1),
        more: say.buttonsOn(buttonsOn(template, place).length),
        page: { place, first: at === 0, last: at === pages.length - 1 },
      },
      ...ofFolders(folders, level + 1),
    ]);
  const ofFolders = (folders: Branch["folders"], level: number): Line[] =>
    folders.flatMap(({ folder: { id, name }, pages }) => [
      { key: folderKey(id), sign: "folder", level, name: name ?? say.folderWithoutName, more: say.aFolder, page: null },
      ...ofPages(pages, level + 1),
    ]);
  const { pages, sidebar } = inTree(template);
  const whole: Line = { key: TEMPLATE_KEY, sign: "palette", level: 1, name: say.wholeTemplate, more: say.itsTheme, page: null };
  const own = [whole, ...ofPages(pages, 1)];
  const apart = ofFolders(sidebar, 1);
  const lines = [...own, ...apart];

  /** The one the arrows are on, until another one is chosen. Only it is reached with Tab. */
  const [at, setAt] = useState({ key: chosen, chosen });
  const isThere = (key: string) => lines.some((line) => line.key === key);
  const current = [at.chosen === chosen ? at.key : chosen, chosen].find(isThere) ?? lines[0]?.key;

  const itemOf = (key: string) => [...(tree.current?.querySelectorAll<HTMLElement>("[role=treeitem]") ?? [])].find((item) => item.dataset.key === key);
  const order = lines.map(({ key }) => key).join(" ");
  useEffect(() => {
    itemOf(chosen)?.scrollIntoView({ block: "nearest" });
  }, [chosen, order]);

  /** What was just moved, and with which of its buttons: the focus goes with it, which its new place would take away. */
  const moved = useRef<{ key: string; by: -1 | 1 } | null>(null);
  useLayoutEffect(() => {
    if (moved.current === null) return;
    const { key, by } = moved.current;
    moved.current = null;
    const item = itemOf(key);
    const buttons = [by, -by].map((way) => item?.querySelector<HTMLElement>(`button[data-by="${way}"]:enabled`));
    (buttons.find((button) => button != null) ?? item)?.focus();
  }, [order]);

  const press = (event: KeyboardEvent<HTMLElement>, index: number) => {
    // Its buttons are pressed as any other.
    if (event.target !== event.currentTarget || event.ctrlKey || event.altKey || event.metaKey) return;
    const { level, key } = lines[index];
    const inside = lines[index + 1]?.level > level ? index + 1 : index;
    const holder = lines.slice(0, index).map((line) => line.level < level).lastIndexOf(true);
    const to: Record<string, number> = {
      ArrowUp: index - 1,
      ArrowDown: index + 1,
      ArrowRight: inside,
      ArrowLeft: holder,
      Home: 0,
      End: lines.length - 1,
    };
    const isChoice = Object.hasOwn({ Enter: true, " ": true }, event.key);
    if (!isChoice && !Object.hasOwn(to, event.key)) return;
    event.preventDefault();
    if (isChoice) onChoose(key);
    else itemOf(lines[to[event.key]]?.key)?.focus();
  };

  const draw = ({ key, sign, level, name, more, page }: Line) => (
    <div
      key={key}
      role="treeitem"
      className="page-tree__one"
      data-key={key}
      data-problem={key === faulty || undefined}
      aria-level={level}
      aria-selected={key === chosen}
      aria-label={`${name} ${more}`}
      tabIndex={key === current ? 0 : -1}
      style={{ paddingInlineStart: 8 + (level - 1) * 20 }}
      onFocus={() => setAt({ key, chosen })}
      onClick={(event) => {
        if ((event.target as HTMLElement).closest("button") === null) onChoose(key);
      }}
      onKeyDown={(event) =>
        press(
          event,
          lines.findIndex((line) => line.key === key),
        )
      }
    >
      <Sign name={sign} />
      <span className="page-tree__name">{name}</span>{" "}
      <small className="page-tree__more">{more}</small>
      {page !== null &&
        onMove !== undefined &&
        !(page.first && page.last) &&
        ([-1, 1] as const).map((by) => {
          const called = by === -1 ? say.movePageUp(name) : say.movePageDown(name);
          return (
            <button
              key={by}
              type="button"
              className="step-row__tool"
              data-by={by}
              title={called}
              aria-label={called}
              disabled={by === -1 ? page.first : page.last}
              onClick={() => {
                moved.current = { key, by };
                onMove(page.place, by);
              }}
            >
              <Sign name={by === -1 ? "up" : "down"} />
            </button>
          );
        })}
    </div>
  );
  return (
    <div ref={tree} className="page-tree" role="tree" aria-label={say.pagesAndFolders}>
      {own.map(draw)}
      {apart.length > 0 && (
        <div role="group" aria-label={say.fromSidebar}>
          <p className="page-tree__from" aria-hidden="true">
            {say.fromSidebar}
          </p>
          {apart.map(draw)}
        </div>
      )}
    </div>
  );
}
