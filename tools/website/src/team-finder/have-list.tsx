// The list where somebody says what they have: their build or classes, heroes and skills. It is in the team finder and on the account page.

import type { Game } from "../build-editor/numbers";
import { Check, Part } from "../database/frame";
import { slugOf } from "../site/data";
import { linkTo } from "../site/now";
import { ClassTile, Sign } from "../site/ui";
import { capital, CLASSES } from "../site/words";
import type { OwnBuild } from "./build";
import { BuildLines, ClassButtons } from "./choose";
import { isOwned, MOST_MERCENARIES, toggled, type Have } from "./have";

export function HaveList({ have, build, change, choose, game }: { have: Have; build: OwnBuild | null; change: (next: Partial<Have>) => void; choose: () => void; game: Game }) {
  const heroes = game.facts.heroes.filter((it) => it.profession !== null);
  const owned = heroes.filter((it) => isOwned(have, it.name)).length;
  return (
    <>
      <section className="part">
        <h3 className="with-count">
          You play
          {build && (
            <button type="button" className="plain" onClick={() => change({ build: null })}>
              Any build
            </button>
          )}
        </h3>
        <button type="button" className="your-build" onClick={choose}>
          {build ? (
            <BuildLines game={game} build={build} />
          ) : (
            <>
              <Sign of="search" size={15} />
              Choose your build
            </>
          )}
        </button>
        {build ? (
          <p className="quiet">{build.gear ? `Every team gets you with this build. A code has no armor and no weapons, so you wear those of "${capital(build.gear)}".` : "Every team gets you with this build."}</p>
        ) : (
          <>
            <p className="quiet">Or a class, and every team gets its best build for you.</p>
            <ClassButtons chosen={have.classes} choose={(classes) => change({ classes })} />
          </>
        )}
      </section>
      <section className="part">
        <h3 className="with-count">
          Your heroes
          <span>{`${owned} of ${heroes.length}`}</span>
        </h3>
        <ul className="heroes">
          {CLASSES.map((profession) => (
            <li key={profession}>
              <ClassTile of={profession} />
              {heroes
                .filter((it) => it.profession === profession)
                .map((it) => (
                  <button key={it.id} type="button" aria-pressed={isOwned(have, it.name)} title={it.name} onClick={() => change({ without: toggled(have.without, slugOf(it.name)) })}>
                    {SHORT[it.name] ?? it.name.split(" ")[0]}
                  </button>
                ))}
            </li>
          ))}
        </ul>
        <div className="mercenaries">
          <span>Mercenaries</span>
          <button type="button" aria-label="One less" disabled={have.mercenaries === 0} onClick={() => change({ mercenaries: have.mercenaries - 1 })}>
            −
          </button>
          <b>{have.mercenaries}</b>
          <button type="button" aria-label="One more" disabled={have.mercenaries === MOST_MERCENARIES} onClick={() => change({ mercenaries: have.mercenaries + 1 })}>
            +
          </button>
        </div>
      </section>
      <Part name="Skills">
        <Check name="All skills, PvE skills too" is={have.pve} set={(pve) => change({ pve })} />
        <Check name="Only elites that I have" is={have.onlyMine} set={(onlyMine) => change({ onlyMine })} />
        <a href={linkTo("foes", null, { elite: "all" })}>Tick yours in the foe database</a>
      </Part>
    </>
  );
}

/** Heroes whose first word is not the one that people know them by. */
const SHORT: Record<string, string> = { "Master of Whispers": "Whispers", "Acolyte Jin": "Jin", "Acolyte Sousuke": "Sousuke", "General Morgahn": "Morgahn", "Ghost of Althea": "Althea" };
