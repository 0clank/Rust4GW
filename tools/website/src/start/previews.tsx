// The pictures on the tiles of the start page.

import { useMemo, useState, type ReactNode } from "react";
import { nextOf, startOf, stepsOf } from "../beginner/path";
import { Classes } from "../measured/maps";
import type { MeasuredMap } from "../measured/measured";
import { slugOf, type Outline, type Start } from "../site/data";
import type { Glyph } from "../site/glyphs";
import { readOpen } from "../site/now";
import type { BuildKind } from "../shared/shared";
import { readOwned, type List } from "../site/owned";
import type { ToolKey } from "../site/pages";
import { ClassTile, ItemTile, Portrait, Sign, SkillTile } from "../site/ui";
import { MOST_GIFTS, shownItem, wishAt } from "../nick/weeks";
import { endOf, questDay, questsOf, ROTATIONS, ZAISHEN } from "../today/rotation";
import { KINDS, SIGN_OF, timeLeft } from "../today/today";

/** The ground of a map with north at the top, and what is put on it in the X and Y of the map. */
function Ground({ ground, children }: { ground: Outline; children?: ReactNode }) {
  const { west, south, east, north } = ground;
  return (
    <svg viewBox={`${west} ${-north} ${east - west} ${north - south}`} preserveAspectRatio="xMidYMid slice">
      <g transform="scale(1 -1)">
        <path className="ground" d={ground.path} />
        {children}
      </g>
    </svg>
  );
}

export function MapPreview({ ground, foes }: { ground: Outline; foes: [number, number][] }) {
  const size = (ground.east - ground.west) / 150;
  return (
    <Ground ground={ground}>
      {foes.map(([x, y], at) => (
        <circle key={at} className="foe" cx={x} cy={y} r={size} />
      ))}
    </Ground>
  );
}

/** The compass of somebody on foot, next to some foes. */
export function WalkPreview({ ground, foes }: { ground: Outline; foes: [number, number][] }) {
  const [x, y] = foes[0]!;
  const size = 2_600;
  return (
    <Ground ground={{ ...ground, west: x - size, east: x + size, south: y - size, north: y + size }}>
      <circle className="near" cx={x - 300} cy={y - 200} r={1_012} />
      {foes.map(([x, y], at) => (
        <circle key={at} className="foe" cx={x} cy={y} r={70} />
      ))}
      <path className="self" d={`M${x - 300} ${y + 20}l170-420-170 110-170-110z`} />
    </Ground>
  );
}

/** The most dangerous groups of a map, and the way of the best team. */
export function GuidePreview({ guide: { ground, measured } }: { guide: { ground: Outline; measured: MeasuredMap } }) {
  // Nearer than the whole map, around the first pin
  const size = (ground.north - ground.south) * 0.6;
  const middle = (at: number, from: number, to: number) => Math.min(Math.max(at, from + size / 2), Math.max(from + size / 2, to - size / 2));
  const [x, y] = measured.dangers[0]!.at;
  const [west, south] = [middle(x, ground.west, ground.east) - size / 2, middle(y, ground.south, ground.north) - size / 2];
  return (
    <Ground ground={{ ...ground, west, south, east: west + size, north: south + size }}>
      <path className="way" d={`M${measured.way.map((it) => it.join(" ")).join("L")}`} />
      {measured.dangers
        .map(({ at }, index) => (
          <g key={index} className="danger" transform={`translate(${at.join(" ")}) scale(${size / 260} ${-size / 260})`}>
            <circle r={13} />
            <text y={5}>{index + 1}</text>
          </g>
        ))
        .reverse()}
    </Ground>
  );
}

/** A run of bots/farms/mantids.json, as the simulation has played it, with how much health the player had. */
const RUN: [level: "good" | "fair" | "bad", points: string][] = [
  ["good", "8927 -19343 8361 -18816 7675 -18482 7375 -18024 5122 -17525 5001 -17171 4757 -16899 3150 -16350 2028 -16646 1662 -16612 570 -16252"],
  ["fair", "570 -16252 -521 -15892 -721 -15656"],
  ["bad", "-721 -15656 -702 -14890 -259 -14372 93 -14383 1050 -14950 -163 -14410"],
];
const RUN_MAP = 239;
const PINS: [number: number, x: number, y: number][] = [
  [2, 3150, -16350],
  [6, 700, -16700],
  [9, 1050, -14950],
];

