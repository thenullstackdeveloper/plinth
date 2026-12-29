import type { ComponentDto, TemplateQuestion } from "../adapters/panelApi";
import { useTexts } from "../texts";
import { PanelButton } from "./PageView";
import { PanelDialog } from "./PanelDialog";

/** The dialog's two buttons, as panel buttons. */
const button = (id: string, label: string, col: number): ComponentDto => ({
  id,
  label,
  actionKind: "app",
  appAction: null,
  enabled: true,
  row: 0,
  col,
});

/**
 * Whether to put another template on the panel while an application has its
 * own there. Nothing has changed yet: what is held or looping goes on until
 * `Change`. `Keep`, or a touch outside the box, leaves all as it is.
 */
export function SwitchDialog({ question, onAnswer }: { question: TemplateQuestion; onAnswer: (change: boolean) => void }) {
  const texts = useTexts().panel.question;
  const keep = texts.keep(question.onPanel);
  return (
    <PanelDialog
      title={texts.title(question.asked)}
      text={texts.text(question.app, question.uses)}
      onOutside={() => onAnswer(false)}
    >
      <PanelButton component={button("switch_keep", keep, 0)} label={keep} allowImage={false} onPress={() => onAnswer(false)} />
      <PanelButton component={button("switch_change", texts.change, 1)} label={texts.change} allowImage={false} onPress={() => onAnswer(true)} />
    </PanelDialog>
  );
}
