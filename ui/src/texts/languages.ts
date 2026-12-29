/** A language Plinth speaks, by its tag. The same as `UiLanguage` in Rust (`crates/plinth-tauri/src/say`). */
export type UiLanguage = "en" | "es" | "pt-BR" | "fr" | "de" | "pl" | "ru" | "zh-Hans" | "ja" | "ko";

/** Every language, in the order the setting lists them, each called as those who speak it call it. */
export const LANGUAGES: { tag: UiLanguage; name: string }[] = [
  { tag: "en", name: "English" },
  { tag: "es", name: "Español" },
  { tag: "pt-BR", name: "Português (Brasil)" },
  { tag: "fr", name: "Français" },
  { tag: "de", name: "Deutsch" },
  { tag: "pl", name: "Polski" },
  { tag: "ru", name: "Русский" },
  { tag: "zh-Hans", name: "简体中文" },
  { tag: "ja", name: "日本語" },
  { tag: "ko", name: "한국어" },
];

/** Whether `tag` is one of them. */
export function isUiLanguage(tag: string | null): tag is UiLanguage {
  return LANGUAGES.some((language) => language.tag === tag);
}
