// The elite skills that somebody has ticked as their own, by their slugs. The team finder reads them as well.

import { readKept } from "../site/kept";

export const OWNED = "site.elites";
export const readOwned = (): Set<string> => {
  const kept = readKept(OWNED);
  return new Set(Array.isArray(kept) ? kept.map(String) : []);
};
