// The bar at the top of every page: all tools, the map and the mode, the team, and the search. On a phone it opens as a menu.

import { useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { createRoot } from "react-dom/client";
import "./bar.css";
import { me } from "../account/me";
import { mayWatch } from "../cinema/film";
import type { Found, MapOf } from "./data";
import type { Glyph } from "./glyphs";
import { load } from "./load";
import { LoadingPart } from "./loading";
import { linkTo, nameOfMap, openTeam, savedTeams, setNow, useNow, type Mode } from "./now";
import { GROUPS, type ToolKey } from "./pages";
import { addressOf, ALL_KINDS, find, HINT } from "./search";
import { Sign } from "./ui";

export const SIGNS: Record<ToolKey, Glyph> = {
  "build-editor": "team",
  "team-finder": "cup",
  "map-viewer": "map",
  "route-planner": "route",
  "vanquish-guide": "book",
  "farm-finder": "coins",
  progress: "ticks",
  today: "clock",
  leaderboard: "podium",
  routes: "flag",
  teams: "star",
  collections: "stack",
  campaign: "book",
  foes: "skull",
  items: "bag",
  pets: "paw",
  npcs: "user",
  quests: "quest",
};

const initial = (name: string) => [...name][0]?.toUpperCase() ?? "";

const Mark = ({ size }: { size: number }) => (
  <svg width={size} height={size} viewBox="0 0 32 32" aria-hidden="true">
    <rect width="32" height="32" rx="6" fill="#3a3348" />
    <path d="M6 10h8v12H6z" fill="#6fd6bb" />
    <path d="M18 10h8v12h-8z" fill="#e9b949" />
  </svg>
);

/** What each page tells the bar. */
export interface BarProps {
  /** Missing on the start page. */
  at?: ToolKey;
  /** What a page does with another map. Without it, only the pages that are opened next know. */
  choose?: (map: MapOf | null, mode: Mode) => void;
  /** Pages that go on with a team show its name. `null` is the one that is open in the build editor. */
  team?: { name: string; pick: (saved: string | null) => void } | undefined;
}

/** Not a tool of everybody: src/cinema/film.ts says who may see it. */
const CINEMA = { href: "/cinema", name: "Cinema", group: "Community" };

const SEARCH = "site-search";
/** Opens the search from somewhere else on the page. */
export const openSearch = () => dispatchEvent(new Event(SEARCH));
const MAPS = "site-maps";
/** Opens the list of maps from somewhere else on the page. */
export const openMaps = () => dispatchEvent(new Event(MAPS));

/** All maps, as soon as they are there. */
export function useMaps(): MapOf[] | null {
  const [maps, setMaps] = useState<MapOf[] | null>(null);
  useEffect(() => void load("maps").then((it) => setMaps(it.maps), () => setMaps([])), []);
  return maps;
}

export function Bar({ at, choose, team }: BarProps) {
  const now = useNow();
  const maps = useMaps();
  const [shown, show] = useState<"menu" | "map" | "team" | "search" | null>(null);
  const map = maps?.find((it) => it.slug === now.map) ?? null;
  const change = (map: MapOf | null, mode: Mode) => {
    setNow({ map: map?.slug ?? null, mode });
    choose?.(map, mode);
  };
  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      if (event.key.toLowerCase() !== "k" || !(event.ctrlKey || event.metaKey)) return;
      event.preventDefault();
      show("search");
    };
    const open = () => show("search");
    const pick = () => show("map");
    addEventListener("keydown", press);
    addEventListener(SEARCH, open);
    addEventListener(MAPS, pick);
    return () => {
      removeEventListener("keydown", press);
      removeEventListener(SEARCH, open);
      removeEventListener(MAPS, pick);
    };
  }, []);

  const tool = GROUPS.flatMap((it) => it.tools).find((it) => it.key === at);
  const ofMap = map ? `${nameOfMap(map)}, ${now.mode}` : "Choose a map";
  const close = () => show(null);
  const { user, ways } = me();
  const hasAccounts = user !== null || ways.email;
  const withCinema = (group: string) => mayWatch(user) && group === CINEMA.group;
  return (
    <header className="site-bar">
      <a className="site-home" href="/">
        <Mark size={24} />
        Rust4GW
      </a>
      <nav aria-label="Tools">
        {GROUPS.map(({ name, tools }) => (
          <div key={name} className={tools.some((it) => it.key === at) ? "site-group is-here" : "site-group"}>
            {/* With less room the tools are below this, and open when somebody points at it or gets there with the keyboard */}
            <span data-at={tools.find((it) => it.key === at)?.name} onClick={(event) => event.currentTarget.parentElement?.querySelector("a")?.focus()}>
              {name}
            </span>
            <div>
              {tools.map((it) => (
                <a key={it.key} href={linkTo(it.key, null)} aria-current={it.key === at ? "page" : undefined}>
                  {it.name}
                </a>
              ))}
              {withCinema(name) && <a href={CINEMA.href}>{CINEMA.name}</a>}
            </div>
          </div>
        ))}
      </nav>
      <button type="button" className="site-short" aria-haspopup="dialog" onClick={() => show("menu")}>
        <Mark size={28} />
        {tool?.name ?? "Rust4GW"}
        <Sign of="down" size={15} />
      </button>
      <span className="site-gap" />
      <button type="button" className="site-pick" aria-haspopup="dialog" onClick={() => show("map")}>
        <Sign of="map" size={14} />
        <span>{ofMap}</span>
        <Sign of="down" size={13} />
      </button>
      {team && (
        <button type="button" className="site-pick" aria-haspopup="dialog" onClick={() => show("team")}>
          <Sign of="team" size={14} />
          <span>{team.name}</span>
          <Sign of="down" size={13} />
        </button>
      )}
      <button type="button" className="site-find" aria-label={HINT} title={`${HINT} (Ctrl K)`} onClick={() => show("search")}>
        <Sign of="search" size={16} />
      </button>
      {hasAccounts && (
        <a className={user ? "site-user is-in" : "site-user"} href="/account" aria-label={user ? `Your account, ${user.name}` : "Sign in"} title={user ? user.name : "Sign in"}>
          {user ? initial(user.name) : <Sign of="user" size={16} />}
        </a>
      )}

      <Dialog isOpen={shown === "menu"} close={close} label="Menu" kind="site-menu">
        <div className="site-menu-top">
          <Mark size={28} />
          <b>Rust4GW</b>
          <button type="button" aria-label="Close" onClick={close}>
            <Sign of="close" size={18} />
          </button>
        </div>
        <button
          type="button"
          className="site-field"
          onClick={() => show("search")}
        >
          <Sign of="search" size={18} />
          {HINT}
        </button>
        <a className="site-line" href="/" aria-current={at === undefined ? "page" : undefined}>
          Start page
        </a>
        {GROUPS.map(({ name, tools }) => (
          <div key={name}>
            <h2>{name}</h2>
            <div className="site-tools">
              {tools.map((it) => (
                <a key={it.key} className="site-line" href={linkTo(it.key, null)} aria-current={it.key === at ? "page" : undefined}>
                  <Sign of={SIGNS[it.key]} size={18} />
                  {it.name}
                </a>
              ))}
              {withCinema(name) && (
                <a className="site-line" href={CINEMA.href}>
                  <Sign of="play" size={18} />
                  {CINEMA.name}
                </a>
              )}
            </div>
          </div>
        ))}
        <div className="site-now">
          <button
            type="button"
            onClick={() => show("map")}
          >
            <span>Map</span>
            <b>{map ? ofMap : "None"}</b>
            <i>Change</i>
          </button>
          {team ? (
            <button type="button" onClick={() => show("team")}>
              <span>Team</span>
              <b>{team.name}</b>
              <i>Change</i>
            </button>
          ) : (
            <a href="/build-editor">
              <span>Team</span>
              <b>{openTeam() ?? "None"}</b>
              <i>Change</i>
            </a>
          )}
        </div>
      </Dialog>
      <Dialog isOpen={shown === "map"} close={close} label="Map" kind="site-search">
        <MapPicker
          maps={maps}
          map={map}
          mode={now.mode}
          change={(map, mode, isDone) => {
            change(map, mode);
            if (isDone) close();
          }}
        />
      </Dialog>
      {team && (
        <Dialog isOpen={shown === "team"} close={close} label="Team" kind="site-search">
          <Teams {...team} close={close} />
        </Dialog>
      )}
      <Dialog isOpen={shown === "search"} close={close} label="Search" kind="site-search">
        <Search />
      </Dialog>
    </header>
  );
}

