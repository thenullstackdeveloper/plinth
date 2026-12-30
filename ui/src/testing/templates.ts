import type { TemplateChoice } from "../adapters/panelApi";

/** The template `key`, called `label`, with nothing else told of it, as Rust's `TemplateChoiceDto::named`. */
export const named = (key: string, label: string): TemplateChoice => ({
  key,
  label,
  game: "",
  applications: [],
  problem: null,
});