export function RoutePreview({ start, ground }: { start: Start; ground: Outline }) {
  if (start.map.id !== RUN_MAP) return null;
  const around = { ...ground, west: -2_300, east: 7_300, south: -19_200, north: -12_100 };
  return (
    <Ground ground={around}>
      {start.map.foes.map(([x, y], at) => (
        <circle key={at} className="foe" cx={x} cy={y} r={90} />
      ))}
      {RUN.map(([level, points]) => (
        <polyline key={level} className={`way is-${level}`} points={points} />
      ))}
      {PINS.map(([number, x, y]) => (
        <g key={number} className="pin" transform={`translate(${x} ${y}) scale(24 -24)`}>
          <circle r={9} />
          <text y={3.5}>{number}</text>
        </g>
      ))}
    </Ground>
  );
}

/** Some of the teams that played on a map, from the best one down. */
export function RankingPreview({ guide: { measured } }: { guide: { measured: MeasuredMap } }) {
  const step = Math.max(1, Math.floor(measured.teams.length / RANKS));
  return (
    <div className="ranks">
      {measured.teams
        .filter((_, at) => at % step === 0)
        .slice(0, RANKS)
        .map(({ key, classes, cleared, runs }) => (
          <div key={key}>
            <Classes of={classes} />
            <i className={cleared < runs * 0.75 ? "is-fair" : ""} style={{ "--part": `${(cleared / runs) * 100}%` }} />
          </div>
        ))}
    </div>
  );
}
const RANKS = 7;

/** Shown until there is a team of one's own. */
const EXAMPLE: [name: string, skills: string[]][] = [
  ["You", ["Signet of Spirits", "Bloodsong", "Vampirism", "Painful Bond", "Spirit Siphon", "Channeled Strike", "Summon Spirits (Luxon)", "Flesh of My Flesh"]],
  ["Gwen", ["Energy Surge", "Cry of Frustration", "Mistrust", "Unnatural Signet", "Shatter Hex", "Power Drain", "Power Spike", "Resurrection Chant"]],
  ["Norgu", ["Energy Surge", "Cry of Frustration", "Mistrust", "Unnatural Signet", "Shatter Hex", "Power Drain", "Power Spike", "Flesh of My Flesh"]],
  ["Xandra", ["Soul Twisting", "Shelter", "Union", "Displacement", "Armor of Unfeeling", "Power Drain", "Leech Signet", "Flesh of My Flesh"]],
  ["Zei Ri", ["Signet of Spirits", "Bloodsong", "Weapon of Shadow", "Spirit Transfer", "Mend Body and Soul", "Spirit Light", "Spirit Siphon", "Death Pact Signet"]],
];

/** Builds as somebody could share them: for the player, and for heroes. */
const SHARED: Record<BuildKind, [name: string, skills: string[]][]> = {
  build: [
    ["Ritualist", ["Signet of Spirits", "Bloodsong", "Vampirism", "Painful Bond", "Spirit Siphon", "Splinter Weapon", "Ancestors' Rage", "Flesh of My Flesh"]],
    ["Warrior", ["Dragon Slash", "Sun and Moon Slash", "Flail", '"For Great Justice!"', "Lion's Comfort", "Brawling Headbutt", "Enraging Charge", "Resurrection Signet"]],
    ["Dervish", ["Vow of Strength", "Mystic Vigor", "Mystic Regeneration", "Eremite's Attack", "Radiant Scythe", "Sand Shards", "Staggering Force", "Resurrection Signet"]],
  ],
  hero: EXAMPLE.slice(2),
};

type Skill = { name: string; profession: string | null; elite: boolean };
const NO_SKILL: Skill = { name: "", profession: null, elite: false };

export function BuildsPreview({ skills, of }: { skills: Start["skills"]; of: BuildKind }) {
  const byName = useMemo(() => new Map(skills.map(([, name, profession, elite]): [string, Skill] => [name, { name, profession, elite: elite === 1 }])), [skills]);
  return (
    <div className="bars">
      {SHARED[of].map(([name, wanted]) => (
        <div key={name}>
          <span>{name}</span>
          {wanted.map((it) => (
            <SkillTile key={it} {...(byName.get(it) ?? NO_SKILL)} />
          ))}
        </div>
      ))}
    </div>
  );
}

