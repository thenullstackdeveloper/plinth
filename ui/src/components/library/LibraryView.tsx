import { useCallback, useEffect, useId, useRef, useState } from "react";

import {
  type Created,
  createTemplate,
  duplicateTemplate,
  importProfile,
  listTemplates,
  onPanelChanged,
  onSettingsChanged,
  openLibraryFolder,
  type Reason,
  reasonOf,
  reloadLibrary,
  renameTemplate,
  setTemplate,
  type TemplateChoice,
  type TemplateList,
} from "../../adapters/panelApi";
import { useEditorStore } from "../../store/editorStore";
import { subscription } from "../../subscription";
import { useTexts } from "../../texts";
import { Sign } from "../editor/Signs";
import { WithNames } from "../WithNames";
import { NewTemplateDialog } from "./NewTemplateDialog";
import { TemplateRow } from "./TemplateRow";

/**
 * The templates, read again when the panel or they change, and when the window gets the focus back: the
 * folders may have changed meanwhile. Only the last answer is shown.
 */
function useTemplates(onError: (reason: Reason) => void) {
  const [list, setList] = useState<TemplateList | null>(null);
  const reading = useRef(0);
  const read = useCallback(async () => {
    const turn = ++reading.current;
    try {
      const templates = await listTemplates();
      if (turn === reading.current) setList(templates);
    } catch (e) {
      if (turn === reading.current) onError(reasonOf(e));
    }
  }, [onError]);
  useEffect(() => {
    const again = () => void read();
    again();
    window.addEventListener("focus", again);
    const stops = [subscription(onPanelChanged(again)), subscription(onSettingsChanged(again))];
    return () => {
      window.removeEventListener("focus", again);
      stops.forEach((stop) => stop());
    };
  }, [read]);
  return { list, read };
}

/**
 * The section of the settings window with every template, the user's and Plinth's. What is done here is
 * done to whole templates and at once; one Rust refuses goes to `onError`, and all stays as it was. The one
 * on the panel is edited in the buttons, where `onEdit` goes. One that was made, `asked` for with a title it
 * may not have, goes to `onCreated`, which may take this view away.
 */
export function LibraryView(props: {
  onError: (reason: Reason | null) => void;
  onEdit: () => void;
  onCreated: (created: Created, asked: string) => void;
}) {
  const { onError, onEdit, onCreated } = props;
  const { common, library: texts, settings } = useTexts();
  const { list, read } = useTemplates(onError);
  const title = useId();
  const view = useRef<HTMLElement>(null);
  /** Whether something is being answered: until then nothing else is asked. */
  const busy = useRef(false);
  /** The template that was copied without the changes it has here. */
  const [copiedSaved, setCopiedSaved] = useState<string | null>(null);
  /** The button that put a template on the panel goes with it: the focus goes to the one that takes its place. */
  const [hasPut, setHasPut] = useState(false);
  useEffect(() => {
    if (!hasPut) return;
    if (document.activeElement === document.body) {
      view.current?.querySelector<HTMLButtonElement>("[data-on-panel] button")?.focus();
    }
    setHasPut(false);
  }, [hasPut]);

  /** The copy that has just been made: its row opens to be given a title. */
  const [copied, setCopied] = useState<string | null>(null);
  /** Whether a new one is being asked for. */
  const [isAsking, setIsAsking] = useState(false);

  /** Whether `request` was done. */
  const ask = async (request: () => Promise<unknown>) => {
    if (busy.current) return false;
    busy.current = true;
    onError(null);
    setCopiedSaved(null);
    try {
      await request();
      return true;
    } catch (e) {
      onError(reasonOf(e));
      return false;
    } finally {
      busy.current = false;
      await read();
    }
  };
  const put = async (key: string) => {
    if (await ask(() => setTemplate(key))) setHasPut(true);
  };
  const duplicate = async ({ key, label }: TemplateChoice) => {
    const { dirty, editor } = useEditorStore.getState();
    const hasChanges = dirty && editor?.key === key;
    const isDone = await ask(async () => setCopied(await duplicateTemplate(key)));
    if (isDone && hasChanges) setCopiedSaved(label);
  };
  const create = async (newTitle: string, game: string, from: string | null) => {
    let created = null as Created | null;
    await ask(async () => {
      created = await createTemplate(newTitle, game, from);
    });
    if (created !== null) onCreated(created, newTitle);
  };
  /** The new one goes on the panel, where the changes of the buttons would be lost; unless it does not go there now. */
  const askToCreate = (...asked: Parameters<typeof create>) => {
    const make = () => {
      setIsAsking(false);
      void create(...asked);
    };
    if (list?.locked === false && list.app === null) useEditorStore.getState().leave(make);
    else make();
  };
  const rename = async (key: string, newTitle: string | null, game: string | null) => {
    // What is being changed in the buttons has its name in several places.
    if (await ask(() => renameTemplate(key, newTitle, game))) void useEditorStore.getState().readPanel();
  };

  const group = (name: string, templates: TemplateChoice[], own: boolean) => (
    <>
      <h3 className="library__group" id={`${title}-${own}`}>
        {name}
      </h3>
      {templates.length === 0 && <p className="settings-window__hints">{common.none}</p>}
      {templates.length > 0 && (
        <ul className="settings-window__list" aria-labelledby={`${title}-${own}`}>
          {templates.map((template) => (
            <TemplateRow
              key={template.key}
              template={template}
              own={own}
              onPanel={template.key === list?.active?.key}
              locked={list?.locked === true}
              // The changes of the buttons would be lost with the template.
              onPut={() => useEditorStore.getState().leave(() => void put(template.key))}
              onEdit={onEdit}
              onDuplicate={() => void duplicate(template)}
              renaming={template.key === copied}
              onRename={(newTitle, game) => void rename(template.key, newTitle, game)}
            />
          ))}
        </ul>
      )}
    </>
  );
  return (
    <section ref={view} className="library" aria-labelledby={title}>
      <div className="library__head">
        <h2 className="settings-window__title" id={title}>
          {settings.library}
        </h2>
        <p className="library__said" role="status">
          {copiedSaved !== null && <WithNames text={texts.copiedSaved(copiedSaved)} />}
        </p>
        <button
          type="button"
          className="settings-window__button editor__save library__new"
          disabled={list === null}
          onClick={() => setIsAsking(true)}
        >
          <Sign name="plus" />
          {texts.newOne}
        </button>
      </div>
      <div className="library__groups">
        {list !== null && (
          <>
            {group(common.myTemplates, list.user, true)}
            {group(common.builtIn, list.builtin, false)}
          </>
        )}
      </div>
      <div className="settings-window__buttons">
        <button type="button" className="settings-window__button" onClick={() => void ask(importProfile)}>
          <Sign name="import" />
          {common.importProfile}
        </button>
        <button type="button" className="settings-window__button" onClick={() => void ask(reloadLibrary)}>
          <Sign name="reload" />
          {common.reloadTemplates}
        </button>
        <button type="button" className="settings-window__button" onClick={() => void ask(openLibraryFolder)}>
          <Sign name="folder" />
          {common.openTemplatesFolder}
        </button>
      </div>
      {isAsking && list !== null && (
        <NewTemplateDialog templates={list} onCreate={askToCreate} onClose={() => setIsAsking(false)} />
      )}
    </section>
  );
}
