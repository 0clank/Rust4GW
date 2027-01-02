// The dialog with the presets: single builds for one member, and full teams.

import { useEffect, useMemo, useRef, useState } from "react";
import type { Example } from "./examples";
import { teamOfFarm } from "./farms";
import { type Game } from "./numbers";
import { LoadingPart } from "../site/loading";
import { capital } from "../site/words";
import {
  addressOf,
  freePlaces,
  loadPresets,
  memberFrom,
  teamFrom,
  teamOfPage,
  withBuild,
  type BuildPreset,
  type Presets,
  type TeamPreset,
  type Wanted,
} from "./presets";
import type { Member, Team } from "./team";
import { Choose, SkillPicture } from "./ui";

export const professionsOf = ({ profession, secondary }: { profession: string; secondary?: string | null }) =>
  secondary ? `${capital(profession)} / ${capital(secondary)}` : capital(profession);

/** So many are shown at first, because each one has eight pictures. */
const SHOWN = 40;

const fits = (search: string, ...words: string[]) => search === "" || words.some((it) => it.toLowerCase().includes(search));

function Page({ name, page }: { name: string; page: string }) {
  return (
    <a href={addressOf(page)} target="_blank" rel="noreferrer" aria-label={`${name} on the PvX wiki`}>
      PvX
    </a>
  );
}

function Skills({ game, skills }: { game: Game; skills: number[] }) {
  return (
    <span className="mini">
      {skills.map((id, at) => (
        <SkillPicture key={at} game={game} id={id} />
      ))}
    </span>
  );
}

function FreePlaces({ build }: { build: Wanted }) {
  const free = freePlaces(build);
  return free && <span className="free">{capital(free)}.</span>;
}

/** What the team is made of: each pair of professions once, with how many there are. */
function membersOf({ player, heroes }: TeamPreset): string {
  const all = heroes.map((it) => professionsOf(it));
  const each = [...new Set(all)].map((it) => {
    const many = all.filter((other) => other === it).length;
    return many > 1 ? `${many} × ${it}` : it;
  });
  return `${player ? `You as ${professionsOf(player)}` : "Your own character stays"}. Heroes: ${each.join(", ")}`;
}

function Builds(props: {
  game: Game;
  team: Team;
  builds: BuildPreset[];
  search: string;
  at: number;
  take: (at: number, member: Member) => void;
}) {
  const { game, team, builds, search } = props;
  const [at, setAt] = useState(props.at);
  const [wanted, setWanted] = useState<string | null>(null);
  const [all, setAll] = useState(false);
  const member = team.members[Math.min(at, team.members.length - 1)]!;
  // A hero cannot change the profession
  const fixed = game.facts.heroes.find((it) => it.id === member.hero)?.profession ?? null;
  const profession = fixed ?? wanted;
  const found = useMemo(
    () =>
      builds
        .filter(({ name, build }) => (!profession || build.profession === profession) && fits(search, name, ...build.skills))
        .map((it) => ({ ...it, made: memberFrom(game, it.build) }))
        .filter(({ made }) => member.hero === null || !made.skills.some((id) => game.skills.get(id)?.pveOnly)),
    [game, builds, profession, search, member.hero],
  );
  return (
    <>
      <div className="filters">
        <Choose
          label="Put it on"
          value={String(at)}
          groups={[{ choices: team.members.map((it, index) => ({ value: String(index), text: it.name })) }]}
          choose={(value) => setAt(Number(value ?? 0))}
        />
        <Choose
          label="Profession"
          value={profession}
          none="All"
          disabled={fixed !== null}
          groups={[{ choices: game.facts.professions.map((it) => ({ value: it.name, text: capital(it.name) })) }]}
          choose={setWanted}
        />
      </div>
      <p className="quiet" aria-live="polite">
        {found.length === 1 ? "1 build" : `${found.length} builds`}
        {fixed && ` for ${member.name}, who is always a ${capital(fixed)}`}
        {member.hero !== null && ", without those that need skills only you can use"}. A click replaces {member.hero === null ? "your" : `${member.name}'s`} skills, attributes
        and gear.
      </p>
      <ul className="choices">
        {found.slice(0, all ? undefined : SHOWN).map(({ name, page, build, made }) => (
          <li key={`${page} ${name} ${build.skills.join()}`}>
            <button type="button" onClick={() => props.take(at, withBuild(game, member, build))}>
              <b>{name}</b>
              <span className="quiet">
                {professionsOf(build)}
                {teamOfPage(page) && `, from ${teamOfPage(page)}`}
              </span>
              <Skills game={game} skills={made.skills} />
              <FreePlaces build={build} />
            </button>
            <Page name={name} page={page} />
          </li>
        ))}
      </ul>
      {found.length > SHOWN && !all && (
        <button type="button" onClick={() => setAll(true)}>
          Show all {found.length}
        </button>
      )}
    </>
  );
}

