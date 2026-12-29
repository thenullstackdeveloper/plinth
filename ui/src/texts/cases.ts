import type { UiLanguage } from "./languages";

/**
 * The calls every function of the catalogues is tried with, by its path (`settings.fits`): each one the
 * list of its arguments. A text among them is written `‹name›`, to look for it in what comes out.
 */
export const cases: Record<string, unknown[][]> = {
  "settings.language.system": [["‹name›"]],
};

/** The texts that are written in a language as in English, by their paths. */
export const sameAsEnglish: Partial<Record<UiLanguage, string[]>> = {};
