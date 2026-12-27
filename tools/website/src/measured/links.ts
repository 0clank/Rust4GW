import { linkTo } from "../site/now";
import type { MeasuredTeam } from "./measured";

/** Opens a measured team in the build editor: build-editor/app.tsx reads this. */
export const linkToTeam = ({ key, from }: Pick<MeasuredTeam, "key" | "from">, map: string) =>
  linkTo("build-editor", null, { known: from?.key ?? key, members: from?.members.join("."), map, mode: "hard" });

/** The names begin with how many heroes a team has, and the tiles beside them show that. */
export const shortOf = (name: string) => name.replace(/^\d Hero /, "").replace(/weapons that lend attributes/, "shared weapons");
