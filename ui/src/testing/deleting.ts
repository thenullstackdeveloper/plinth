/**
 * Whether what the question of deleting a template `says` tells that, taken back from the bin, its applications do
 * not have it again: a sentence of its own, or the end of the one that says it can be restored.
 */
export const comesBackWithout = (says: string): boolean =>
  says.split(/[.\n]/).some((one) => /\brestor/i.test(one) && /\bnot\b|n['’]t\b|\bwithout\b|\bno\b/i.test(one));
