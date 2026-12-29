import { createContext, type ReactNode, useContext, useState } from "react";

import { en } from "./en";
import { es } from "./es";
import { isUiLanguage, type UiLanguage } from "./languages";

/** Every text of the interface. English says which there are: another language has the same, or it does not compile. */
export type Texts = typeof en;

/** The texts of each language that has them. */
export const CATALOGUES: { en: Texts } & Partial<Record<UiLanguage, Texts>> = { en, es };

const TextsContext = createContext<Texts>(en);

/** Says everything inside it in `language`. */
export function TextsProvider({ language, children }: { language: UiLanguage; children: ReactNode }) {
  return <TextsContext value={CATALOGUES[language] ?? en}>{children}</TextsContext>;
}

/** The texts in the language of now: English without a provider. */
export function useTexts(): Texts {
  return useContext(TextsContext);
}

/**
 * What `say` said when `notice` came, until another one comes: what is on screen stays in the language it
 * came out in.
 */
export function useAsItCame<Notice>(notice: Notice, say: () => string): string {
  const [came, setCame] = useState(() => ({ notice, text: say() }));
  if (came.notice === notice) return came.text;
  const text = say();
  setCame({ notice, text });
  return text;
}

/** The language Rust opened the window in, from its address (`?lang=es`): English without one it knows. */
export function languageOf(search: string): UiLanguage {
  const tag = new URLSearchParams(search).get("lang");
  return isUiLanguage(tag) ? tag : "en";
}

/** The words for `n` things among `forms`, by the plural rules of `language`; `other` for a form it does not write. */
export function plural(
  language: UiLanguage,
  n: number,
  forms: { other: string } & Partial<Record<Intl.LDMLPluralRule, string>>,
): string {
  return forms[new Intl.PluralRules(language).select(n)] ?? forms.other;
}
