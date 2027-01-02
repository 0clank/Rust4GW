// The start page: one search for everything, a tile for each tool, and what was done last.

import { useEffect, useState, type ReactNode } from "react";
import { loadMeasured, type MeasuredMap } from "../measured/measured";
import { openSearch, SIGNS } from "../site/bar";
import type { Outline, Start } from "../site/data";
import { load, loadOutline } from "../site/load";
import { lastDone, linkTo, readNow } from "../site/now";
import { GROUPS, type ToolKey } from "../site/pages";
import { HINT } from "../site/search";
import { Sign } from "../site/ui";
import { BeginnerPreview, BracketPreview, BuildsPreview, CinemaPreview, FarmPreview, GuidePreview, HeroTeamsPreview, ListsPreview, MapPreview, NickPreview, PodiumPreview, ProgressPreview, PuzzlePreview, RankingPreview, RoutePreview, SYMBOLS, ShoppingPreview, StarsPreview, StoryPreview, TeamPreview, TodayPreview, TripsPreview, WalkPreview } from "./previews";
import { amount } from "../site/words";

type Tool = (typeof GROUPS)[number]["tools"][number];

/** What the pictures on the tiles are made of. They come a moment later, and the tiles work without them. */
export interface Shown {
  start: Start;
  ground: Outline | null;
  guide: { ground: Outline; measured: MeasuredMap } | null;
}

/** The map that somebody was on before, if it is one that teams can clear, and otherwise this one. */
const USUAL = "wajjun-bazaar";
async function readGuide(): Promise<Shown["guide"]> {
  const [own, usual] = await Promise.all([loadMeasured(readNow().map ?? USUAL), loadMeasured(USUAL)]);
  const measured = own && own.way.length > 1 && own.dangers.length > 0 ? own : usual;
  return measured && { measured, ground: await loadOutline(measured.map) };
}

function useShown(): Shown | null {
  const [shown, setShown] = useState<Shown | null>(null);
  useEffect(() => {
    const read = async () => {
      const start = await load("start");
      const [ground, guide] = await Promise.all([loadOutline(start.map.id).catch(() => null), readGuide().catch(() => null)]);
      setShown({ start, ground, guide });
    };
    read().catch(console.error);
  }, []);
  return shown;
}

const PREVIEWS: Partial<Record<ToolKey, (shown: Shown) => ReactNode>> = {
  "build-editor": ({ start }) => <TeamPreview skills={start.skills} />,
  "team-finder": ({ guide }) => guide && <RankingPreview guide={guide} />,
  "map-viewer": ({ start, ground }) => ground && <MapPreview ground={ground} foes={start.map.foes} />,
  walk: ({ start, ground }) => ground && <WalkPreview ground={ground} foes={start.map.foes} />,
  "route-planner": ({ start, ground }) => ground && <RoutePreview start={start} ground={ground} />,
  "vanquish-guide": ({ guide }) => guide && <GuidePreview guide={guide} />,
  "farm-finder": ({ start }) => <FarmPreview farms={start.farms} />,
  progress: () => <ProgressPreview />,
  "shopping-list": ({ start }) => <ShoppingPreview skills={start.skills} />,
  "beginner-path": () => <BeginnerPreview />,
  today: () => <TodayPreview />,
  "nicholas-the-traveler": () => <NickPreview />,
  leaderboard: () => <PodiumPreview />,
  tournament: () => <BracketPreview />,
  puzzles: () => <PuzzlePreview />,
  cinema: () => <CinemaPreview />,
  routes: () => <TripsPreview />,
  teams: () => <StarsPreview />,
  "hero-teams": () => <HeroTeamsPreview />,
  builds: ({ start }) => <BuildsPreview skills={start.skills} of="build" />,
  "hero-builds": ({ start }) => <BuildsPreview skills={start.skills} of="hero" />,
  collections: () => <ListsPreview />,
  campaign: () => <StoryPreview />,
};

function Tile({ tool, shown }: { tool: Tool; shown: Shown | null }) {
  return (
    <a className="tile" href={linkTo(tool.key, null)}>
      <div className="preview" aria-hidden="true">{shown && PREVIEWS[tool.key]?.(shown)}</div>
      <div className="words">
        <h3>
          <Sign of={SIGNS[tool.key]} size={17} />
          {tool.name}
        </h3>
        <p>{tool.what}</p>
      </div>
    </a>
  );
}

const COUNTED: Partial<Record<ToolKey, { of: keyof Start["counts"]; many: string }>> = {
  foes: { of: "foes", many: "kinds" },
  items: { of: "items", many: "items" },
  pets: { of: "pets", many: "pets" },
  npcs: { of: "npcs", many: "NPCs" },
  quests: { of: "quests", many: "quests" },
};

function DataTile({ tool, shown }: { tool: Tool; shown: Shown | null }) {
  const counted = COUNTED[tool.key];
  return (
    <a className="tile of-data" href={linkTo(tool.key, null)}>
      <h3>
        <Sign of={SIGNS[tool.key]} size={17} />
        {tool.name}
        {counted && shown && <small>{`${amount(shown.start.counts[counted.of])} ${counted.many}`}</small>}
      </h3>
      <p>{tool.what}</p>
      <div className="symbols" aria-hidden="true">{SYMBOLS[tool.key]?.()}</div>
    </a>
  );
}

export function StartPage() {
  const shown = useShown();
  const [last] = useState(lastDone);
  return (
    <main className="start">
      <h1 className="unseen">Rust4GW</h1>
      <button type="button" className="search" onClick={openSearch}>
        <Sign of="search" size={19} />
        <span>{HINT}</span>
        <kbd>Ctrl K</kbd>
      </button>
      <div className="sections">
        {GROUPS.map(({ name, tools }) => (
          <section key={name} className={`section with-${tools.length}`} aria-label={name}>
            <h2>{name}</h2>
            <div className="tiles">
              {tools.map((tool) => (tool.key in COUNTED ? <DataTile key={tool.key} tool={tool} shown={shown} /> : <Tile key={tool.key} tool={tool} shown={shown} />))}
            </div>
          </section>
        ))}
      </div>
      <section className="last" aria-label="Go on with">
        {last.length > 0 && <h2>Go on with</h2>}
        {last.slice(0, 3).map((it) => (
          <a key={it.link} href={it.link}>
            <Sign of={SIGNS[it.tool]} size={18} />
            <span>
              <b>{it.title}</b>
              <small>{it.note}</small>
            </span>
          </a>
        ))}
        <div>
          <Sign of="pc" size={26} />
          <span>
            <b>Help with what you play</b>
            <small>The simulation only knows maps that somebody has recorded in the game. <a href="/recordings">Send in yours</a></small>
          </span>
        </div>
      </section>
      <footer>
        <a href="/api">Public API</a>
        <a href="/leaderboard">Help simulate</a>
        <a href="/recordings">Send in recordings</a>
        <a href="/privacy">What this website stores</a>
      </footer>
    </main>
  );
}