function Teams(props: {
  game: Game;
  team: Team;
  own: Example[];
  teams: TeamPreset[];
  search: string;
  open: (team: Team) => void;
}) {
  const { game, team, own, teams, search, open } = props;
  const found = teams.filter((it) => fits(search, it.name, ...[...(it.player ? [it.player] : []), ...it.heroes].flatMap((own) => own.skills)));
  const pages = [...new Set(found.map((it) => it.page))].map((page) => [page, found.filter((it) => it.page === page)] as const);
  const examples = own.filter((it) => fits(search, it.team.name));
  const farms = game.facts.maps.filter((it) => it.farm && fits(search, it.name, it.farm.map));
  const works = examples.filter((it) => !it.fails);
  const fails = examples.filter((it) => it.fails);
  const ours = (all: Example[]) =>
    all.map((it) => (
      <li key={it.team.name}>
        <button type="button" onClick={() => open(it.team)}>
          <b>{it.team.name}</b>
          <span className={it.fails ? "tag bad" : "tag good"}>{it.fails ? "Fails" : "Clears the map"}</span>
          <span>{it.team.notes}</span>
        </button>
      </li>
    ));
  return (
    <>
      <p className="quiet">A team takes the place of the open one. Undo brings that back. Notes say which places the page leaves free.</p>
      {works.length > 0 && <ul className="choices">{ours(works)}</ul>}
      {farms.length > 0 && (
        <>
          <h3>Bots of farms</h3>
          <ul className="choices">
            {farms.map((it) => (
              <li key={it.name}>
                <button type="button" onClick={() => open(teamOfFarm(game, it, it.farm!))}>
                  <b>{it.name}</b>
                  <span className="quiet">{it.farm!.map}</span>
                  <span>{it.farm!.about}</span>
                </button>
              </li>
            ))}
          </ul>
        </>
      )}
      {pages.map(([page, variants]) => (
        <section key={page} className="of-page">
          <div className="line">
            <h3>{variants[0]!.name}</h3>
            <Page name={variants[0]!.name} page={page} />
          </div>
          <ul className="choices">
            {variants.map((it) => (
              <li key={it.variant ?? ""}>
                <button type="button" onClick={() => open(teamFrom(game, it, team))}>
                  <b>{it.variant ? capital(it.variant) : "The team"}</b>
                  <span className="quiet">{it.heroes.length} heroes</span>
                  <span>{membersOf(it)}</span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      ))}
      {fails.length > 0 && (
        <>
          <h3>For trying the simulation</h3>
          <ul className="choices">{ours(fails)}</ul>
        </>
      )}
    </>
  );
}

/** What is in the dialog. `at` is the member that is shown. */
export function Library(props: {
  game: Game;
  team: Team;
  at: number;
  own: Example[];
  open: (team: Team) => void;
  take: (at: number, member: Member) => void;
}) {
  const { game, team, at, own, open, take } = props;
  const [presets, setPresets] = useState<Presets | "failed" | null>(null);
  const [view, setView] = useState<"builds" | "teams">("builds");
  const [search, setSearch] = useState("");
  const field = useRef<HTMLInputElement>(null);
  useEffect(() => {
    loadPresets().then(setPresets, () => setPresets("failed"));
    field.current?.focus();
  }, []);
  const wanted = search.trim().toLowerCase();
  const shared = { game, team, search: wanted };
  return (
    <>
      <div className="tabs">
        <button type="button" aria-pressed={view === "builds"} onClick={() => setView("builds")}>
          Single builds
        </button>
        <button type="button" aria-pressed={view === "teams"} onClick={() => setView("teams")}>
          Full teams
        </button>
        <label className="search">
          <span className="unseen">Search presets</span>
          <input
            ref={field}
            type="search"
            placeholder="Search by name or skill"
            value={search}
            onInput={(event) => setSearch(event.currentTarget.value)}
          />
        </label>
      </div>
      {presets === "failed" && <p className="wrong">The presets could not be loaded. Close this and try it again.</p>}
      {presets === null && <LoadingPart what="Loading the presets" />}
      {presets !== null && presets !== "failed" && (
        <>
          {view === "builds" && <Builds {...shared} at={at} builds={presets.builds} take={take} />}
          {view === "teams" && <Teams {...shared} own={own} teams={presets.teams} open={open} />}
        </>
      )}
    </>
  );
}
