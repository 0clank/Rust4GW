// The page: the party on the left, and beside it the chosen member, food and buffs, or the simulation.

import { useEffect, useMemo, useRef, useState } from "preact/hooks";
import type { Hero } from "./facts";
import { examples } from "./examples";
import { Armor, Attributes, PetOf, Weapons } from "./gear";
import { Library, professionsOf } from "./library";
import { linkTo, readLink, type Shared } from "./link";
import { capital, type Game, type Sum } from "./numbers";
import { mistakes, templateOf, withProfession, withSecondary, withTemplate } from "./rules";
import { Simulation, useSimulations } from "./simulation";
import { Bar, SkillList } from "./skills";
import { forgetTeam, keepOpen, savedTeams, saveTeam } from "./store";
import { Supplies } from "./supplies";
import { MOST_HEROES, newMember, newTeam, readTeam, withSet, type Member, type Team } from "./team";
import { Choose, hint, HintLayer, SkillPicture, SumCard } from "./ui";

type View = number | "supplies" | "simulation";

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
  const [view, setView] = useState<View>(0);
  const [slot, setSlot] = useState(0);
  const [said, setSaid] = useState("");
  const [saved, setSaved] = useState(() => savedTeams(game.basics));
  const dialog = useRef<HTMLDialogElement>(null);
  const library = useRef<HTMLDialogElement>(null);
  const [isLibraryOpen, setLibraryOpen] = useState(false);
  const simulations = useSimulations(game);
  /** How many simulations of others were opened. */
  const [opened, setOpened] = useState(0);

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
    setView(0);
    setSlot(0);
    dialog.current?.close();
    library.current?.close();
  };

  useEffect(() => keepOpen(team), [team]);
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
      setView("simulation");
      setOpened((it) => it + 1);
      simulations.start(team, simulation.runs, simulation.seed);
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
  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      const isWriting = event.target instanceof HTMLInputElement && event.target.type !== "checkbox";
      if (!(event.ctrlKey || event.metaKey) || isWriting) return;
      const key = event.key.toLowerCase();
      if (key === "z") (event.shiftKey ? redo : undo)();
      else if (key === "y") redo();
      else return;
      event.preventDefault();
    };
    addEventListener("keydown", press);
    return () => removeEventListener("keydown", press);
  }, []);

  const at = typeof view === "number" ? Math.min(view, team.members.length - 1) : null;
  const taken = new Set(team.members.map((it) => it.hero));
  const free = game.facts.heroes.filter((it) => !taken.has(it.id));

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

  return (
    <>
      <header class="top">
        <h1>Build editor</h1>
        <label class="teamname">
          <span class="unseen">Name of the team</span>
          <input value={team.name} onChange={(event) => change({ ...team, name: event.currentTarget.value.trim() || "Team" })} />
        </label>
        <div class="tools">
          <button type="button" onClick={() => dialog.current?.showModal()}>
            Open
          </button>
          <button
            type="button"
            onClick={() => {
              setLibraryOpen(true);
              library.current?.showModal();
            }}
          >
            Presets
          </button>
          <button
            type="button"
            onClick={() => {
              setSaved(saveTeam(game.basics, team));
              setSaid(`${team.name} is saved in this browser.`);
            }}
          >
            Save
          </button>
          <button type="button" onClick={() => void copyLink({ team, simulation: null })}>
            Copy link
          </button>
          <button type="button" onClick={download}>
            Download
          </button>
          <button type="button" disabled={before.length === 0} onClick={undo}>
            Undo
          </button>
          <button type="button" disabled={after.length === 0} onClick={redo}>
            Redo
          </button>
          {/* On the own computer the map viewer is a program of its own */}
          {import.meta.env.PROD && <a href="maps/">Map viewer</a>}
        </div>
        <p class="said" role="status">
          {said}
        </p>
      </header>
      <div class="frame">
        <nav aria-label="Team">
          <ol class="party">
            {team.members.map((member, index) => (
              <Row key={member.hero ?? "you"} game={game} member={member} isShown={at === index} show={() => setView(index)} />
            ))}
          </ol>
          {team.members.length <= MOST_HEROES && (
            <Choose
              label="Add a hero"
              hidden
              value={null}
              none="Add a hero"
              groups={heroGroups(free)}
              choose={(id) => {
                const hero = free.find((it) => String(it.id) === id);
                if (!hero) return;
                const member = newMember(hero.id, hero.name, hero.profession ?? "warrior");
                change({ ...team, members: [...team.members, member] });
                setView(team.members.length);
                setSlot(0);
              }}
            />
          )}
          <button type="button" class="view" aria-current={view === "supplies"} onClick={() => setView("supplies")}>
            Food and buffs
            <span class="quiet">
              {team.consumables.length + team.blessings.length + team.stones.length || "none"}
            </span>
          </button>
          <button type="button" class="view" aria-current={view === "simulation"} onClick={() => setView("simulation")}>
            Simulation
            <span class="quiet">{simulations.running ? "running" : game.facts.maps.find((it) => it.id === team.map)?.name}</span>
          </button>
          <label class="notes">
            <span>Notes</span>
            <textarea rows={4} value={team.notes} onChange={(event) => change({ ...team, notes: event.currentTarget.value })} />
          </label>
        </nav>
        <main>
          {at !== null && (
            <OneMember
              key={team.members[at]!.hero ?? "you"}
              game={game}
              team={team}
              at={at}
              free={free}
              slot={slot}
              chooseSlot={setSlot}
              change={change}
              remove={() => {
                change({ ...team, members: team.members.filter((_, index) => index !== at) });
                setView(at - 1);
              }}
            />
          )}
          {view === "supplies" && <Supplies game={game} team={team} change={change} />}
          {view === "simulation" && (
            <Simulation
              key={opened}
              game={game}
              team={team}
              change={change}
              simulations={simulations}
              open={open}
              share={({ team, wanted, first }) => void copyLink({ team, simulation: { runs: wanted, seed: first } })}
            />
          )}
        </main>
      </div>
      <footer class="quiet">
        Your browser loads the pictures and descriptions of skills from the{" "}
        <a href="https://wiki.guildwars.com/wiki/Main_Page">Guild Wars Wiki</a>. They and Guild Wars belong to ArenaNet, which has nothing to do
        with this page.
      </footer>
      <dialog
        ref={dialog}
        aria-labelledby="open-title"
        onClick={(event) => {
          if (event.target === event.currentTarget) event.currentTarget.close();
        }}
      >
        <div class="inside">
          <div class="line">
            <h2 id="open-title">Your builds</h2>
            <button type="button" onClick={() => dialog.current?.close()}>
              Close
            </button>
          </div>
          <p class="quiet">It takes the place of the one that is open now. Undo brings that back.</p>
          {saved.length === 0 && <p class="quiet">None yet. "Save" keeps the open team here, in this browser.</p>}
          <ul class="choices">
            {saved.map((it) => (
              <li key={it.name}>
                <button type="button" onClick={() => open(it)}>
                  <b>{it.name}</b>
                  <span>{it.members.map((own) => own.name).join(", ")}</span>
                </button>
                <button type="button" class="plain" aria-label={`Delete ${it.name}`} onClick={() => setSaved(forgetTeam(game.basics, it.name))}>
                  Delete
                </button>
              </li>
            ))}
          </ul>
          <div class="line">
            <button type="button" onClick={() => open(newTeam(game.basics))}>
              Begin with an empty team
            </button>
            <label class="file">
              Open a downloaded team
              <input
                type="file"
                accept=".json,application/json"
                onChange={(event) => {
                  void upload(event.currentTarget.files?.[0]);
                  event.currentTarget.value = "";
                }}
              />
            </label>
          </div>
        </div>
      </dialog>
      <dialog
        ref={library}
        class="library"
        aria-labelledby="library-title"
        onClose={() => setLibraryOpen(false)}
        onClick={(event) => {
          if (event.target === event.currentTarget) event.currentTarget.close();
        }}
      >
        <div class="inside">
          <div class="line">
            <h2 id="library-title">Presets</h2>
            <button type="button" onClick={() => library.current?.close()}>
              Close
            </button>
          </div>
          {isLibraryOpen && (
            <Library
              game={game}
              team={team}
              at={at ?? 0}
              own={all}
              open={open}
              take={(index, member) => {
                change({ ...team, members: team.members.map((it, own) => (own === index ? member : it)) });
                setView(index);
                setSlot(0);
                library.current?.close();
              }}
            />
          )}
        </div>
      </dialog>
      <HintLayer />
    </>
  );
}

