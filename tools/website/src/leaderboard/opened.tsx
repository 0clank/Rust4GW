// What a line of a leaderboard shows when it is opened: who has which skills, and what one can do with the team.

import { useEffect, useState, type ReactNode } from "react";
import type { Game } from "../build-editor/numbers";
import type { Team } from "../build-editor/team";
import { WatchButton } from "../cinema/watch";
import { AddTo } from "../collections/add";
import { linkTo } from "../site/now";
import { capital } from "../site/words";
import { Bar as SkillBar } from "../team-finder/choose";
import { OpenButton } from "../team-finder/open";
import type { Place, Placed } from "./leaderboard";
import { openTested } from "./tested";

/** `place` is where the team is opened. */
export function Opened({ of, game, place, note, children }: { of: Pick<Placed, "id" | "name" | "shared">; game: Game; place: Place; note?: string; children?: ReactNode }) {
  const [team, setTeam] = useState<Team | null>(null);
  const [failed, setFailed] = useState("");
  useEffect(() => {
    openTested(game, of, place).then(
      (it) => (it ? setTeam(it) : setFailed("This team is not there any more.")),
      (error: unknown) => setFailed(error instanceof Error ? error.message : String(error)),
    );
  }, []);
  return (
    <div className="opened-team">
      <ul className="shared-members">
        {(team?.members ?? []).map((it, at) => (
          <li key={at}>
            <span>
              <b>{it.name}</b>
              <small>{[it.profession, it.secondary].filter((it) => it !== null).map(capital).join(" and ")}</small>
            </span>
            <SkillBar game={game} member={it} />
          </li>
        ))}
      </ul>
      {failed && <p className="wrong">{failed}</p>}
      {team && (
        <div className="row">
          <OpenButton game={game} team={team} text="Open in the build editor" />
          <OpenButton game={game} team={team} runs={1} text="Watch a run" />
          <WatchButton game={game} team={team} text="Watch it in 3D" />
          <AddTo team={of.shared ? { shared: of.shared } : { tested: of.id, ...place }} name={team.name} />
          {of.shared && (
            <a className="button" href={linkTo("teams", of.shared)}>
              See who shares it
            </a>
          )}
          {note && <span className="quiet">{note}</span>}
        </div>
      )}
      {children}
    </div>
  );
}
