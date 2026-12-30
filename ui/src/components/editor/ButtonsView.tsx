import { useEffect, useRef } from "react";

import { onPanelChanged } from "../../adapters/panelApi";
import { changeButton, isDirty, pageTabs, useEditorStore } from "../../store/editorStore";
import { subscription } from "../../subscription";
import { useTexts } from "../../texts";
import { ReasonText } from "../ReasonText";
import { ButtonCard } from "./ButtonCard";
import { ButtonList } from "./ButtonList";
import { EditorPanel } from "./EditorPanel";

/**
 * The section of the settings window that changes what the buttons of the template on the panel do. What
 * is changed is a draft: the panel has it once it is saved. The draft is in its store, so another section
 * and back loses nothing.
 */
export function ButtonsView() {
  const { editor: say } = useTexts();
  const state = useEditorStore();
  const { editor, template, open, choose, showPage, change, save, saving, error, justSaved } = state;

  useEffect(() => {
    void open();
    return subscription(onPanelChanged(() => void open()));
  }, [open]);

  // The tab of the page shown is in sight, also when a search brought it.
  const tabs = useRef<HTMLDivElement>(null);
  useEffect(() => {
    tabs.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [state.page]);

  if (editor === null || template === null) {
    return error === null ? null : (
      <p className="editor__empty" role="alert">
        <ReasonText reason={error} />
      </p>
    );
  }
  const chosen = template.buttons.find(({ id }) => id === state.chosen);
  const dirty = isDirty(state);
  const readOnly = editor.readOnly !== null;
  const foot = () => {
    if (error !== null) return <ReasonText reason={error} />;
    if (editor.readOnly !== null) return <ReasonText reason={editor.readOnly} />;
    if (!editor.own) return say.fromPlinth;
    if (dirty) return say.unsaved;
    return justSaved ? say.saved : say.allSaved;
  };
  return (
    <div className="editor">
      <div className="editor__columns">
        <div className="editor__side">
          <div ref={tabs} className="editor__tabs" role="tablist" aria-label={say.pages}>
            {pageTabs(template).map(({ key, name }) => (
              <button
                key={key}
                type="button"
                role="tab"
                className="editor__tab"
                aria-selected={key === state.page}
                onClick={() => showPage(key)}
              >
                {name}
              </button>
            ))}
          </div>
          <EditorPanel
            template={template}
            images={editor.images}
            page={state.page}
            chosen={state.chosen}
            onChoose={choose}
          />
          <ButtonList
            template={template}
            images={editor.images}
            page={state.page}
            chosen={state.chosen}
            onChoose={choose}
          />
        </div>
        <div className="editor__main">
          {chosen !== undefined && (
            <ButtonCard
              template={template}
              button={chosen}
              image={chosen.icon === null ? undefined : editor.images[chosen.icon]}
              readOnly={readOnly}
              onChange={(button) => change((before) => changeButton(before, button.id, () => button))}
            />
          )}
        </div>
      </div>
      <div className="editor__foot">
        <p className="editor__status" role={error === null ? "status" : "alert"}>
          {foot()}
        </p>
        <button
          type="button"
          className="settings-window__button editor__save"
          disabled={!dirty || saving || readOnly || !editor.own}
          onClick={() => void save()}
        >
          {say.save}
        </button>
      </div>
    </div>
  );
}
