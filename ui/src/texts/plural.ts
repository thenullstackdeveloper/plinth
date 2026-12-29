import type { UiLanguage } from "./languages";

/** The words for `n` things among `forms`, by the plural rules of `language`; `other` for a form it does not write. */
export function plural(
  language: UiLanguage,
  n: number,
  forms: { other: string } & Partial<Record<Intl.LDMLPluralRule, string>>,
): string {
  return forms[new Intl.PluralRules(language).select(n)] ?? forms.other;
}
