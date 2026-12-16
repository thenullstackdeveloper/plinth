import type { ComponentDto, Location, ViewKey } from "../adapters/panelApi";
import { usePanelStore } from "../store/panelStore";
import { PanelButton, toggledBy } from "./PageView";
import { SidebarIndicator } from "./SidebarIndicator";

/**
 * The sidebar: the indicator strip of `location` at the top, then the
 * buttons, with an icon but never an image. The lock button shows
 * the action it will take, and shows pressed while locked; a mouse button
 * shows pressed while `mouseGuard` keeps the mouse off the panel. A press carries `viewKey`, the view the sidebar was
 * drawn with: Rust refuses it once that view has gone. A button that is not
 * `enabled`, Quit while locked too, is dimmed by `PanelButton` and still presses;
 * an enabled Quit asks first (`pressButton`). No drag starts here, so a long
 * press is never ignored.
 */
export function Sidebar(props: {
  components: ComponentDto[];
  locked: boolean;
  /** Whether the mouse is kept off the panel, as Rust's `mouseGuard` says. */
  mouseGuard: boolean;
  viewKey: ViewKey;
  location: Location;
}) {
  const pressButton = usePanelStore((s) => s.pressButton);

  return (
    <aside className="sidebar" aria-label="Sidebar">
      <SidebarIndicator location={props.location} />
      {props.components.map((component) => {
        const isLock = component.appAction === "toggle_lock";
        const label = isLock ? (props.locked ? "Unlock" : "Lock") : (component.label ?? component.id);
        return (
          <PanelButton
            key={component.id}
            component={component}
            label={label}
            allowImage={false}
            pressed={isLock ? props.locked : toggledBy(component, props.mouseGuard)}
            onPress={(touch, gesture) => void pressButton(component, props.viewKey, touch, gesture)}
          />
        );
      })}
    </aside>
  );
}
