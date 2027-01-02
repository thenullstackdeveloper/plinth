import { type ReactNode, useId } from "react";

import type { EditButton, WidgetCardDto } from "../../adapters/panelApi";
import { useSay } from "../../keyNames";
import { lookOfWidget, withWidget } from "../../widgets";
import { WithNames } from "../WithNames";
import { Choices } from "./Choices";

export interface WidgetPanelProps {
  button: EditButton;
  /** Its widget; none when this Plinth does not have it. */
  card: WidgetCardDto | undefined;
  /** Whether it is only to be read. */
  readOnly: boolean;
  /** The button as it is after a change. */
  onChange: (button: EditButton) => void;
  /** What the template changes of its look, after all of that. */
  children?: ReactNode;
}

type Param = WidgetCardDto["params"][number];

/** What is chosen for a setting of the widget among its options. */
function ParamSelect({ id, param, value, disabled, onPick }: { id: string; param: Param; value: string; disabled: boolean; onPick: (value: string) => void }) {
  return (
    <select id={id} className="settings-window__select" data-param={param.id} value={value} disabled={disabled} onChange={(event) => onPick(event.target.value)}>
      {param.of.map((option) => (
        <option key={option.id} value={option.id}>
          {option.label}
        </option>
      ))}
    </select>
  );
}

/**
 * What the widget of a button measures, with which drawing, and whether its number is seen and in what: the memory, in
 * percent or in gigabytes. What the template does not say, or says and the widget does not have, is as the widget comes.
 */
export function WidgetPanel({ button, card, readOnly, onChange, children }: WidgetPanelProps) {
  const say = useSay();
  const id = useId();
  const { widget } = button;
  if (widget == null) return null;
  if (card === undefined) {
    return (
      <p className="editor__hint widget-panel">
        <WithNames text={say.widgetNotHere(widget.name)} />
      </p>
    );
  }
  const valueOf = (param: Param | undefined) => {
    const written = param && widget.params[param.id];
    return param?.of.some((option) => option.id === written) ? String(written) : (param?.default ?? "");
  };
  const unit = card.params.find((param) => param.id === "unit");
  const isMemory = valueOf(card.params.find((param) => param.id === "measure")) === "memory";
  const look = lookOfWidget(card, widget);
  const select = (param: Param) => (
    <ParamSelect
      id={`${id}-${param.id}`}
      param={param}
      value={valueOf(param)}
      disabled={readOnly}
      onPick={(value) => onChange(withWidget(button, { params: { ...widget.params, [param.id]: value } }))}
    />
  );
  return (
    <div className="widget-panel">
      {card.params
        .filter((param) => param !== unit)
        .map((param) => (
          <div key={param.id} className="look-panel__row">
            <label htmlFor={`${id}-${param.id}`} className="look-panel__label">
              {param.label}
            </label>
            {select(param)}
          </div>
        ))}
      <div className="look-panel__row">
        {/* The group says it too. */}
        <span className="look-panel__label" aria-hidden="true">
          {say.drawing}
        </span>
        <Choices
          name={say.drawing}
          options={card.looks.map((one) => ({ value: one.id, name: one.label }))}
          chosen={look?.id}
          disabled={readOnly}
          attribute="data-look"
          onChoose={(look) => onChange(withWidget(button, { look }))}
        />
      </div>
      <div className="look-panel__row" role="group" aria-labelledby={`${id}-number`}>
        <span id={`${id}-number`} className="look-panel__label">
          {say.number}
        </span>
        <span className="widget-panel__number">
          <label className="look-panel__check">
            <input
              type="checkbox"
              checked={!widget.hideValue}
              disabled={readOnly}
              onChange={(event) => onChange(withWidget(button, { hideValue: !event.target.checked }))}
            />
            {say.showNumber}
          </label>
          {/* The load of the processor is always in percent. */}
          {isMemory && unit !== undefined && (
            <span className="widget-panel__unit">
              <label htmlFor={`${id}-${unit.id}`}>{unit.label}</label>
              {select(unit)}
            </span>
          )}
        </span>
      </div>
      {!card.on && <p className="editor__hint">{say.widgetOff}</p>}
      {children}
    </div>
  );
}