export function TeamPreview({ skills }: { skills: Start["skills"] }) {
  const rows = useMemo(() => {
    const all = skills.map(([id, name, profession, elite]) => ({ id, name, profession, elite: elite === 1 }));
    const own = readOpen();
    if (own) {
      const byId = new Map(all.map((it) => [it.id, it]));
      return own.members.map((it, at) => ({ name: at === 0 ? "You" : it.name, skills: it.skills.map((id) => byId.get(id) ?? NO_SKILL) }));
    }
    const byName = new Map(all.map((it) => [it.name, it]));
    return EXAMPLE.map(([name, wanted]) => ({ name, skills: wanted.map((it) => byName.get(it) ?? NO_SKILL) }));
  }, [skills]);
  return (
    <div className="bars">
      {rows.map(({ name, skills }, at) => (
        <div key={at}>
          <span>{name}</span>
          {skills.map((it, slot) => (
            <SkillTile key={slot} {...it} />
          ))}
        </div>
      ))}
    </div>
  );
}

export function FarmPreview({ farms }: { farms: Start["farms"] }) {
  const most = Math.max(...farms.map(([, gold]) => gold));
  return (
    <div className="gold">
      {farms.map(([name, gold]) => (
        <div key={name}>
          <span>{name}</span>
          <i style={{ "--part": `${(gold / most) * 100}%` }} />
        </div>
      ))}
    </div>
  );
}

/** How far somebody is with what they tick. */
export function ProgressPreview() {
  const [counts] = useState(() => {
    const [vanquishes, missions] = [ROTATIONS.vanquish.names, ROTATIONS.mission.names];
    const part = (list: List, of: readonly string[]) => {
      const owned = readOwned(list);
      return { done: of.filter((it) => owned.has(slugOf(it))).length, of: of.length };
    };
    return [
      { name: "Vanquishes", ...part("vanquished", vanquishes) },
      { name: "Missions", ...part("missions", missions) },
      { name: "Hard missions", ...part("hardMissions", missions) },
    ];
  });
  return (
    <div className="so-far">
      {counts.map(({ name, done, of }) => (
        <span key={name}>
          <b>{name}</b>
          <small>{`${done} of ${of}`}</small>
          <i style={{ "--part": `${(100 * done) / of}%` }} />
        </span>
      ))}
    </div>
  );
}

const MOST_ELITES = 5;

/** What the team that is open needs, or the example, and what of it somebody has already. */
export function ShoppingPreview({ skills }: { skills: Start["skills"] }) {
  const [elites] = useState(() => {
    const owned = readOwned("elites");
    const wanted = new Set<number | string>(readOpen()?.members.flatMap((it) => it.skills) ?? EXAMPLE.flatMap(([, names]) => names));
    return skills
      .filter(([id, name, , elite]) => elite === 1 && (wanted.has(id) || wanted.has(name)))
      .slice(0, MOST_ELITES)
      .map(([, name, profession]) => ({ name, profession, elite: true, isOwned: owned.has(slugOf(name)) }));
  });
  return (
    <div className="to-get">
      {elites.map(({ isOwned, ...it }) => (
        <span key={it.name} className={isOwned ? "is-owned" : undefined}>
          <i>{isOwned && <Sign of="check" size={11} />}</i>
          <SkillTile {...it} />
          <b>{it.name}</b>
        </span>
      ))}
    </div>
  );
}

/** The step that somebody is at, with the one before it and those after it. */
export function BeginnerPreview() {
  const [steps] = useState(() => {
    const done = readOwned("steps");
    const all = stepsOf(startOf(null, done));
    const next = nextOf(startOf(null, done), done);
    const at = next ? all.indexOf(next) : all.length;
    const first = Math.max(0, Math.min(at - 1, all.length - 4));
    return all.slice(first, first + 4).map((it) => ({ name: it.name, sign: done.has(it.slug) ? "check" : it === next ? "right" : null }) as const);
  });
  return (
    <div className="path-steps">
      {steps.map(({ name, sign }) => (
        <span key={name} className={sign === "right" ? "is-next" : undefined}>
          {sign ? <Sign of={sign} size={14} /> : <i />}
          <b>{name}</b>
        </span>
      ))}
    </div>
  );
}

