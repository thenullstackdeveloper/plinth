import { type FocusEvent, useEffect, useRef, useState } from "react";

import type { EditPlace } from "../../adapters/panelApi";
import { leaving } from "../../pagePlaces";
import { asSeen, placeKey, useEditorStore } from "../../store/editorStore";
import { useTexts } from "../../texts";
import { ReasonText } from "../ReasonText";
import { GoneDialog } from "./GoneDialog";
import { PageCard } from "./PageCard";
import { folderKey, PageTree } from "./PageTree";
import { Sign } from "./Signs";

/** The pages and the folders of the template, in place of the card of the button: what is chosen in the tree is shown and changed. */
export function PagesPane() {
  const { editor: say } = useTexts();
  const { editor, template, page: shown, problem, refused, showPage, showPane, addPage, removePage, movePage, renamePage } = useEditorStore();
  const pane = useRef<HTMLElement>(null);
  /** The folder chosen, with the page of it that is shown: with another one shown, it is not chosen any more. */
  const [folder, setFolder] = useState<{ id: string; page: string } | null>(null);
  /** The page that is asked about, and its template: another one can be opened meanwhile. */
  const [asked, setAsked] = useState<{ place: EditPlace; key: string | null } | null>(null);
  /** The page that was not taken away, being the only one, while the template is that. */
  const [alone, setAlone] = useState<{ place: EditPlace; of: typeof template } | null>(null);

  /** Whether the name of the page that comes next is to be written. */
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
  const chosenFolder = folder?.page === shown ? template.folders.find(({ id }) => id === folder.id) : undefined;
  const page = template.pages.find(({ place }) => placeKey(place) === shown);

  const choose = (key: string) => {
    const opened = template.folders.find(({ id }) => folderKey(id) === key);
    const first = template.pages.find(({ place }) => place.kind === "page" && place.folder === opened?.id);
    const next = opened === undefined ? key : first === undefined ? shown : placeKey(first.place);
    setFolder(opened === undefined ? null : { id: opened.id, page: next });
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
  const ask = (place: EditPlace) => {
    const result = leaving(template, { page: place });
    showPane("pages");
    setAlone("why" in result ? { place, of: template } : null);
    if (!("why" in result)) setAsked({ place, key: editor.key });
  };
  // Of the draft as it is now: what is said that goes is what goes.
  const isStill = asked !== null && asked.key === editor.key && template.pages.some(({ place }) => placeKey(place) === placeKey(asked.place));
  const going = isStill ? leaving(template, { page: asked.place }) : null;
  const stays = () => {
    if (refused !== null && "message" in refused) return <ReasonText reason={asSeen(template, refused)} />;
    if (alone === null || alone.of !== template || placeKey(alone.place) !== shown || chosenFolder !== undefined) return null;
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
        <button type="button" className="step-row__tool" title={say.backToButton} aria-label={say.backToButton} onClick={() => showPane("button")}>
          <Sign name="close" />
        </button>
      </div>
      <PageTree
        template={template}
        chosen={chosenFolder === undefined ? shown : folderKey(chosenFolder.id)}
        faulty={faulty}
        onChoose={choose}
        onMove={readOnly ? undefined : movePage}
      />
      <div className="settings-window__buttons">
        <button type="button" className="settings-window__button pages-pane__add" disabled={readOnly} onClick={() => add(null)}>
          <Sign name="plus" />
          {say.addPage}
        </button>
        {chosenFolder !== undefined && (
          <button type="button" className="settings-window__button pages-pane__add" disabled={readOnly} onClick={() => add(chosenFolder.id)}>
            <Sign name="plus" />
            {say.addPageInside}
          </button>
        )}
      </div>
      {chosenFolder === undefined && page !== undefined && (
        <PageCard
          key={shown}
          page={page}
          readOnly={readOnly}
          onRename={(name) => renamePage(page.place, name)}
          onRemove={() => ask(page.place)}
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
          target={{ page: asked.place }}
          leaving={going}
          onDelete={() => {
            setAsked(null);
            void removePage(asked.place);
          }}
          onClose={() => setAsked(null)}
        />
      )}
    </section>
  );
}
