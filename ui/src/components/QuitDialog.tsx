import type { ComponentDto } from "../adapters/panelApi";
import { useTexts } from "../texts";
import { PanelButton } from "./PageView";
import { PanelDialog } from "./PanelDialog";

/** The dialog's two buttons, as panel buttons: Quit takes the red of `color.quit.*`, whatever the one that asked looks like. */
const CANCEL: ComponentDto = { id: "quit_cancel", label: null, actionKind: "app", appAction: null, enabled: true, row: 0, col: 0 };
const CONFIRM: ComponentDto = { id: "quit_confirm", label: null, actionKind: "app", appAction: "quit", enabled: true, row: 0, col: 1 };

/** What a `QuitDialog` answers to. */
export interface QuitDialogProps {
  /** `Quit` was pressed: quitting is confirmed. */
  onConfirm: () => void;
  /** `Cancel` was pressed, or a touch went down and lifted outside the box. */
  onCancel: () => void;
}

/**
 * "Quit Plinth?", over the whole panel. `Quit` confirms and `Cancel` or a
 * touch outside the box cancels (`PanelDialog`).
 */
export function QuitDialog(props: QuitDialogProps) {
  const { quit } = useTexts().panel;
  return (
    <PanelDialog title={quit.title} text={quit.text} onOutside={props.onCancel}>
      <PanelButton component={CANCEL} label={quit.cancel} allowImage={false} onPress={() => props.onCancel()} />
      <PanelButton component={CONFIRM} label={quit.confirm} allowImage={false} onPress={() => props.onConfirm()} />
    </PanelDialog>
  );
}
