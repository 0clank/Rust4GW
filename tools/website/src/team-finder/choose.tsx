// Chooses the build that somebody plays: one of the own teams, a known one, or a code from the game.

import { useState, type ReactNode } from "react";
import type { Game } from "../build-editor/numbers";
import type { Member } from "../build-editor/team";
import type { PlayerBuild } from "../measured/known";
import { linkTo } from "../site/now";
import { ClassTile, Sign, SkillTile } from "../site/ui";
import { amount, capital, CLASSES, LETTERS } from "../site/words";
import { buildFrom, buildsIn, findBuilds, knownBuilds, looksLikeCode, type OwnBuild } from "./build";
import { toggled } from "./have";
import type { YourTeam } from "./teams";

/** Known builds before "Show more". Each of them loads eight pictures. */
const STEP = 15;

export function Bar({ game, member }: { game: Game; member: Member }) {
  return (
    <span className="skills">
      {member.skills.map((id, slot) => {
        const skill = game.skills.get(id);
        return <SkillTile key={slot} name={skill?.name ?? ""} profession={skill?.profession ?? null} elite={skill?.elite ?? false} title={skill?.name} />;
      })}
    </span>
  );
}

/** A build with its class, its name and its skills. */
export function BuildLines({ game, build: { name, member } }: { game: Game; build: PlayerBuild }) {
  return (
    <>
      <span className="build-name">
        <ClassTile of={member.profession} />
        <b>{capital(name)}</b>
      </span>
      <Bar game={game} member={member} />
    </>
  );
}

/** The class buttons. */
export const ClassButtons = ({ chosen, choose }: { chosen: string[]; choose: (classes: string[]) => void }) => (
  <div className={chosen.length > 0 ? "classes is-chosen" : "classes"}>
    {CLASSES.map((it) => (
      <button key={it} type="button" className={`of-${it}`} aria-pressed={chosen.includes(it)} aria-label={capital(it)} title={capital(it)} onClick={() => choose(toggled(chosen, it))}>
        {LETTERS[it]}
      </button>
    ))}
  </div>
);

function fromCode(game: Game, text: string, players: readonly PlayerBuild[]): { build: OwnBuild | null; wrong: string } {
  if (!looksLikeCode(text)) return { build: null, wrong: "" };
  try {
    return { build: buildFrom(game, text, players), wrong: "" };
  } catch (error) {
    return { build: null, wrong: error instanceof Error ? error.message : String(error) };
  }
}

export function ChooseBuild({ game, players, yours, now, choose, close }: {
  game: Game;
  players: readonly PlayerBuild[];
  yours: readonly YourTeam[];
  now: OwnBuild | null;
  choose: (build: OwnBuild | null) => void;
  close: () => void;
}) {
  const [text, setText] = useState("");
  const [classes, setClasses] = useState<string[]>([]);
  const [most, setMost] = useState(STEP);
  const asked = text.trim();
  const { build, wrong } = fromCode(game, asked, players);
  const words = build || wrong ? "" : asked;
  const own = findBuilds(game, buildsIn(game, yours.map((it) => it.team)), words, classes);
  const known = findBuilds(game, knownBuilds(players), words, classes);
  const list = (title: string, all: OwnBuild[], after?: ReactNode) => (
    <section className="part">
      <h3>{title}</h3>
      <ul className="builds">
        {all.map((it) => (
          <li key={it.key}>
            <button type="button" aria-current={it.key === now?.key ? "true" : undefined} onClick={() => choose(it)}>
              <BuildLines game={game} build={it} />
            </button>
          </li>
        ))}
      </ul>
      {after}
    </section>
  );
  return (
    <>
      <div className="choose-head">
        <button type="button" className="icon-only" aria-label="Back" onClick={close}>
          <Sign of="left" size={16} />
        </button>
        <h3>What do you play?</h3>
      </div>
      <label className="search-field">
        <Sign of="search" size={16} />
        <input
          type="search"
          aria-label="A name, a skill, or a code from the game"
          placeholder="Name, skill or code"
          autoComplete="off"
          spellCheck={false}
          value={text}
          onInput={(event) => {
            setText(event.currentTarget.value);
            setMost(STEP);
          }}
        />
      </label>
      {wrong && <p className="wrong">{`${wrong}.`}</p>}
      {build ? (
        list("The build of this code", [build], build.gear && <p className="quiet">{`A code has no armor and no weapons, so you wear those of "${capital(build.gear)}".`}</p>)
      ) : (
        <>
          <ClassButtons chosen={classes} choose={setClasses} />
          {(own.length > 0 || (words === "" && classes.length === 0)) &&
            list(
              "Out of your builds",
              own,
              own.length === 0 && (
                <p className="quiet">
                  None yet. Whatever you save in the <a href={linkTo("build-editor", null)}>build editor</a> is here.
                </p>
              ),
            )}
          {known.length > 0 &&
            list(
              "Known builds",
              known.slice(0, most),
              known.length > most && (
                <button type="button" className="plain" onClick={() => setMost(most + STEP)}>
                  {`Show more of ${amount(known.length)}`}
                </button>
              ),
            )}
          {own.length + known.length === 0 && <p className="quiet">No build has all of that.</p>}
        </>
      )}
    </>
  );
}