const asChoice = (hero: Hero) => ({ value: String(hero.id), text: hero.name });

function heroGroups(heroes: Hero[]) {
  const professions = [...new Set(heroes.map((it) => it.profession))].filter((it) => it !== null).sort();
  return [
    ...professions.map((name) => ({
      name: capital(name),
      choices: heroes.filter((it) => it.profession === name).map(asChoice),
    })),
    { name: "Any profession", choices: heroes.filter((it) => it.profession === null).map(asChoice) },
  ];
}

function Row(props: { game: Game; member: Member; isShown: boolean; show: () => void }) {
  const { game, member, isShown, show } = props;
  const wrong = mistakes(game, member).length;
  return (
    <li>
      <button type="button" class={`row of-${member.profession}`} aria-current={isShown} onClick={show}>
        <span class="line">
          <b>{member.name}</b>
          <span class="quiet">{professionsOf(member)}</span>
          {wrong > 0 && (
            <span class="flag" title="The game would not allow it">
              {wrong}
              <span class="unseen"> {wrong === 1 ? "mistake" : "mistakes"}</span>
            </span>
          )}
        </span>
        <span class="mini">
          {member.skills.map((id, at) => (
            <SkillPicture key={at} game={game} id={id} />
          ))}
        </span>
      </button>
    </li>
  );
}

