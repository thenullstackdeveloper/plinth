import { createContext, type ReactNode, useContext, useMemo, useState } from "react";

import { de } from "./de";
import { en } from "./en";
import { es } from "./es";
import { fr } from "./fr";
import { ja } from "./ja";
import { ko } from "./ko";
import { isUiLanguage, type UiLanguage } from "./languages";
import { pl } from "./pl";
import { ptBR } from "./pt-BR";
import { ru } from "./ru";
import { zhHans } from "./zh-Hans";

export { plural } from "./plural";

/** Every text of the interface. English says which there are: another language has the same, or it does not compile. */
export type Texts = typeof en;

/** The texts of each language: one without them does not compile. */
export const CATALOGUES: Record<UiLanguage, Texts> = { en, es, "pt-BR": ptBR, fr, de, pl, ru, "zh-Hans": zhHans, ja, ko };

const TextsContext = createContext<{ language: UiLanguage; texts: Texts }>({ language: "en", texts: en });

/** Says everything inside it in `language`. */
export function TextsProvider({ language, children }: { language: UiLanguage; children: ReactNode }) {
  const value = useMemo(() => ({ language, texts: CATALOGUES[language] }), [language]);
  return <TextsContext value={value}>{children}</TextsContext>;
}

/** The texts in the language of now: English without a provider. */
export function useTexts(): Texts {
  return useContext(TextsContext).texts;
}

/** The language of now, by its tag. */
export function useLanguage(): UiLanguage {
  return useContext(TextsContext).language;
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

const MIB = 1024 * 1024;

/**
 * Writes how much a file weighs as the language of now does, in kilobytes or megabytes: those of `beside`, for one that is
 * compared with it. It goes up to the next tenth, as Rust says it: what is a little over a limit does not say it is that.
 */
export function useWeight(): (bytes: number, beside?: number) => string {
  const { language } = useContext(TextsContext);
  return (bytes, beside = bytes) => {
    const [size, unit] = beside < MIB ? [1024, "kilobyte"] : [MIB, "megabyte"];
    const tenths = Math.ceil((bytes * 10) / size - 1e-6);
    const parts = new Intl.NumberFormat(language, { style: "unit", unit, maximumFractionDigits: 1 }).formatToParts(tenths / 10);
    // `KB`, as everywhere else, and not `kB`.
    return parts.map(({ type, value }) => (type === "unit" ? value[0].toUpperCase() + value.slice(1) : value)).join("");
  };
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
