// The server of the app: server/main.ts starts it, and `begin` with it.

import handler, { createServerEntry } from "@tanstack/react-start/server-entry";
import { countVisit } from "../server/counting";
import { GROUPS } from "./site/pages";

export { begin } from "../server/background";

const PAGES = new Set([...GROUPS.flatMap(({ tools }) => tools.map((it) => it.key as string)), "account", "privacy", "admin", "api", "recordings", "cinema"]);

export default createServerEntry({
  fetch(request, options) {
    countVisit(request, PAGES);
    return handler.fetch(request, options);
  },
});
