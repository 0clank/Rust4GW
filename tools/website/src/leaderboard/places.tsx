// All places with their best team: /leaderboard/maps

import { useMemo, type ReactNode } from "react";
import type { Game } from "../build-editor/numbers";
import { List, ListPage, ModePart, modeChip, Part, Lines, usePlaces, type Chip, type Chosen, type Column } from "../database/frame";
import { Classes } from "../measured/maps";
import { better, NOTHING } from "../measured/results";
import type { Mode } from "../build-editor/team";
import type { MapOf } from "../site/data";
import { linkTo } from "../site/now";
import { Sign } from "../site/ui";
import { amount, clock, count } from "../site/words";
import { Help } from "./help";
import type { PlaceRow } from "./leaderboard";
import { linkToMissions, linkToPlace, linkToPlaces, nameOfPlace, nameOfTeam, rateOf, sharesOf, tenths } from "./words";

type Row = PlaceRow & { name: string; region: string | null; campaign: string | null; kind: Kind };
type Kind = keyof typeof KINDS;
const KINDS = { clear: "Maps to clear", mission: "Missions", farm: "Farms" };

export const Share = ({ of }: { of: Pick<NonNullable<PlaceRow["best"]>, "result"> | null }): ReactNode =>
  of && (
    <span className="rate-of">
      <span className={rateOf(of.result) >= 0.75 ? "bar" : "bar is-fair"} style={{ "--part": `${rateOf(of.result) * 100}%` }} />
      {sharesOf(of.result)}
    </span>
  );

/** Between the best teams overall, those of each map, and the missions. */
export const Ways = ({ at, mode }: { at: "best" | "maps" | "missions"; mode: Mode }) => (
  <nav className="ways" aria-label="Leaderboards">
    <a href={linkTo("leaderboard", null, { mode })} aria-current={at === "best" ? "page" : undefined}>
      Best overall
    </a>
    <a href={linkToPlaces(mode)} aria-current={at === "maps" ? "page" : undefined}>
      By map
    </a>
    <a href={linkToMissions(mode)} aria-current={at === "missions" ? "page" : undefined}>
      Missions
    </a>
  </nav>
);

export function PlacesList({ rows: all, game, maps, chosen, failed }: { rows: readonly PlaceRow[] | null; game: Game | null; maps: readonly MapOf[]; chosen: Chosen; failed: string }) {
  const { address, set, mode } = chosen;
  const byPlace = usePlaces(chosen, maps);
  const rows = useMemo(() => {
    const missions = new Set(game?.facts.maps.filter((it) => it.isMission).map((it) => it.id));
    return (all ?? []).map((it): Row => {
      const map = maps.find((one) => one.id === it.map);
      return { ...it, name: nameOfPlace(it, maps), region: map?.region ?? null, campaign: map?.campaign ?? null, kind: it.farm ? "farm" : missions.has(it.map) ? "mission" : "clear" };
    });
  }, [all, game]);
  const kind = address.get("kind");
  const { campaign, region, map } = byPlace.wanted;
  const words = chosen.text.toLowerCase().split(/\s+/).filter((it) => it !== "");
  const inMode = rows.filter((it) => it.mode === mode);
  const found = inMode.filter(
    (it) =>
      (!kind || it.kind === kind) &&
      (!campaign || it.campaign === campaign) &&
      (!region || it.region === region) &&
      (!map || it.map === map) &&
      words.every((word) => `${it.name} ${it.region ?? ""}`.toLowerCase().includes(word)),
  );
  const chips: Chip[] = [...(kind && kind in KINDS ? [{ name: KINDS[kind as Kind], clear: { kind: null } }] : []), ...modeChip(chosen), ...byPlace.chips];
  const byResult = (a: Row, b: Row) => Number(b.best !== null) - Number(a.best !== null) || better(a.best?.result ?? NOTHING, b.best?.result ?? NOTHING) || a.name.localeCompare(b.name);
  const seconds = (it: Row) => it.best?.result.seconds ?? Number.POSITIVE_INFINITY;
  const columns: Column<Row>[] = [
    {
      key: "name",
      name: "Place",
      order: (a, b) => a.name.localeCompare(b.name),
      cell: (it) => (
        <>
          <b>{it.name}</b> <span className="quiet">{it.region}</span>
        </>
      ),
    },
    { key: "team", name: "Best team", cell: (it) => (it.best ? <><Classes of={it.best.members.map((one) => one.profession)} /> {nameOfTeam(it.best)}</> : <span className="quiet">nobody yet</span>) },
    { key: "clears", name: "Clears it", order: byResult, cell: (it) => <Share of={it.best} /> },
    { key: "time", name: "Time", isNumber: true, order: (a, b) => seconds(a) - seconds(b), cell: (it) => it.best?.result.seconds && clock(it.best.result.seconds) },
    { key: "deaths", name: "Deaths", isNumber: true, order: (a, b) => (a.best?.result.deaths ?? 1e9) - (b.best?.result.deaths ?? 1e9), cell: (it) => it.best && tenths(it.best.result.deaths) },
    { key: "runs", name: "Runs", isNumber: true, order: (a, b) => b.runs - a.runs, cell: (it) => amount(it.runs) },
  ];
  return (
    <ListPage
      title="Leaderboard"
      ways={<Ways at="maps" mode={mode} />}
      hint="Map, mission or farm"
      chosen={chosen}
      chips={chips}
      counted={all ? count(inMode.reduce((sum, it) => sum + it.runs, 0), "run") : ""}
      show={`Show ${count(found.length, "place")}`}
      note="Everybody who simulates here adds runs. Only teams whose runs our server has played again are on a leaderboard."
      filters={
        <>
          <ModePart chosen={chosen} />
          <Part name="What">
            <Lines
              options={[{ value: null, name: "All", count: all ? inMode.length : undefined }, ...Object.entries(KINDS).map(([value, name]) => ({ value, name, count: all ? inMode.filter((it) => it.kind === value).length : undefined }))]}
              value={kind}
              choose={(value) => set({ kind: value })}
            />
          </Part>
          <Part name="Where">{byPlace.choices}</Part>
          <Part name="Only">{byPlace.mine}</Part>
          <Help game={game} maps={maps} at={null} />
        </>
      }
    >
      <List
        rows={found}
        columns={columns}
        sort="name"
        chosen={chosen}
        keyOf={(it) => `${it.map} ${it.farm}`}
        map={() => null}
        details={(it) => linkToPlace(it, maps)}
        short={(it) => ({
          picture: <Sign of={it.kind === "farm" ? "coins" : it.kind === "mission" ? "flag" : "map"} size={20} />,
          name: it.name,
          about: it.best ? `${nameOfTeam(it.best)}, ${it.best.result.seconds ? clock(it.best.result.seconds) : "no clear"}` : `Nobody yet, ${count(it.runs, "run")}`,
          ...(it.best ? { number: sharesOf(it.best.result) } : {}),
        })}
        foot="The time and the deaths are averages of one run."
        loading={all === null && !failed ? "Loading the leaderboards" : null}
        empty={failed ? `The leaderboards could not be loaded. ${failed}` : "Nothing is like that. Take a filter away."}
      />
    </ListPage>
  );
}
