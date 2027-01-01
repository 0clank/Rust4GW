// Until somebody has watched the final, or asked for it, the pages do not say how it ended.

import { keep, readKept } from "../site/kept";

/** The newest week of which somebody knows it. */
const SEEN = "tournament.seen";
export const hasSeen = (week: string) => readKept(SEEN) === week;
export const seeFinal = (week: string) => keep(SEEN, week);