/** The Zaishen quests that are there now. */
export function TodayPreview() {
  const [now] = useState(Date.now);
  const day = questDay(now);
  const quests = questsOf(day);
  return (
    <div className="of-today">
      {ZAISHEN.map((it) => (
        <span key={it}>
          <Sign of={SIGN_OF[it]} size={15} />
          <i>{KINDS[it].name}</i>
          <b>{quests[it]}</b>
        </span>
      ))}
      <small>{`New ones in ${timeLeft(endOf(day) - now)}`}</small>
    </div>
  );
}

/** What Nicholas wants now, and what he wants next. */
export function NickPreview() {
  const [now] = useState(Date.now);
  const { wish, until } = wishAt(now);
  return (
    <div className="of-nick">
      {[wish, wishAt(until).wish].map(({ item, amount, map }, at) => (
        <span key={at}>
          <ItemTile name={shownItem(item)} />
          <b>{`${amount * MOST_GIFTS} ${shownItem(item)}`}</b>
          <small>{at === 0 ? map : "next week"}</small>
        </span>
      ))}
    </div>
  );
}

const PLACES = [["2", 46], ["1", 78], ["3", 30]] as const;
export const PodiumPreview = () => (
  <div className="podium">
    {PLACES.map(([rank, height]) => (
      <i key={rank} className={`is-${rank}`} style={{ "--part": `${height}%` }}>
        {rank}
      </i>
    ))}
  </div>
);

const BEST = ["mesmer", "ritualist", "necromancer", "assassin", "dervish", "elementalist", "ranger", "monk"];
/** The eight of the finals, and who goes on. */
export const BracketPreview = () => (
  <div className="bracket-of">
    {[BEST, [BEST[0], BEST[2], BEST[5], BEST[7]], [BEST[0], BEST[5]], [BEST[0]]].map((round, at) => (
      <span key={at}>
        {round.map((it) => (
          <i key={it} className={`of-${it}`} />
        ))}
      </span>
    ))}
  </div>
);

/** Where somebody stands on the ground, and the color of the class. The last one is a boss. */
const ON_STAGE: [x: number, y: number, color: string, size?: number][] = [[52, 62, "#a7d36c"], [70, 74, "#6fd6bb"], [44, 82, "#c7a3e8"], [84, 90, "#e9b949"], [176, 66, "#e5685c", 1.9]];
export const CinemaPreview = () => (
  <svg className="cinema-preview" viewBox="0 0 240 116" preserveAspectRatio="xMidYMid slice">
    <path className="land" d="M0 52L70 38L150 42L240 30V116H0z" />
    {[48, 62, 82, 108].map((y) => <path key={y} className="line" d={`M0 ${y}L240 ${y - 10}`} />)}
    {[-60, 0, 60, 120, 180, 240, 300].map((x) => <path key={x} className="line" d={`M${120 + (x - 120) * 0.45} 38L${x} 116`} />)}
    <path className="shot" d="M86 78Q128 38 168 54" />
    {ON_STAGE.map(([x, y, color, size = 1]) => (
      <g key={x} transform={`translate(${x} ${y}) scale(${size})`} fill={color}>
        <ellipse cy="1" rx="8" ry="3" fill="#0c0912" opacity="0.5" />
        <path d="M-5 0L-3 -13H3L5 0z" />
        <circle cy="-16.5" r="3.6" />
      </g>
    ))}
  </svg>
);

/** A boss, and somebody who may not come along. */
export const PuzzlePreview = () => (
  <div className="puzzle-of">
    <Portrait file={null} sign="skull" of="elementalist" />
    <span>
      {["warrior", "ranger", "monk", "assassin"].map((it) => (
        <span key={it} className={it === "monk" ? "is-out" : undefined}>
          <ClassTile of={it} />
        </span>
      ))}
    </span>
  </div>
);

const RATED = [5, 5, 4, 4];
export const StarsPreview = () => (
  <div className="rated">
    {RATED.map((stars, at) => (
      <span key={at}>
        {[1, 2, 3, 4, 5].map((it) => (
          <span key={it} className={it <= stars ? "is-on" : undefined}>
            <Sign of="star" size={18} />
          </span>
        ))}
      </span>
    ))}
  </div>
);

