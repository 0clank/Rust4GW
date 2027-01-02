// The page: the team as a table, and below it the skills, the chosen member and its gear. The simulation takes the place of all that.
// A phone shows one of these at a time.

import { useEffect, useMemo, useRef, useState } from "react";
import { Field, LongField } from "../site/field";
import { useArrived } from "../site/arrived";
import { examples } from "./examples";
import { nameOfPlace } from "./places";
import { loadPresets } from "./presets";
import { Library } from "./library";
import { linkTo, readLink, type Shared } from "./link";
import type { Game } from "./numbers";
import { Party } from "./party";
import { OneMember } from "./member";
import { Setup, Simulation, useSimulations, WarningList } from "./simulation";
import { warningsOf, type Warnings as WarningsOf } from "./rules";
import { SkillList } from "./skills";
import { forgetTeam, keepOpen, keepOrder, lastOrder, SAVED, savedTeams, saveTeam } from "./store";
import { Supplies, Used } from "./supplies";
import { newTeam, readTeam, SLOTS, type Member, type Team } from "./team";
import { closeHint, HintLayer, Icon, Menu, useNarrow } from "./ui";
import { candidates, knownTeam } from "../measured/known";
import { Bar, useMaps } from "../site/bar";
import { slugOf, type MapOf } from "../site/data";
import { linkTo as linkToPage, nameOfMap, readNow, remember, setAddress, setNow, type Mode } from "../site/now";
import { Sign } from "../site/ui";
import { buildOf, nameFor, readBuild, teamWith } from "../shared/builds";
import { askOne, countCopy } from "../shared/calls";
import { Publish } from "../shared/publish";
import { isBuild, type BuildKind, type SharedOne } from "../shared/shared";

/** What a phone shows. With more room, only the supplies and the simulation make a difference. */
const VIEWS = { party: "Team", skills: "Skills", member: "Gear", supplies: "Buffs", simulation: "Results" } as const;
type View = keyof typeof VIEWS;

const MOST_UNDONE = 100;

interface History {
  before: Team[];
  now: Team;
  after: Team[];
}

