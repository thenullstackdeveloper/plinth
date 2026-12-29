import { createContext, type ReactNode, useContext, useMemo, useState } from "react";

import { en } from "./en";
import { es } from "./es";
import { isUiLanguage, type UiLanguage } from "./languages";

export { plural } from "./plural";

/** Every text of the interface. English says which there are: another language has the same, or it does not compile. */
export type Texts = typeof en;

/** The texts of each language that has them. */
export const CATALOGUES: { en: Texts } & Partial<Record<UiLanguage, Texts>> = { en, es };

const TextsContext = createContext<{ language: UiLanguage; texts: Texts }>({ language: "en", texts: en });

/** Says everything inside it in `language`. */
export function TextsProvider({ language, children }: { language: UiLanguage; children: ReactNode }) {
  const texts = CATALOGUES[language];
  const value = useMemo(
    () => (texts === undefined ? { language: "en" as const, texts: en } : { language, texts }),
    [language, texts],
  );
  return <TextsContext value={value}>{children}</TextsContext>;
}

/** The texts in the language of now: English without a provider. */
export function useTexts(): Texts {
  return useContext(TextsContext).texts;
}

/** Names a language, `pt-BR`, in the one of now: `Brazilian Portuguese`. */
export function useLanguageNames(): (tag: string) => string {
  const { language } = useContext(TextsContext);
  const names = new Intl.DisplayNames(language, { type: "language" });
  return (tag) => names.of(tag) ?? tag;
}

/** Writes a number as the language of now does, with `decimals` of them always, or up to one without it: 4.5 or 4,5. */
export function useNumbers(): (n: number, decimals?: number) => string {
  const { language } = useContext(TextsContext);
  return (n, decimals) =>
    new Intl.NumberFormat(language, {
      minimumFractionDigits: decimals ?? 0,
      maximumFractionDigits: decimals ?? 1,
    }).format(n);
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