/** Closes with a click beside it or Escape. What is inside begins anew each time it opens. */
function Dialog(props: { isOpen: boolean; close: () => void; label: string; kind: string; children: ReactNode }) {
  const box = useRef<HTMLDialogElement>(null);
  const { isOpen } = props;
  useLayoutEffect(() => {
    if (isOpen) box.current?.showModal();
    else box.current?.close();
  }, [isOpen]);
  return (
    <dialog
      ref={box}
      className={props.kind}
      aria-label={props.label}
      onClose={props.close}
      onClick={(event) => {
        if (event.target === event.currentTarget) props.close();
      }}
    >
      {isOpen && <div className="site-inside">{props.children}</div>}
    </dialog>
  );
}

/** A field with a list below it. The arrow keys go through the list, and Enter opens what is chosen. */
function Finder<T>(props: {
  label: string;
  hint: string;
  results: (text: string) => { key: string; it: T; name: string; about: string }[];
  open: (it: T) => void;
  link?: (it: T) => string;
  empty: (text: string) => ReactNode;
  children?: ReactNode;
}) {
  const [text, setText] = useState("");
  const [chosen, setChosen] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const found = useMemo(() => props.results(text), [text, props.results]);
  useEffect(() => input.current?.focus(), []);
  useEffect(() => list.current?.querySelector("[aria-current]")?.scrollIntoView({ block: "nearest" }), [chosen]);
  const at = Math.min(chosen, found.length - 1);
  return (
    <>
      <label className="site-field">
        <Sign of="search" size={18} />
        <input
          ref={input}
          type="search"
          aria-label={props.label}
          placeholder={props.hint}
          autoComplete="off"
          spellCheck={false}
          value={text}
          onInput={(event) => {
            setText(event.currentTarget.value);
            setChosen(0);
          }}
          onKeyDown={(event) => {
            const step = event.key === "ArrowDown" ? 1 : event.key === "ArrowUp" ? -1 : 0;
            if (step !== 0) {
              event.preventDefault();
              setChosen(Math.max(0, Math.min(found.length - 1, at + step)));
            }
            const own = found[at];
            if (event.key === "Enter" && own) {
              event.preventDefault();
              props.open(own.it);
            }
          }}
        />
      </label>
      {props.children}
      {found.length === 0 && <div className="site-empty">{props.empty(text)}</div>}
      <ul ref={list}>
        {found.map(({ key, it, name, about }, index) => {
          const inside = (
            <>
              <b>{name}</b>
              <span>{about}</span>
            </>
          );
          const current = index === at ? ("true" as const) : undefined;
          return (
            <li key={key}>
              {props.link ? (
                <a href={props.link(it)} aria-current={current}>
                  {inside}
                </a>
              ) : (
                <button type="button" aria-current={current} onClick={() => props.open(it)}>
                  {inside}
                </button>
              )}
            </li>
          );
        })}
      </ul>
    </>
  );
}

