// What the simulation says of a shared team, from the leaderboards.

import { useEffect, useState } from "react";
import type { Game } from "../build-editor/numbers";
import { askBoard, askOverall } from "../leaderboard/calls";
import { LEAST_RUNS, type Board, type Place } from "../leaderboard/leaderboard";
import type { Overall, OverallBoard, Size } from "../leaderboard/overall";
import { Share } from "../leaderboard/places";
import { linkToBest, linkToPlace, tenths } from "../leaderboard/words";
import type { MapOf } from "../site/data";
import { clock, count } from "../site/words";
import { readNow } from "../site/now";

/** In its place. */
export function Simulated({ teamId, place, game, maps }: { teamId: string; place: Place; game: Game; maps: readonly MapOf[] }) {
  const [board, setBoard] = useState<Board | null>(null);
  const [isFailed, setFailed] = useState(false);
  useEffect(() => void askBoard({ data: place }).then(setBoard, (error: unknown) => (console.error(error), setFailed(true))), []);
  const here = game.facts.maps.find((it) => (place.farm ? it.farm && it.name === place.farm : !it.farm && it.id === place.map));
  const rank = board?.placed.findIndex((it) => it.id === teamId) ?? -1;
  const found = board && (board.placed[rank] ?? board.waiting.find((it) => it.id === teamId));
  return (
    <div>
      <h2>In the simulation</h2>
      {found ? (
        <>
          <Share of={found} />
          <small>
            runs {here?.farm ? "succeed" : here?.isMission ? "are won" : "clear the map"}
            {found.result.seconds ? `, in ${clock(found.result.seconds)}` : ""} with {count(Number(tenths(found.result.deaths)), "death")}
          </small>
          <p>
            {rank >= 0 ? <a href={linkToPlace(place, maps, teamId)}>{`Number ${rank + 1} on the leaderboard`}</a> : <span className="quiet">Our server still has to check these runs.</span>}
          </p>
          {found.isEarlier && <p className="quiet">From an earlier version of the simulation.</p>}
        </>
      ) : isFailed ? (
        <span className="wrong">The leaderboard could not be loaded.</span>
      ) : (
        board && <span className="quiet">{here?.modes[place.mode] ? `It has not played ${LEAST_RUNS} runs here yet. Open it in the build editor and press "Simulate".` : "This place cannot be simulated yet, because nobody has recorded its foes."}</span>
      )}
    </div>
  );
}

/** Over all maps, for a team that is for any of them. */
export function SimulatedOverall({ teamId, size }: { teamId: string; size: Size }) {
  const [list] = useState((): Overall => ({ on: "maps", size, mode: readNow().mode }));
  const [board, setBoard] = useState<OverallBoard | null>(null);
  const [isFailed, setFailed] = useState(false);
  useEffect(() => void askOverall({ data: list }).then(setBoard, (error: unknown) => (console.error(error), setFailed(true))), []);
  const rank = board?.ranked.findIndex((it) => it.id === teamId) ?? -1;
  const found = board?.ranked[rank];
  return (
    <div>
      <h2>In the simulation</h2>
      {found ? (
        <>
          <Share of={found} />
          <small>
            runs clear the map, on {count(found.on.length, "map")} in {list.mode} mode{found.result.seconds ? `, in ${clock(found.result.seconds)}` : ""} with {count(Number(tenths(found.result.deaths)), "death")}
          </small>
          <p>
            <a href={linkToBest(list, teamId)}>{`Number ${rank + 1} of the best teams overall`}</a>
          </p>
        </>
      ) : isFailed ? (
        <span className="wrong">The leaderboard could not be loaded.</span>
      ) : (
        board && <span className="quiet">It has not played on enough maps yet. Open it in the build editor and press "Simulate".</span>
      )}
    </div>
  );
}
