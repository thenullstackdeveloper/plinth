import type { CSSProperties } from "react";

import type { Display } from "../adapters/panelApi";
import { layOut, mainDisplay, MIN_SIDE } from "../displayMap";
import { useTexts } from "../texts";

/** The room the map has in the window: its column's width, and what leaves the rest of the column in view. */
const BOX = { width: 380, height: 220 };

/** The panel as a window, 900×300 and 100×100 from the corner of its display, in its scale (`panel_window_spec`). */
const PANEL_WINDOW = { x: 100, y: 100, width: 900, height: 300 };

/** The panel's window on `display`, as shares of it. */
function windowOn(display: Display): CSSProperties {
  const share = (part: number, whole: number) => `${(100 * part * display.scale) / whole}%`;
  return {
    left: share(PANEL_WINDOW.x, display.width),
    top: share(PANEL_WINDOW.y, display.height),
    width: share(PANEL_WINDOW.width, display.width),
    height: share(PANEL_WINDOW.height, display.height),
  };
}

/**
 * The displays as the system arranges them, to pick the one the panel goes
 * on: each with its name and resolution, the main one marked. `chosen` is the
 * index of the picked one, or null when it is not among them; as a window, it
 * shows the panel's window on it. A display the system gives no `id` cannot be
 * saved, so it is disabled, except the main one with the panel as a window,
 * which needs none.
 */
export function DisplayMap(props: {
  displays: Display[];
  chosen: number | null;
  fullScreen: boolean;
  onPick: (index: number) => void;
}) {
  const { displays, chosen, fullScreen } = props;
  const { map } = useTexts().settings;
  const { height, places } = layOut(displays, BOX);
  const main = mainDisplay(displays);
  return (
    <fieldset className="display-map">
      <legend className="settings-window__title">{map.title}</legend>
      <div className="display-map__area" style={{ width: BOX.width, height }}>
        {displays.map((display, index) => {
          const size = `${display.width} × ${display.height}`;
          const name = display.primary ? map.mainDisplay(display.name, size) : map.display(display.name, size);
          const place = places[index];
          // One drawn larger than it is can lie over its neighbour: it stays on top.
          const raised = place.width === MIN_SIDE || place.height === MIN_SIDE;
          return (
            <label
              className="display-map__display"
              data-shown={index === chosen ? (fullScreen ? "full" : "window") : undefined}
              key={display.id ?? `unnamed-${index}`}
              style={{ ...place, zIndex: raised ? 1 : undefined }}
              title={name}
            >
              <input
                type="radio"
                name="display"
                aria-label={name}
                disabled={display.id === null && (fullScreen || index !== main)}
                checked={index === chosen}
                onChange={() => props.onPick(index)}
              />
              {index === chosen && !fullScreen && (
                <span className="display-map__window" style={windowOn(display)} aria-hidden="true" />
              )}
              <span className="display-map__name">
                {display.primary ? map.main(display.name) : display.name}
              </span>
              <span className="display-map__size">{size}</span>
            </label>
          );
        })}
      </div>
    </fieldset>
  );
}
