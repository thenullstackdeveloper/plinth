/** A contrast with one decimal, never rounded up: one that is just short would be said as enough. */
export const contrastSaid = (ratio: number): number => Math.floor(ratio * 10 + 1e-9) / 10;
