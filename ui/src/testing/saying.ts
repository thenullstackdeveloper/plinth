/**
 * Finds, with `getByText`, the innermost element that says `text` in all, whatever part of it is in
 * elements of its own, such as a name in `<code>`: on its own `getByText` only reads what is not.
 */
export const saying = (text: string) => (_: string, element: Element | null) =>
  element?.textContent === text && [...element.children].every((child) => child.textContent !== text);

/** What is read of a text of Rust or of a catalogue: its names without their grave accents. */
export const asRead = (text: string): string => text.replaceAll("`", "");
