/** What the settings window says. */
export const settings = {
  language: {
    /** Always with the word in English too, for who cannot read the language Plinth is in. */
    title: "Language",
    system: (name: string): string => `System default (${name})`,
  },
};