const LISTS: [name: string, of: string[]][] = [
  ["All of Cantha", ["mesmer", "necromancer", "ritualist"]],
  ["For beginners", ["warrior", "monk", "ranger"]],
  ["The fastest", ["dervish", "paragon", "assassin"]],
];

/** Lists as somebody could make them. */
export const ListsPreview = () => (
  <div className="lists-of">
    {LISTS.map(([name, of]) => (
      <span key={name}>
        <Sign of="stack" size={15} />
        <b>{name}</b>
        <Classes of={of} />
      </span>
    ))}
  </div>
);

const HERO_TEAMS: [name: string, of: string[]][] = [
  ["Mesmerway", ["mesmer", "mesmer", "ritualist"]],
  ["Discordway", ["necromancer", "necromancer", "monk"]],
  ["Jagged Bombers", ["ritualist", "necromancer"]],
];

/** Heroes as somebody could share them. */
export const HeroTeamsPreview = () => (
  <div className="lists-of">
    {HERO_TEAMS.map(([name, of]) => (
      <span key={name}>
        <Sign of="shield" size={15} />
        <b>{name}</b>
        <Classes of={of} />
      </span>
    ))}
  </div>
);

const TRIPS: [name: string, maps: number, time: string][] = [["Mantids", 1, "90 s"], ["Vaettirs", 3, "40 min"], ["Raptors", 1, "80 s"], ["Voltaic", 2, "16 min"]];

/** Some of our bots, with a dot for each map that they go over. */
export const TripsPreview = () => (
  <div className="trips">
    {TRIPS.map(([name, maps, time]) => (
      <span key={name}>
        <b>{name}</b>
        <i>
          {Array.from({ length: maps }, (_, at) => (
            <span key={at} />
          ))}
        </i>
        <small>{time}</small>
      </span>
    ))}
  </div>
);

const STORY: [number: number, name: string, isMission?: true][] = [[14, "Mayhem in the Market"], [15, "Welcome to Cantha"], [16, "Vizunah Square", true], [17, "Finding The Oracle"], [18, "Closer to the Stars"], [19, "Nahpui Quarter", true]];

/** Some steps of Factions, with a flag at the missions. */
export const StoryPreview = () => (
  <div className="story-steps">
    {STORY.map(([number, name, isMission]) => (
      <span key={number}>
        <i>{number}</i>
        <b>{name}</b>
        {isMission && <Sign of="flag" size={15} />}
      </span>
    ))}
  </div>
);

const CLASSES = ["ranger", "assassin", "monk", "necromancer", "warrior", "elementalist"];
const ITEMS: [name: string, kind: string | null][] = [["Plague Idol", null], ["Jade Bracelet", null], ["Sapphire", "rare material"], ["Warden Horn", null], ["Naga Skin", null], ["Putrid Cyst", null]];
const PETS = ["cat", "bird", "reptile", "bear", "wolf-or-dog", "rat-or-boar"];
const NPCS: [kind: string, sign: Glyph][] = [["collector", "swap"], ["merchant", "bag"], ["weapons", "swords"], ["armor", "cloth"], ["dyes", "flesh"], ["materials", "gem"]];

const QUESTS: [kind: string, sign: Glyph][] = [["quest-main", "quest"], ["quest-mission", "flag"], ["quest-side", "quest"], ["reward-gold", "coins"], ["reward-experience", "spark"], ["reward-hero", "team"]];

const tilesOf = (all: [kind: string, sign: Glyph][]) =>
  all.map(([kind, sign]) => (
    <span key={kind} className={`npc-tile is-${kind}`}>
      <Sign of={sign} />
    </span>
  ));

/** A few symbols of what each part of the database has. */
export const SYMBOLS: Partial<Record<ToolKey, () => ReactNode>> = {
  foes: () => CLASSES.map((it) => <ClassTile key={it} of={it} />),
  items: () => ITEMS.map(([name, kind]) => <ItemTile key={name} name={name} kind={kind} />),
  pets: () =>
    PETS.map((it) => (
      <span key={it} className={`pet-tile is-${it}`}>
        <Portrait file={null} sign="paw" />
      </span>
    )),
  npcs: () => tilesOf(NPCS),
  quests: () => tilesOf(QUESTS),
};
