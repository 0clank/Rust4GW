import "../site/look.css";
import "../site/lists.css";
import "../database/style.css";
import "../shared/style.css";
import "./style.css";
import { useEffect, useState } from "react";
import { Game } from "../build-editor/numbers";
import { MODES, type Mode } from "../build-editor/team";
import { useChosen, useFiles } from "../database/frame";
import { Bar } from "../site/bar";
import type { MapOf } from "../site/data";
import { loadFacts } from "../site/load";
import { LoadingScreen } from "../site/loading";
import { openedTool } from "../site/needs";
import { linkTo, readNow, setNow } from "../site/now";
import { whyOf } from "../site/words";
import { BestTeams } from "./best";
import { PlaceBoard } from "./board";
import { askPlaces } from "./calls";
import type { Place, PlaceRow } from "./leaderboard";
import { MissionsPage } from "./missions";
import { PlacesList } from "./places";
import { ALL_PLACES, linkToPlaces, MISSIONS, slugOfPlace } from "./words";

/** `slug` is the part of the address for one place, "maps" for all of them, "missions" for the missions, and `undefined` for the best teams overall. */
export function LeaderboardPage({ slug }: { slug: string | undefined }) {
  const { files, failed } = useFiles("maps");
  const [game, setGame] = useState<Game | null>(null);
  const [wrong, setWrong] = useState("");
  useEffect(() => {
    loadFacts()
      .then((it) => setGame(new Game(it)))
      .catch((error: unknown) => setWrong(whyOf(error)));
  }, []);
  if (!files || (slug !== ALL_PLACES && !game)) {
    return (
      <>
        <Bar at="leaderboard" />
        <LoadingScreen of={openedTool("leaderboard")} failed={failed || wrong} />
      </>
    );
  }
  const { maps } = files.maps;
  if (slug === ALL_PLACES) return <All game={game} maps={maps} />;
  if (slug === MISSIONS) return <MissionsPage game={game!} maps={maps} />;
  return slug ? <One slug={slug} game={game!} maps={maps} /> : <BestTeams game={game!} maps={maps} />;
}

function All({ game, maps }: { game: Game | null; maps: MapOf[] }) {
  const chosen = useChosen("leaderboard");
  const [rows, setRows] = useState<PlaceRow[] | null>(null);
  const [failed, setFailed] = useState("");
  useEffect(() => void askPlaces().then(setRows, (error: unknown) => setFailed(error instanceof Error ? error.message : String(error))), []);
  return (
    <>
      <Bar at="leaderboard" choose={chosen.choose} />
      <PlacesList rows={rows} game={game} maps={maps} chosen={chosen} failed={failed} />
    </>
  );
}

function One({ slug, game, maps }: { slug: string; game: Game; maps: MapOf[] }) {
  const wanted = new URLSearchParams(location.search).get("mode");
  const mode: Mode = MODES.find((it) => it === wanted) ?? readNow().mode;
  const found = game.facts.maps.find(({ id, farm, name }) => slugOfPlace({ map: id, farm: farm ? name : null }, maps) === slug);
  const place: Place | null = found ? { map: found.id, farm: found.farm ? found.name : null, mode: found.farm?.mode ?? mode } : null;
  const map = maps.find((it) => it.slug === slug) ?? null;
  useEffect(() => {
    if (map) setNow({ map: map.slug, mode });
  }, []);
  const choose = (next: MapOf | null, mode: Mode) => location.assign(linkTo("leaderboard", next?.slug ?? null, { mode }));
  return (
    <>
      <Bar at="leaderboard" choose={choose} />
      {place ? (
        <PlaceBoard key={place.mode} place={place} game={game} maps={maps} />
      ) : (
        <p className="starting">
          {map ? `${map.name} cannot be simulated yet, because nobody has recorded its foes.` : "There is no such place."} <a href={linkToPlaces()}>See all leaderboards</a>
        </p>
      )}
    </>
  );
}
