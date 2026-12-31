import type { Reason, RenderView } from "../adapters/panelApi";
import { SmallPanel } from "./PanelMiniature";
import { ReasonText } from "./ReasonText";

/** What a `DeviceFrame` is drawn from. */
export interface DeviceFrameProps {
  /** What the panel of the device shows, with the room Rust gave it. */
  view: RenderView;
  /** The screen of the device, held as it is, in its own pixels. */
  screen: { width: number; height: number };
  /** How much of its size the panel is drawn at: 0.8 for 80 hundredths. */
  scale: number;
}

/** What it is drawn from for a template that does not fit, and so has no view. */
export interface DeviceRefusedProps {
  /** Why it does not, as Rust says it. */
  reason: Reason;
  screen: DeviceFrameProps["screen"];
}

/**
 * The panel of a device on its screen: laid out at `screen` over `scale`, and as small as `scale` says,
 * so it takes the whole screen. It is only to look at, as `SmallPanel`. A template that does not fit has
 * no panel: the screen says why.
 */
export function DeviceFrame(props: DeviceFrameProps | DeviceRefusedProps) {
  const { width, height } = props.screen;
  if ("reason" in props) {
    return (
      <div className="device-frame device-frame--refused" style={{ width, height }}>
        <p>
          <ReasonText reason={props.reason} />
        </p>
      </div>
    );
  }
  const { view, scale } = props;
  return <SmallPanel view={view} width={width / scale} height={height / scale} scale={scale} className="device-frame" />;
}