const MOST_FOUND = 40;

function Search() {
  const [names, setNames] = useState<Found[] | null>(null);
  const [failed, setFailed] = useState("");
  useEffect(() => void load("names").then(setNames, (error: unknown) => setFailed(String(error))), []);
  const results = useMemo(
    () => (text: string) =>
      find(names ?? [], text, MOST_FOUND).map((it) => ({ key: `${it[0]} ${it[1]}`, it, name: it[2], about: it[3] })),
    [names],
  );
  const empty = (text: string) => {
    if (failed) return `The names could not be loaded. ${failed}`;
    if (text.trim().length < 2) return `${ALL_KINDS}: write at least two letters.`;
    return names ? `Nothing is called "${text}".` : <LoadingPart what="Loading the names" />;
  };
  return (
    <Finder
      label="Search"
      hint={HINT}
      results={results}
      open={(it) => location.assign(addressOf(it))}
      link={addressOf}
      empty={empty}
    />
  );
}

function MapPicker(props: { maps: MapOf[] | null; map: MapOf | null; mode: Mode; change: (map: MapOf | null, mode: Mode, isDone: boolean) => void }) {
  const { map, mode, change } = props;
  const maps = props.maps ?? [];
  const results = useMemo(
    () => (text: string) => {
      const wanted = text.trim().toLowerCase();
      const foes = (it: MapOf) => it.foes[mode];
      return maps
        .filter((it) => it.name.toLowerCase().includes(wanted) || it.region?.toLowerCase().includes(wanted) || String(it.id) === wanted)
        .sort((a, b) => Number(foes(b) > 0) - Number(foes(a) > 0) || a.name.localeCompare(b.name))
        .slice(0, 80)
        .map((it) => ({
          key: String(it.id),
          it,
          name: nameOfMap(it),
          about: [it.region, foes(it) > 0 ? `${foes(it)} foes` : ""].filter(Boolean).join(", "),
        }));
    },
    [props.maps, mode],
  );
  return (
    <Finder label="Find a map" hint="Name of a map or a region" results={results} open={(it) => change(it, mode, true)} empty={() => (props.maps === null ? <LoadingPart what="Loading the maps" /> : maps.length === 0 ? "The maps could not be loaded." : "No map is called so.")}>
      <div className="site-modes" role="group" aria-label="Mode">
        {(["normal", "hard"] as const).map((it) => (
          <button key={it} type="button" aria-pressed={it === mode} onClick={() => change(map, it, false)}>
            {it === "hard" ? "Hard mode" : "Normal mode"}
          </button>
        ))}
        {map && (
          <button type="button" onClick={() => change(null, mode, true)}>
            No map
          </button>
        )}
      </div>
    </Finder>
  );
}

/** The saved teams to take along. */
function Teams({ name, pick, close }: NonNullable<BarProps["team"]> & { close: () => void }) {
  const inEditor = openTeam();
  const line = (saved: string | null, text: string, about?: string) => (
    <li key={saved}>
      <button
        type="button"
        aria-current={text === name ? "true" : undefined}
        onClick={() => {
          pick(saved);
          close();
        }}
      >
        <b>{text}</b>
        {about && <span>{about}</span>}
      </button>
    </li>
  );
  return (
    <>
      <p className="site-empty">Take another team along. Teams that you save in the build editor are here.</p>
      <ul>
        {inEditor && line(null, inEditor, "Open in the build editor")}
        {savedTeams().map((it) => line(it.name, it.name))}
        <li>
          <a href="/build-editor">
            <b>Open the build editor</b>
          </a>
        </li>
      </ul>
    </>
  );
}

/** For the map viewer, which is not made of components. */
export function putBar(place: Element, props: BarProps) {
  createRoot(place).render(<Bar {...props} />);
}
