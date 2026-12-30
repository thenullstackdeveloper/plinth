/** The section of the templates. */
export const library = {
  usedBy: (names: string[]): string => `Used by ${names.join(", ")}`,
  onPanel: "On the panel",
  put: "Put on the panel",
  putOne: (name: string): string => `Put on the panel: ${name}`,
  edit: "Edit",
  editOne: (name: string): string => `Edit ${name}`,
  duplicate: "Duplicate",
  duplicateOne: (name: string): string => `Duplicate ${name}`,
  rename: "Rename",
  renameOne: (name: string): string => `Rename ${name}`,
  titleField: "Title",
  gameField: "Game or program (optional)",
  done: "Done",
  titleTooLong: "A title has 40 characters at most.",
  copiedSaved: (name: string): string => `The copy has what was saved of \`${name}\`, without your changes.`,
};
