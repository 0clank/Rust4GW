// One build that somebody shares, for the player or for a hero: /builds/k3x9… and /hero-builds/k3x9…

import { useEffect, useState } from "react";
import { useDoing } from "../account/sign-in";
import type { Game } from "../build-editor/numbers";
import { templateOf } from "../build-editor/rules";
import { lastTeam } from "../build-editor/store";
import { newTeam, type Member, type Team } from "../build-editor/team";
import { armorOf, professionsOf, ranksOf, wordsOfSet } from "../build-editor/words";
import { linkTo } from "../site/now";
import { capital, count } from "../site/words";
import { Bar as SkillBar } from "../team-finder/choose";
import { canPlay, readBuild, takersOf, type Build, type Taker } from "./builds";
import { dayOf, Stars } from "./list";
import { Notes } from "./notes";
import { Judge, readGame } from "./one";
import type { BuildKind, SharedOne } from "./shared";

export function BuildPage({ one: first, kind }: { one: SharedOne; kind: BuildKind }) {
  const [one, setOne] = useState(first);
  const [game, setGame] = useState<Game | null>(null);
  const { wrong, act } = useDoing();
  useEffect(() => {
    document.title = `${one.name} - Rust4GW`;
    void act(async () => setGame(await readGame()));
  }, []);
  const build = game && readBuild(game, one.content, kind);
  return (
    <main className="shared-one">
      <section className="pane">
        <div className="head">
          <h1>{one.name}</h1>
          <span className="last">
            <Stars {...one} />
          </span>
        </div>
        <p className="about">
          {kind === "hero" ? "A hero build" : "A build for the player"} by <b>{one.by}</b>, {professionsOf({ profession: one.classes[0] ?? "", secondary: one.bar?.secondary })}. {capital(dayOf(one.changedAt))}, copied{" "}
          {count(one.copies, "time")}.
        </p>
        {one.isHidden && <p className="wrong about">An admin has hidden this. Only you and admins can see it.</p>}
        {game && build && <Plays game={game} kind={kind} build={build} />}
        {one.note && <Notes text={one.note} />}
        {build && build.notes !== "" && build.notes !== one.note && <Notes text={build.notes} isQuiet />}
      </section>
      <aside className="pane">
        {wrong && <p className="wrong about">{wrong}</p>}
        {game && build && <Take game={game} one={one} kind={kind} build={build} />}
        <Judge one={one} set={setOne} />
      </aside>
    </main>
  );
}

/** As a hero wears it: the headgear goes by other rules there. */
const shownAs = (game: Game, member: Member, kind: BuildKind): Member => ({ ...member, hero: kind === "hero" ? (game.facts.heroes.find((it) => canPlay(it, member))?.id ?? null) : null });

function Plays({ game, kind, build }: { game: Game; kind: BuildKind; build: Build }) {
  const member = shownAs(game, build.member, kind);
  const has = [
    ["Attributes", ranksOf(member, game.numbers(newTeam(game.basics), member))],
    ["Armor", armorOf(game, member)],
    ["Weapon", member.main || member.off ? capital(wordsOfSet(member)) : ""],
    ["Other weapons", member.otherSets.map(wordsOfSet).join(", ")],
  ].filter(([, it]) => it !== "");
  return (
    <div className="build-plays">
      <SkillBar game={game} member={member} />
      <ol>
        {member.skills.map((id, at) => (
          <li key={at} className={id === 0 ? "quiet" : undefined}>
            {id === 0 ? "Free" : game.skillName(id)}
          </li>
        ))}
      </ol>
      <dl>
        {has.map(([name, it]) => (
          <div key={name}>
            <dt>{name}</dt>
            <dd>{it}</dd>
          </div>
        ))}
      </dl>
    </div>
  );
}

const keyOf = ({ hero }: Taker) => (hero === null ? "you" : String(hero));

/** Puts it on somebody of the team that is open in the build editor. */
function Take({ game, one, kind, build }: { game: Game; one: SharedOne; kind: BuildKind; build: Build }) {
  const [team] = useState<Team>(() => lastTeam(game.basics) ?? newTeam(game.basics));
  const takers = takersOf(game, team, build, kind);
  const [chosen, choose] = useState(() => {
    const asked = new URLSearchParams(location.search).get("on");
    return keyOf(takers.find((it) => keyOf(it) === asked) ?? takers[0]!);
  });
  const [said, setSaid] = useState("");
  const taker = takers.find((it) => keyOf(it) === chosen) ?? takers[0]!;
  const copy = () =>
    navigator.clipboard.writeText(templateOf(game, build.member)).then(
      () => setSaid("The code is copied. Paste it in the game to load the skills and attributes."),
      () => setSaid("The browser did not let the code be copied."),
    );
  const isNew = takers.filter((it) => it.isNew);
  const option = (it: Taker) => (
    <option key={keyOf(it)} value={keyOf(it)}>
      {it.name}
    </option>
  );
  return (
    <>
      <div className="card-buttons">
        <label className="choose">
          <span>Who gets it in "{team.name}"?</span>
          <select value={keyOf(taker)} onChange={(event) => choose(event.currentTarget.value)}>
            {takers.filter((it) => !it.isNew).map(option)}
            {isNew.length > 0 && <optgroup label="Heroes who join the team">{isNew.map(option)}</optgroup>}
          </select>
        </label>
        <a className="button is-main" href={linkTo("build-editor", null, { build: one.id, on: keyOf(taker) })}>
          {taker.hero === null ? "Play it in the build editor" : `Put it on ${taker.name}`}
        </a>
        <button type="button" className="button" onClick={() => void copy()}>
          Copy the code for the game
        </button>
      </div>
      <p className={said ? "about good" : "about quiet"}>{said || (taker.isNew ? `${taker.name} joins the team that is open in the build editor.` : `It takes the place of ${taker.hero === null ? "your own build" : `the build of ${taker.name}`} in the team that is open in the build editor. Undo brings that back.`)}</p>
    </>
  );
}
