const isObject = (value: unknown): value is Record<string, unknown> => typeof value === "object" && value !== null && !Array.isArray(value);

/** The same text for the same things, in whatever order they are. */
export const textOf = (value: unknown): string =>
  JSON.stringify(value, (_, it: unknown) => (isObject(it) ? Object.fromEntries(Object.entries(it).sort(([a], [b]) => (a < b ? -1 : 1))) : it));
