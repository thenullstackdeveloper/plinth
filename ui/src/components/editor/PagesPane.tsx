import { type FocusEvent, useEffect, useRef, useState } from "react";

import type { EditorImage, EditPlace } from "../../adapters/panelApi";
import { leaving, type Target } from "../../pagePlaces";
import { asSeen, isNoRoom, placeKey, useEditorStore } from "../../store/editorStore";
import { useTexts } from "../../texts";
import { ReasonText } from "../ReasonText";
import { FolderCard } from "./FolderCard";
import { GoneDialog } from "./GoneDialog";
import { PageCard } from "./PageCard";
import { folderKey, PageTree, TEMPLATE_KEY } from "./PageTree";
import { Sign } from "./Signs";
import { TemplateCard } from "./TemplateCard";

export interface PagesPaneProps {
  /** The images there are, by their `pictureKey`, as they are painted: still or slowed, if the user chose so. */
  images: Record<string, EditorImage>;
}

/** The template as a whole, its pages and its folders, in place of the card of the button: what is chosen in the tree is shown and changed. */
export function PagesPane({ images }: PagesPaneProps) {
  const { editor: say } = useTexts();
  const { editor, template, page: shown, problem, refused, showPage, showPane, addPage, removePage, movePage, renamePage, ...state } = useEditorStore();
  const pane = useRef<HTMLElement>(null);
  /** The folder or the template chosen, by its key, with the page that is shown: with another one shown, it is not chosen any more. */
  const [apart, setApart] = useState<{ key: string; page: string } | null>(null);
  /** The page or the folder that is asked about, and its template: another one can be opened meanwhile. */
  const [asked, setAsked] = useState<{ target: Target; key: string | null } | null>(null);
  /** The page that was not taken away, being the only one, while the template is that. */
  const [alone, setAlone] = useState<{ place: EditPlace; of: typeof template } | null>(null);

  /** Whether the name of the page or the folder that comes next is to be written. */
  const naming = useRef(false);
  /** What has the focus in the pane, or had it until it went. */
  const used = useRef<HTMLElement | null>(null);
  useEffect(() => {
    if (naming.current) {
      naming.current = false;
      pane.current?.querySelector<HTMLElement>(".page-card > input")?.focus();
    } else if (used.current?.isConnected === false && document.activeElement === document.body) {
      // It went with its page: the focus goes to the one that is chosen now, and is not lost.
      pane.current?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus();
    }
    // A question that closes gives the focus back without a word.
    const now = document.activeElement;
    if (now instanceof HTMLElement && pane.current?.contains(now)) used.current = now;
  });

  if (editor === null || template === null) return null;
  const readOnly = editor.readOnly !== null;
  const other = apart?.page === shown ? apart.key : null;
  const chosenFolder = template.folders.find(({ id }) => folderKey(id) === other);
  const isWhole = other === TEMPLATE_KEY;
  const page = isWhole || chosenFolder !== undefined ? undefined : template.pages.find(({ place }) => placeKey(place) === shown);

  const choose = (key: string) => {
    const opened = template.folders.find(({ id }) => folderKey(id) === key);
    const first = template.pages.find(({ place }) => place.kind === "page" && place.folder === opened?.id);
    const isPage = opened === undefined && key !== TEMPLATE_KEY;
    const next = isPage ? key : first === undefined ? shown : placeKey(first.place);
    setApart(isPage ? null : { key, page: next });
    setAlone(null);
    showPage(next);
    // What was not done is said until something else is.
    showPane("pages");
  };
  const add = (to: string | null) => {
    naming.current = true;
    setAlone(null);
    addPage(to, { back: say.backButton });
  };
  const makeFolder = () => {
    setAlone(null);
    state.addFolder({ back: say.backButton });
    const { template: now, page: inside } = useEditorStore.getState();
    const made = now?.folders.at(-1);
    // Without room for its button there is none more.
    if (now === template || made === undefined) return;
    naming.current = true;
    setApart({ key: folderKey(made.id), page: inside });
  };
  const ask = (target: Target) => {
    const result = leaving(template, target);
    showPane("pages");
    setAlone("why" in result && "page" in target ? { place: target.page, of: template } : null);
    if (!("why" in result)) setAsked({ target, key: editor.key });
  };
  // Of the draft as it is now: what is said that goes is what goes.
  const isThere = (target: Target) =>
    "page" in target ? template.pages.some(({ place }) => placeKey(place) === placeKey(target.page)) : template.folders.some(({ id }) => id === target.folder);
  const going = asked !== null && asked.key === editor.key && isThere(asked.target) ? leaving(template, asked.target) : null;
  const stays = () => {
    if (refused !== null && "message" in refused) return <ReasonText reason={asSeen(template, refused, say.folderWithoutName)} />;
    if (isNoRoom(refused)) return say.noRoomForFolder;
    if (alone === null || alone.of !== template || placeKey(alone.place) !== shown || page === undefined) return null;
    return alone.place.kind === "page" && alone.place.folder !== null ? say.onlyPageOfFolder : say.onlyPage;
  };
  const why = stays();
  const faulty = problem?.place != null ? placeKey(problem.place) : problem?.folder != null ? folderKey(problem.folder) : null;
  return (
    <section
      ref={pane}
      className="pages-pane"
      aria-label={say.pagesAndFolders}
      onFocus={(event: FocusEvent<HTMLElement>) => {
        used.current = event.target;
      }}
      onBlur={(event) => {
        if (event.relatedTarget !== null) used.current = null;
      }}
    >
      <div className="pages-pane__top">
        <h2>{say.pagesAndFolders}</h2>
        <button type="button" className="step-row__tool" title={say.leavePages} aria-label={say.leavePages} onClick={() => showPane("button")}>
          <Sign name="close" />
        </button>
      </div>
      <PageTree
        template={template}
        chosen={page === undefined ? (other ?? shown) : shown}
        faulty={faulty}
        onChoose={choose}
        onMove={readOnly ? undefined : movePage}
      />
      <div className="settings-window__buttons">
        <button type="button" className="settings-window__button pages-pane__add" disabled={readOnly} onClick={() => add(null)}>
          <Sign name="plus" />
          {say.addPage}
        </button>
        <button type="button" className="settings-window__button pages-pane__add" disabled={readOnly} onClick={makeFolder}>
          <Sign name="folder" />
          {say.addFolder}
        </button>
        {chosenFolder !== undefined && (
          <button type="button" className="settings-window__button pages-pane__add" disabled={readOnly} onClick={() => add(chosenFolder.id)}>
            <Sign name="plus" />
            {say.addPageInside}
          </button>
        )}
      </div>
      {isWhole && (
        <TemplateCard
          theme={template.theme}
          themes={editor.themes}
          readOnly={readOnly}
          onTheme={state.setTheme}
          onDropOwn={state.dropOwnValues}
          panelBackground={template.panelBackground}
          background={template.background}
          images={images}
          onBackground={state.setBackground}
          onMoveBackground={state.moveBackground}
          onPicture={state.keepPicture}
        />
      )}
      {page !== undefined && (
        <PageCard
          key={shown}
          page={page}
          readOnly={readOnly}
          onRename={(name) => renamePage(page.place, name)}
          onRemove={() => ask({ page: page.place })}
          images={images}
          onBackground={(picture) => state.setBackground(page.place, picture)}
          onPicture={state.keepPicture}
        />
      )}
      {chosenFolder !== undefined && (
        <FolderCard
          key={folderKey(chosenFolder.id)}
          folder={chosenFolder}
          readOnly={readOnly}
          onRename={(name) => state.renameFolder(chosenFolder.id, name)}
          onRenamed={state.endRename}
          onAfterPress={(after) => state.setAfterPress(chosenFolder.id, after)}
          onRemove={() => ask({ folder: chosenFolder.id })}
        />
      )}
      {why !== null && (
        <p className="editor__problem" role="alert">
          {why}
        </p>
      )}
      {asked !== null && going !== null && !("why" in going) && (
        <GoneDialog
          template={template}
          target={asked.target}
          leaving={going}
          onDelete={() => {
            setAsked(null);
            void ("page" in asked.target ? removePage(asked.target.page) : state.removeFolder(asked.target.folder));
          }}
          onClose={() => setAsked(null)}
        />
      )}
    </section>
  );
}
