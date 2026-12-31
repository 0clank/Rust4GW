// What a line of a leaderboard shows when it is opened: who has which skills, and what one can do with the team.

import { useEffect, useState, type ReactNode } from "react";
import type { Game } from "../build-editor/numbers";
import { readTeam, type Team } from "../build-editor/team";
import { AddTo } from "../collections/add";
import { linkTo } from "../site/now";
import { capital } from "../site/words";
import { Bar as SkillBar } from "../team-finder/choose";
import { OpenButton } from "../team-finder/open";
import { askTested } from "./calls";
import type { Place, Placed } from "./leaderboard";

/** `place` is where the team is opened. */
export function Opened({ of, game, place, note, children }: { of: Pick<Placed, "id" | "name" | "shared">; game: Game; place: Place; note?: string; children?: ReactNode }) {
  const [team, setTeam] = useState<Team | null>(null);
  const [failed, setFailed] = useState("");
  useEffect(() => {
    askTested({ data: { id: of.id } }).then(
      (text) => {
        const read = readTeam(game.basics, JSON.parse(text));
        const heroes = new Map(game.facts.heroes.map((it) => [it.id, it.name]));
        if (!read) return setFailed("This team is not there any more.");
        const members = read.members.map((it) => ({ ...it, name: it.hero === null ? "You" : (heroes.get(it.hero) ?? "Hero") }));
        setTeam({ ...read, ...place, members, name: of.name ?? `Leaderboard ${of.id.slice(0, 4)}` });
      },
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