export function App({ game, first }: { game: Game; first: Team | null }) {
  // The others are for trying the simulation on the own computer, and not for visitors of a server
  const all = useMemo(() => examples(game).slice(0, import.meta.env.PROD ? 1 : undefined), [game]);
  const [{ before, now: team, after }, setHistory] = useState<History>(() => ({
    before: [],
    now: first ?? all[0]!.team,
    after: [],
  }));
  const [view, setView] = useState<View>("party");
  const [chosen, setChosen] = useState(0);
  const [slot, setSlot] = useState(0);
  const [said, setSaid] = useState("");
  const [saved, setSaved] = useState(() => savedTeams(game.basics));
  useArrived(SAVED, () => setSaved(savedTeams(game.basics)));
  const dialog = useRef<HTMLDialogElement>(null);
  const library = useRef<HTMLDialogElement>(null);
  const file = useRef<HTMLInputElement>(null);
  const [isLibraryOpen, setLibraryOpen] = useState(false);
  const [isPublishing, setPublishing] = useState(false);
  /** The member whose build somebody shows to everybody. */
  const [published, publish] = useState<Member | null>(null);
  const simulations = useSimulations(game);
  const [{ runs, seed, isFilmed }, setOrder] = useState(lastOrder);
  const setRuns = (runs: number) => setOrder((it) => ({ ...it, runs }));
  const setSeed = (seed: number) => setOrder((it) => ({ ...it, seed }));
  useEffect(() => void keepOrder({ runs, seed, isFilmed }), [runs, seed, isFilmed]);
  /** The simulation that is shown, or nothing for the newest one. */
  const [shown, setShown] = useState<number | null>(null);
  const isNarrow = useNarrow();

  const change = (next: Team) =>
    setHistory((it) => ({ before: [...it.before, it.now].slice(-MOST_UNDONE), now: next, after: [] }));
  const undo = () =>
    setHistory((it) => {
      const last = it.before.at(-1);
      return last ? { before: it.before.slice(0, -1), now: last, after: [it.now, ...it.after] } : it;
    });
  const redo = () =>
    setHistory((it) => {
      const [next, ...others] = it.after;
      return next ? { before: [...it.before, it.now], now: next, after: others } : it;
    });
  const open = (next: Team) => {
    change(next);
    setView("party");
    setChosen(0);
    setSlot(0);
    dialog.current?.close();
    library.current?.close();
  };
  const play = (team: Team, runs: number, seed: number) => {
    setShown(null);
    setView("simulation");
    simulations.start(team, { runs, seed, isFilmed });
    remember({ tool: "build-editor", title: team.name, note: `build editor, simulated on ${nameOfPlace(game, team)}`, link: "/build-editor" });
  };
  const simulate = () => {
    if (!simulations.running) play(team, runs, seed);
  };
  const save = () => {
    const all = saveTeam(game.basics, team);
    if (!all) return setSaid(`${team.name} could not be saved, because this browser keeps nothing. Copy its link instead.`);
    setSaved(all);
    setSaid(`${team.name} is saved in this browser.`);
    remember({ tool: "build-editor", title: team.name, note: "build editor, saved", link: "/build-editor" });
  };

  useEffect(() => void keepOpen(team), [team]);
  useEffect(() => {
    const openLink = async () => {
      const shared = await readLink(game, location.hash);
      if (!shared) return;
      // Otherwise it would come back with every reload, instead of what was changed
      history.replaceState(null, "", location.pathname);
      if (shared === "broken") return setSaid("The link does not hold a team that can be read.");
      const { team, simulation } = shared;
      open(team);
      if (!simulation) return;
      setRuns(simulation.runs);
      setSeed(simulation.seed);
      play(team, simulation.runs, simulation.seed);
      setSaid("This simulation was shared with you, and is played again now. Undo brings back the team that was open before.");
    };
    const read = () => void openLink();
    read();
    addEventListener("hashchange", read);
    return () => removeEventListener("hashchange", read);
  }, []);
  useEffect(() => {
    if (!said) return;
    const timer = setTimeout(() => setSaid(""), 6_000);
    return () => clearTimeout(timer);
  }, [said]);

  // On a phone each part begins at its top
  const page = useRef<HTMLElement>(null);
  useEffect(() => {
    page.current?.scrollTo(0, 0);
    closeHint();
  }, [view]);

  const at = Math.min(chosen, team.members.length - 1);
  const member = team.members[at]!;
  const taken = new Set(team.members.map((it) => it.hero));
  const free = game.facts.heroes.filter((it) => !taken.has(it.id));
  const isEditing = view !== "simulation";
  const saving = saved.find((it) => it.name === team.name);
  const isSaved = useMemo(() => saving !== undefined && JSON.stringify(saving) === JSON.stringify(team), [saving, team]);

  const press = useRef((_: KeyboardEvent) => {});
  press.current = (event) => {
    if (document.querySelector("dialog[open]")) return;
    const { target } = event;
    const isWriting =
      target instanceof HTMLTextAreaElement || (target instanceof HTMLInputElement && !["checkbox", "range"].includes(target.type));
    const key = event.key.toLowerCase();
    const digit = Number(/^(?:Digit|Numpad)([1-8])$/.exec(event.code)?.[1] ?? 0);
    if (event.ctrlKey || event.metaKey) {
      if (key === "s") save();
      else if (key === "enter") simulate();
      else if (isWriting) return;
      else if (key === "z") (event.shiftKey ? redo : undo)();
      else if (key === "y") redo();
      else return;
    } else if (isWriting || !isEditing || digit === 0) return;
    else if (event.altKey) {
      if (digit > team.members.length) return;
      setChosen(digit - 1);
    } else if (digit <= SLOTS) setSlot(digit - 1);
    event.preventDefault();
  };
  useEffect(() => {
    const hear = (event: KeyboardEvent) => press.current(event);
    addEventListener("keydown", hear);
    return () => removeEventListener("keydown", hear);
  }, []);

  const copyLink = async (shared: Shared) => {
    const link = `${location.origin}${location.pathname}${await linkTo(game, shared)}`;
    try {
      await navigator.clipboard.writeText(link);
      const what = shared.simulation ? "Whoever opens it sees these runs played again." : "It works in every build editor.";
      setSaid(`The link is copied. ${what}`);
    } catch {
      setSaid("The browser did not let the link be copied.");
    }
  };
  const download = () => {
    const link = document.createElement("a");
    link.href = URL.createObjectURL(new Blob([JSON.stringify(team, null, 2)], { type: "application/json" }));
    link.download = `${team.name.replace(/[^\w -]+/g, "").trim() || "team"}.json`;
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 1_000);
  };
  const upload = async (file: File | undefined) => {
    if (!file) return;
    let read: Team | null = null;
    try {
      read = readTeam(game.basics, JSON.parse(await file.text()));
    } catch {
      // It is said below
    }
    if (read) open(read);
    else setSaid(`${file.name} is no team of the build editor.`);
  };

  // The bar and the other pages have the map that the team plays on
  const maps = useMaps();
  const choose = (map: MapOf | null, mode: Mode) => {
    const isPlayed = map !== null && game.facts.maps.some((it) => it.id === map.id);
    if (map && !isPlayed) setSaid(`${nameOfMap(map)} cannot be simulated yet.`);
    change(isPlayed && map.id !== team.map ? { ...team, map: map.id, farm: null, mode } : { ...team, mode });
  };
  // "Give it to my team" on the page of a pet
  useEffect(() => {
    const asked = new URLSearchParams(location.search).get("pet");
    const pet = game.facts.animals.find((it) => slugOf(it.name) === asked);
    setAddress({ pet: null });
    if (!pet) return;
    const owners = team.members.filter((it) => game.petOf(it));
    if (owners.length === 0) return setSaid(`Nobody in this team has a pet. Put Charm Animal or Comfort Animal on a bar first, then choose the ${pet.name} in the gear.`);
    change({ ...team, members: team.members.map((it) => (owners.includes(it) ? { ...it, pet: { ...it.pet, kind: pet.name } } : it)) });
    const names = owners.map((it) => (it === team.members[0] ? "You" : it.name));
    setSaid(`${names.join(" and ")} ${names.length === 1 && names[0] !== "You" ? "has" : "have"} the ${pet.name} now.`);
  }, []);
  // A build that somebody shares: shared/build.tsx
  useEffect(() => {
    const asked = new URLSearchParams(location.search);
    const [id, on] = [asked.get("build"), asked.get("on")];
    setAddress({ build: null, on: null });
    if (id === null) return;
    const put = async () => {
      const one = JSON.parse(await askOne({ data: { id } })) as SharedOne | null;
      const build = one && isBuild(one.kind) ? readBuild(game, one.content, one.kind) : null;
      if (!one || !isBuild(one.kind) || !build) return setSaid("This build is not there any more.");
      const hero = on === null || on === "you" ? null : Number(on);
      const next = teamWith(game, team, build, one.kind, hero);
      if (!next) return setSaid(`Nobody in this team can play ${build.name}.`);
      change(next.team);
      setChosen(next.at);
      setSlot(0);
      setSaid(hero === null ? `You play ${build.name} now. Undo brings back what you had.` : `${next.team.members[next.at]!.name} plays ${build.name} now. Undo brings back the team from before.`);
      await countCopy({ data: { id } });
    };
    put().catch(() => setSaid("The build could not be loaded. Is the internet connection gone?"));
  }, []);
  // The map of another page, and maybe a team of the vanquish guide or the team finder: measured/links.ts
  useEffect(() => {
    if (!maps) return;
    const asked = new URLSearchParams(location.search);
    const [key, members] = [asked.get("known"), asked.get("members")?.split(".").map(Number) ?? null];
    const map = maps.find((it) => it.slug === asked.get("map"));
    if (key === null && !map) return;
    history.replaceState(null, "", location.pathname + location.hash);
    if (key === null) return choose(map!, readNow().mode);
    const openKnown = async () => {
      const presets = await loadPresets();
      const place = game.facts.maps.find((it) => it.id === map?.id)?.id ?? team.map;
      const found = knownTeam(candidates(game, presets, place), key, members);
      if (!found) return setSaid("This team is not there any more.");
      open(found);
      setSaid(`${found.name} is open. Undo brings back the team from before.`);
    };
    openKnown().catch(() => setSaid("The team could not be loaded. Is the internet connection gone?"));
  }, [maps]);
  useEffect(() => {
    const map = maps?.find((it) => it.id === team.map);
    if (map) setNow({ map: map.slug, mode: team.mode });
  }, [maps, team.map, team.mode]);

  const put = (index: number, next: Member) => change({ ...team, members: team.members.map((it, own) => (own === index ? next : it)) });

  const presets = () => {
    setLibraryOpen(true);
    library.current?.showModal();
  };
  const session = simulations.sessions.find((it) => it.number === shown) ?? simulations.sessions[0];
  const share = () =>
    void copyLink(
      isEditing || !session ? { team, simulation: null } : { team: session.team, simulation: { runs: session.wanted, seed: session.first } },
    );
  const warnings = useMemo(() => warningsOf(game, team), [game, team]);
  const setup = <Setup game={game} team={team} change={change} runs={runs} setRuns={setRuns} seed={seed} setSeed={setSeed} say={setSaid} />;
  const steps = (
    <>
      <button type="button" className="icon-only" aria-label="Undo" title="Undo" disabled={before.length === 0} onClick={undo}>
        <Icon of="undo" />
      </button>
      <button type="button" className="icon-only" aria-label="Redo" title="Redo" disabled={after.length === 0} onClick={redo}>
        <Icon of="redo" />
      </button>
    </>
  );
  // What the other pages can do for this team
  const others = (
    <>
      <a className="button to-page" href={linkToPage("team-finder", null, { map: maps?.find((it) => it.id === team.map)?.slug, mode: team.mode })} title="Find a better team">
        <Sign of="cup" />
        <span>Find a better team</span>
      </a>
      <a className="button to-page" href={linkToPage("foes", null, { elite: "my-team", mode: "hard" })} title="Where to get the elites">
        <Sign of="search" />
        <span>Where to get the elites</span>
      </a>
      <a className="button to-page" href={linkToPage("shopping-list", null)} title="Shopping list">
        <Sign of="cart" />
        <span>Shopping list</span>
      </a>
    </>
  );
  const files = (
    <>
      <button type="button" onClick={download}>
        Download this team
      </button>
      <button type="button" onClick={() => file.current?.click()}>
        Open a downloaded team
      </button>
    </>
  );
  const record = (
    <button
      type="button"
      className="record"
      role="switch"
      aria-checked={isFilmed}
      aria-label="Record in 3D"
      title="Records the next simulations, so that you can watch them in 3D. It is a little more work for your computer"
      onClick={() => setOrder((it) => ({ ...it, isFilmed: !it.isFilmed }))}
    >
      <span className="switch" aria-hidden="true" />
      <span className="long">Record in</span>
      3D
    </button>
  );
  const act = (
    <button type="button" className="act" disabled={simulations.running} onClick={simulate}>
      <Icon of="play" />
      {simulations.running ? "Simulating" : "Simulate"}
    </button>
  );

  return (
    <>
      <Bar at="build-editor" choose={choose} />
      <div
        className="app"
        data-view={view}
        onClick={(event) => {
          // Space plays a run. A button that was clicked with the mouse would take it, and one that was pressed with a key may
          if (!isEditing && event.detail > 0 && document.activeElement instanceof HTMLButtonElement) document.activeElement.blur();
        }}
      >
        <header className="top">
          <h1 className="unseen">Build editor</h1>
          <label className="teamname">
            <span className="unseen">Name of the team</span>
            <Field value={team.name} write={(text) => change({ ...team, name: text.trim() || "Team" })} />
          </label>
          {isNarrow ? (
            <>
              {steps}
              <Menu button={<Icon of="menu" />} label="More" kind="icon-only">
                <button type="button" onClick={() => dialog.current?.showModal()}>
                  Open
                </button>
                <button type="button" onClick={presets}>
                  Presets
                </button>
                <button type="button" onClick={save}>
                  Save
                </button>
                <button type="button" onClick={share}>
                  {isEditing ? "Copy link" : "Copy link to this simulation"}
                </button>
                <button type="button" onClick={() => setPublishing(true)}>
                  Share with everybody
                </button>
                {files}
                {others}
              </Menu>
              {record}
              {act}
            </>
          ) : isEditing ? (
            <>
              <button type="button" onClick={() => dialog.current?.showModal()}>
                Open
              </button>
              <button type="button" onClick={presets}>
                Presets
              </button>
              {steps}
              <button type="button" onClick={save}>
                <Icon of="save" />
                Save
              </button>
              <button type="button" onClick={share}>
                <Icon of="link" />
                Copy link
              </button>
              <button type="button" title="Show this team to everybody" onClick={() => setPublishing(true)}>
                <Sign of="star" size={15} />
                Share
              </button>
              <Menu
                button={
                  <>
                    <Icon of="file" />
                    File
                  </>
                }
              >
                {files}
              </Menu>
              {others}
              <span className="gap" />
              <Warnings warnings={warnings} />
              <Menu
                stays
                kind="field"
                button={
                  <>
                    {nameOfPlace(game, team)}, {team.mode} mode, {runs === 1 ? "1 run" : `${runs} runs`}
                    <Icon of="down" />
                  </>
                }
              >
                {setup}
              </Menu>
              {session && (
                <button type="button" title="Show the last simulations again" onClick={() => setView("simulation")}>
                  Results
                </button>
              )}
              {record}
              {act}
            </>
          ) : (
            <>
              <button type="button" onClick={() => setView("party")}>
                <Icon of="back" />
                Edit the team
              </button>
              <span className="gap" />
              {setup}
              {record}
              {act}
              <button type="button" onClick={share}>
                <Icon of="link" />
                Copy link
              </button>
            </>
          )}
        </header>
        {isPublishing && <Publish kind="team" name={team.name} content={() => team} close={() => setPublishing(false)} />}
        {published && (
          <Publish kind={kindOf(published)} name={nameFor(game, published)} isUnnamed content={(name) => buildOf(name, "", published, kindOf(published))} close={() => publish(null)} />
        )}
        {said && (
          <p className="said" role="status">
            {said}
          </p>
        )}
        {isEditing ? (
          <main className="edit" ref={page}>
            <Party
              game={game}
              team={team}
              at={at}
              slot={slot}
              free={free}
              change={change}
              choose={(index, slot) => {
                setChosen(index);
                if (slot === undefined) return;
                setSlot(slot);
                // Its skills are not beside the team there
                if (isNarrow) setView("skills");
              }}
              preset={(index) => {
                setChosen(index);
                presets();
              }}
              share={(index) => publish(team.members[index]!)}
              say={setSaid}
            />
            {view === "supplies" ? (
              <Supplies game={game} team={team} change={change} close={() => setView("party")} />
            ) : (
              <SkillList
                game={game}
                team={team}
                member={member}
                at={at}
                numbers={game.numbers(team, member)}
                slot={slot}
                change={(next) => put(at, next)}
                choose={(slot, index) => {
                  setSlot(slot);
                  if (index !== undefined) setChosen(index);
                }}
              />
            )}
            <div className="side">
              <OneMember
                key={member.hero ?? "you"}
                game={game}
                team={team}
                at={at}
                free={free}
                choose={setChosen}
                change={(next) => put(at, next)}
              />
              <Used game={game} team={team} change={change} edit={() => setView("supplies")} />
              <section className="pane notes">
                <div className="head">
                  <h2 id="notes">Notes</h2>
                </div>
                <LongField
                  rows={3}
                  aria-labelledby="notes"
                  placeholder="What this team is for"
                  value={team.notes}
                  write={(notes) => change({ ...team, notes })}
                />
              </section>
            </div>
          </main>
        ) : (
          <Simulation
            game={game}
            team={team}
            simulations={simulations}
            session={session}
            show={setShown}
            open={open}
            setup={isNarrow && setup}
            warnings={warnings}
            isFilmed={isFilmed}
          />
        )}
        {isNarrow && (
          <nav className="tabbar" aria-label="Parts of the page">
            {(Object.keys(VIEWS) as View[]).map((it) => (
              <button key={it} type="button" aria-current={view === it} onClick={() => setView(it)}>
                {VIEWS[it]}
              </button>
            ))}
          </nav>
        )}
        <footer>
          {isEditing ? (
            <p className="keys">
              <Key keys="Ctrl S" does="Save" />
              <Key keys="Ctrl Z" does="Undo" />
              <Key keys="1 to 8" does="Choose a place" />
              <Key keys="Alt 1 to 8" does="Choose a member" />
              <Key keys="Ctrl Enter" does="Simulate" />
            </p>
          ) : (
            <p className="keys">
              <Key keys="Space" does="Play" />
              <Key keys="Left, right" does="Fight before, next fight" />
              <Key keys="1 to 9" does="Choose a run" />
            </p>
          )}
          <p className="credit">
            Pictures and descriptions of skills are from the <a href="https://wiki.guildwars.com/wiki/Main_Page">Guild Wars Wiki</a>. They and Guild
            Wars belong to ArenaNet, which has nothing to do with this page.
          </p>
          <p className="state">
            {isEditing ? (isSaved ? "Saved" : "Not saved") : session?.took ? `Simulated in ${Math.round(session.took / 100) / 10} seconds` : ""}
          </p>
        </footer>
        <input
          ref={file}
          type="file"
          hidden
          accept=".json,application/json"
          onChange={(event) => {
            void upload(event.currentTarget.files?.[0]);
            event.currentTarget.value = "";
          }}
        />
        <dialog
          ref={dialog}
          aria-labelledby="open-title"
          onClick={(event) => {
            if (event.target === event.currentTarget) event.currentTarget.close();
          }}
        >
          <div className="inside">
            <div className="line">
              <h2 id="open-title">Your builds</h2>
              <button type="button" onClick={() => dialog.current?.close()}>
                Close
              </button>
            </div>
            <p className="quiet">It takes the place of the one that is open now. Undo brings that back.</p>
            {saved.length === 0 && <p className="quiet">None yet. "Save" keeps the open team here, in this browser.</p>}
            <ul className="choices">
              {saved.map((it) => (
                <li key={it.name}>
                  <button type="button" onClick={() => open(it)}>
                    <b>{it.name}</b>
                    <span>{it.members.map((own) => own.name).join(", ")}</span>
                  </button>
                  <button type="button" className="plain" aria-label={`Delete ${it.name}`} onClick={() => setSaved(forgetTeam(game.basics, it.name))}>
                    Delete
                  </button>
                </li>
              ))}
            </ul>
            <div className="line">
              <button type="button" onClick={() => open(newTeam(game.basics))}>
                Begin with an empty team
              </button>
              <button type="button" onClick={() => file.current?.click()}>
                Open a downloaded team
              </button>
            </div>
          </div>
        </dialog>
        <dialog
          ref={library}
          className="library"
          aria-labelledby="library-title"
          onClose={() => setLibraryOpen(false)}
          onClick={(event) => {
            if (event.target === event.currentTarget) event.currentTarget.close();
          }}
        >
          <div className="inside">
            <div className="line">
              <h2 id="library-title">Presets</h2>
              <button type="button" onClick={() => library.current?.close()}>
                Close
              </button>
            </div>
            {isLibraryOpen && (
              <Library
                game={game}
                team={team}
                at={at}
                own={all}
                open={open}
                take={(index, member) => {
                  change({ ...team, members: team.members.map((it, own) => (own === index ? member : it)) });
                  setChosen(index);
                  setSlot(0);
                  library.current?.close();
                }}
              />
            )}
          </div>
        </dialog>
        <HintLayer />
      </div>
    </>
  );
}

const kindOf = ({ hero }: Member): BuildKind => (hero === null ? "build" : "hero");

const Key = ({ keys, does }: { keys: string; does: string }) => (
  <span>
    <kbd>{keys}</kbd> {does}
  </span>
);

/** What the game would not allow, and what is worth less than it could be. */
function Warnings({ warnings: { wrong, less } }: { warnings: WarningsOf }) {
  if (wrong.length + less.length === 0) {
    return (
      <span className="fine">
        <Icon of="check" />
        No mistakes
      </span>
    );
  }
  const name = wrong.length === 0 ? `${less.length} could be better` : wrong.length === 1 ? "1 mistake" : `${wrong.length} mistakes`;
  return (
    <Menu
      kind={wrong.length > 0 ? "ghost wrong" : "ghost fair"}
      stays
      button={
        <>
          <Icon of="flag" />
          {name}
        </>
      }
    >
      <WarningList wrong={wrong} less={less} />
    </Menu>
  );
}
