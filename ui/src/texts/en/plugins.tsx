import { plural } from "../plural";

/** What the section of the plugins says. What each one says of itself is in its card. */
export const plugins = {
  none: "Plinth has no plugins.",
  byPlinth: "By Plinth",
  on: "On",
  off: "Off",
  /** Of one that failed: after it goes why, and then what there is to do. */
  turnedOff: "Plinth turned it off.",
  tryAgain: "Turn it on to try again.",
  /** Of one whose settings could not be read: it goes after why. */
  unread: "Until it can be read, this is how it comes. Changing anything here tries again.",
  /** What the two buttons beside a number do, by the name of its setting. */
  less: (name: string): string => `“${name}” down`,
  more: (name: string): string => `“${name}” up`,
  /** Who says a number: nobody, the template on the panel, or the user. */
  asItComes: "Default",
  ofTemplate: (title: string): string => `From ${title}`,
  yours: "Yours",
  /** Takes the one of the user away. */
  backTo: (value: string): string => `Back to ${value}`,
  /** Of a number Plinth moved: one of somebody else, with what it was, and one of the user. */
  moved: (value: string): string => `It was ${value}. Moved so that it does not cross the other limit.`,
  yoursMoved: "Moved so that it does not cross the other limit.",
  /** Under the numbers. */
  note: "If the template brings its own number, this says which one it is. Yours always wins.",
  /** The templates that use it, each one by its title and how many of its keys do. */
  usedBy: (templates: { title: string; buttons: number }[]): string => {
    const all = templates.map(({ title, buttons }) => `${title} (${buttons} ${plural("en", buttons, { one: "key", other: "keys" })})`);
    return `Used by: ${all.join(", ")}.`;
  },
  unused: "No template uses it.",
};
