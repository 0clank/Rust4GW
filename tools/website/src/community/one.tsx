// The route of one of our bots: /routes/mantids

import { useEffect, useMemo, useState } from "react";
import { teamOfFarm } from "../build-editor/farms";
import type { FarmMember } from "../build-editor/facts";
import type { Game } from "../build-editor/numbers";
import type { Member } from "../build-editor/team";
import { Members, readGame } from "../shared/one";
import type { MapOf } from "../site/data";
import { LoadingPart } from "../site/loading";
import { linkTo } from "../site/now";
import { Sign } from "../site/ui";
import { count } from "../site/words";
import { Legs } from "./legs";
import { timeOf } from "./list";
import { placesFrom } from "./places";
import { mapsOf, ROUTE_KINDS, type OneOfOurs } from "./routes";

/** Those whose build is written down. Some bots take whatever the player has. */
function membersOf(game: Game, all: readonly FarmMember[]): Member[] {
  return all.flatMap((it) => {
    try {
      return it.build ? teamOfFarm(game, { id: 0, name: "" }, { about: null, mode: "normal", party: [it] }).members : [];
    } catch {
      // Without its gear. The build is what matters here
      return it.gear ? membersOf(game, [{ ...it, gear: null }]) : [];
    }
  });
}

export function OurRoute({ one: { route, unseen }, maps }: { one: OneOfOurs; maps: readonly MapOf[] }) {
  const { name, kind, mode, minutes, about, legs, size } = route;
  const [game, setGame] = useState<Game | null>(null);
  useEffect(() => {
    document.title = `${name} - Rust4GW`;
    readGame().then(setGame, console.error);
  }, []);
  const placeOf = useMemo(() => placesFrom(maps, unseen), [maps]);
  const players = useMemo(() => (game ? membersOf(game, route.players) : []), [game]);
  const heroes = useMemo(() => (game ? membersOf(game, route.heroes) : []), [game]);
  const where = mapsOf(legs).map((it) => placeOf(it).name);
  return (
    <main className="shared-one is-route">
      <section className="pane">
        <div className="head">
          <h1>{name}</h1>
          <span className="last quiet">
            <Sign of="swords" size={16} /> our own
          </span>
        </div>
        <p className="about">
          {ROUTE_KINDS[kind].one} by <b>Rust4GW</b> on {where.length > 3 ? `${where[0]} and ${where.length - 1} more maps` : where.join(", ")}
          {mode && `, ${mode} mode`}
          {minutes !== null && `, about ${timeOf(minutes * 60)} for a run`}
          {size !== null && `, ${size === 1 ? "alone" : `a party of ${size}`}`}.
        </p>
        {about && <p className="note-text">{about}</p>}
        <Legs legs={legs} first={route.first} again={route.again} placeOf={placeOf} />
      </section>
      <aside className="pane">
        {players.length > 0 && (
          <section>
            <h2>{players.length > 1 ? `You play one of these ${count(players.length, "build")}` : "You play"}</h2>
            {game && <Members game={game} members={players} />}
          </section>
        )}
        {heroes.length > 0 && (
          <section>
            <h2>Heroes</h2>
            {game && <Members game={game} members={heroes} />}
          </section>
        )}
        {players.length + heroes.length === 0 && (game ? <p className="about">It goes with the build and the party that you have.</p> : <LoadingPart what="Loading the team" />)}
        <div className="card-buttons">
          <a className="button" href={kind === "campaign" ? linkTo("campaign", null) : linkTo("routes", null, { kind })}>
            {kind === "campaign" ? "See the campaign" : `All ${ROUTE_KINDS[kind].many.toLowerCase()}`}
          </a>
        </div>
      </aside>
    </main>
  );
}
