import { useEffect } from "react";

import { onPanelChanged, onReadingsChanged, onSettingsChanged } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import { subscription } from "../subscription";
import { PanelScreen } from "./Panel";

/**
 * The panel as it is now, small: the same drawing at its real size, `width`
 * by `height`, scaled down to fit `box`. It is only to look at: nothing in it
 * can be pressed or reached with the keyboard, and it does not move. It
 * follows what changes the panel; without an answer, there is none, and the
 * settings go on.
 */
export function PanelMiniature(props: { width: number; height: number; box: { width: number; height: number } }) {
  const { width, height, box } = props;
  const view = usePanelStore((s) => s.view);
  const loadStill = usePanelStore((s) => s.loadStill);
  const refreshStill = usePanelStore((s) => s.refreshStill);

  useEffect(() => {
    void loadStill();
  }, [loadStill]);
  useEffect(() => subscription(onPanelChanged(() => void loadStill())), [loadStill]);
  useEffect(() => subscription(onSettingsChanged(() => void loadStill())), [loadStill]);
  useEffect(() => subscription(onReadingsChanged(() => void refreshStill())), [refreshStill]);

  if (view === null) return null;
  const scale = Math.min(1, box.width / width, box.height / height);
  return (
    <div
      className="panel-miniature"
      style={{ width: width * scale, height: height * scale }}
      inert
      aria-hidden="true"
    >
      <div className="panel-miniature__panel" style={{ width, height, transform: `scale(${scale})` }}>
        <PanelScreen view={view} />
      </div>
    </div>
  );
}