function OneMember(props: {
  game: Game;
  team: Team;
  at: number;
  free: Hero[];
  slot: number;
  chooseSlot: (slot: number) => void;
  change: (team: Team) => void;
  remove: () => void;
}) {
  const { game, team, at, free, slot, chooseSlot, remove } = props;
  const member = team.members[at]!;
  const [chosenSet, chooseSet] = useState(0);
  // Undo and another build can take it away
  const set = Math.min(chosenSet, member.otherSets.length);
  const numbers = useMemo(() => game.numbers(team, withSet(member, set)), [game, team, member, set]);
  const wrong = mistakes(game, member);
  const change = (next: Member) =>
    props.change({ ...team, members: team.members.map((it, index) => (index === at ? next : it)) });
  const hero = game.facts.heroes.find((it) => it.id === member.hero);
  const professions = game.facts.professions.map(({ name }) => ({ value: name, text: capital(name) }));
  const shared = { game, team, member, numbers, change, slot, choose: chooseSlot };
  const total = (name: string, sum: Sum) => (
    <div tabIndex={0} {...hint(() => <SumCard name={name} sum={sum} />)}>
      <dt>{name}</dt>
      <dd>{sum.total}</dd>
    </div>
  );

  return (
    <div class={`member of-${member.profession}`}>
      <div class="who">
        {member.hero === null ? (
          <h2>{member.name}</h2>
        ) : (
          <Choose
            label="Hero"
            hidden
            value={String(member.hero)}
            groups={heroGroups([...(hero ? [hero] : []), ...free])}
            choose={(id) => {
              const other = free.find((it) => String(it.id) === id);
              if (!other) return;
              const renamed = { ...member, hero: other.id, name: other.name };
              change(other.profession ? withProfession(game, renamed, other.profession) : renamed);
            }}
          />
        )}
        {hero?.profession ? (
          <p class="fixed">{capital(member.profession)}</p>
        ) : (
          <Choose
            label="Profession"
            value={member.profession}
            groups={[{ choices: professions }]}
            choose={(name) => name && change(withProfession(game, member, name))}
          />
        )}
        <Choose
          label="Second profession"
          value={member.secondary}
          none="None"
          groups={[{ choices: professions.filter((it) => it.value !== member.profession) }]}
          choose={(name) => change(withSecondary(game, member, name))}
        />
        <dl class="totals">
          {total("Health", numbers.health)}
          {total("Energy", numbers.energy)}
          {total("Energy regeneration", numbers.energyArrows)}
          {total("Armor", numbers.armor)}
        </dl>
        {set > 0 && <p class="with-set">with weapon set {set + 1}</p>}
        {member.hero !== null && (
          <button type="button" class="plain" onClick={remove}>
            Remove {member.name}
          </button>
        )}
      </div>
      <Bar {...shared} />
      <TemplateCode game={game} member={member} change={change} />
      {wrong.length > 0 && (
        <ul class="mistakes">
          {wrong.map((it) => (
            <li key={it}>{it}</li>
          ))}
        </ul>
      )}
      <div class="halves">
        <SkillList {...shared} />
        <div class="gear">
          <Attributes {...shared} />
          <Armor {...shared} />
          <Weapons {...shared} set={set} chooseSet={chooseSet} />
          <PetOf {...shared} />
        </div>
      </div>
    </div>
  );
}

/** The code by which the game shares skills and attributes. A new one is taken over as soon as it is complete. */
function TemplateCode({ game, member, change }: { game: Game; member: Member; change: (member: Member) => void }) {
  const code = templateOf(game, member);
  const [written, setWritten] = useState<string | null>(null);
  const [said, setSaid] = useState("");
  const read = (text: string) => {
    const wanted = text.trim();
    setWritten(text);
    setSaid("");
    if (wanted === "" || wanted === code) return;
    try {
      change(withTemplate(game, member, wanted));
      setWritten(null);
    } catch (error) {
      setSaid(error instanceof Error ? `${error.message}.` : "This is no template code.");
    }
  };
  return (
    <div class="code">
      <label>
        <span>Template code</span>
        <input
          spellcheck={false}
          autocomplete="off"
          value={written ?? code}
          onFocus={(event) => event.currentTarget.select()}
          onInput={(event) => read(event.currentTarget.value)}
          onBlur={() => {
            setWritten(null);
            setSaid("");
          }}
        />
      </label>
      <button
        type="button"
        onClick={() => {
          navigator.clipboard.writeText(code).then(
            () => setSaid("Copied. Paste it in the game to load it."),
            () => setSaid("The browser did not let it be copied."),
          );
        }}
      >
        Copy
      </button>
      <p class="quiet" role="status">
        {said || "Paste a code from the game here to use it."}
      </p>
    </div>
  );
}
