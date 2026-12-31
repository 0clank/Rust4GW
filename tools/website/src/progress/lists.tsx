// The lists in which somebody ticks what they have done and what they have.

import { useState, type ReactNode } from "react";
import type { Hero } from "../build-editor/facts";
import { Classes } from "../database/frame";
import { slugOf } from "../site/data";
import { linkTo } from "../site/now";
import type { useOwned } from "../site/owned";
import { ClassTile, Sign, SkillTile } from "../site/ui";
import { capital, CLASSES, count } from "../site/words";
import { isOwned, toggled, type Have } from "../team-finder/have";
import type { Campaign, Elite, Goal } from "./goals";

type Owned = ReturnType<typeof useOwned>;

const slugsOf = (all: readonly { slug: string }[]) => all.map((it) => it.slug);

/** Ticks all of a part, or takes their ticks away if it has all of them. */
function AllButton({ of, what, owned: [owned, tick] }: { of: readonly { slug: string }[]; what: string; owned: Owned }) {
  const isAll = of.every((it) => owned.has(it.slug));
  return (
    <button type="button" className="plain" aria-label={isAll ? `None of ${what}` : `All of ${what}`} onClick={() => tick(slugsOf(of), !isAll)}>
      {isAll ? "None" : "All"}
    </button>
  );
}

/** How far somebody is with a title of the game. */
function Title({ name, of, owned }: { name: string | undefined; of: readonly Goal[]; owned: ReadonlySet<string> }) {
  const done = of.filter((it) => owned.has(it.slug)).length;
  return (
    <span className={done === of.length ? "title is-done" : "title"}>
      {done === of.length && <Sign of="check" size={14} />}
      {name && `${name}: `}
      <b>{done}</b> of {of.length}
    </span>
  );
}

const OfCampaign = ({ name, titles, children }: { name: string; titles: ReactNode; children: ReactNode }) => (
  <section className="pane of-campaign" aria-label={name}>
    <div className="head">
      <h2>{name}</h2>
      <span className="titles">{titles}</span>
    </div>
    {children}
  </section>
);

export function Vanquishes({ campaigns, owned }: { campaigns: Campaign[]; owned: Owned }) {
  const [done, tick] = owned;
  return campaigns.map(({ name, titles, parts }) => (
    <OfCampaign key={name} name={name} titles={<Title name={titles.hard} of={parts.flatMap((it) => it.goals)} owned={done} />}>
      <div className="regions">
        {parts.map((part) => (
          <section key={part.name}>
            <h3>
              {part.name}
              <small>{`${part.goals.filter((it) => done.has(it.slug)).length} of ${part.goals.length}`}</small>
              <AllButton of={part.goals} what={part.name} owned={owned} />
            </h3>
            <ul>
              {part.goals.map((it) => (
                <li key={it.slug}>
                  <label className="check">
                    <input type="checkbox" checked={done.has(it.slug)} onChange={(event) => tick(it.slug, event.currentTarget.checked)} />
                    {it.name}
                  </label>
                  <a href={linkTo("map-viewer", null, { map: it.map.slug, mode: "hard" })} aria-label={`Map of ${it.name}`} title="Open the map">
                    <Sign of="map" size={15} />
                  </a>
                </li>
              ))}
            </ul>
          </section>
        ))}
      </div>
    </OfCampaign>
  ));
}

export function Missions({ campaigns, normal, hard }: { campaigns: Campaign[]; normal: Owned; hard: Owned }) {
  const box = (goal: Goal, [owned, tick]: Owned, mode: string) => (
    <td className="tick">
      <label>
        <input type="checkbox" aria-label={`${goal.name}, ${mode}`} checked={owned.has(goal.slug)} onChange={(event) => tick(goal.slug, event.currentTarget.checked)} />
      </label>
    </td>
  );
  return (
    <>
      <p className="about-list">Tick a mission once you have its bonus, or the reward of a master. Only that counts for the titles.</p>
      {campaigns.map(({ name, titles, parts }) => {
        const goals = parts.flatMap((it) => it.goals);
        return (
          <OfCampaign
            key={name}
            name={name}
            titles={
              titles.normal && (
                <>
                  <Title name={titles.normal} of={goals} owned={normal[0]} />
                  <Title name={titles.hard} of={goals} owned={hard[0]} />
                </>
              )
            }
          >
            <table className="missions">
              <thead>
                <tr>
                  <th>Mission</th>
                  <th className="tick">
                    Normal <AllButton of={goals} what={`${name} in normal mode`} owned={normal} />
                  </th>
                  <th className="tick">
                    Hard <AllButton of={goals} what={`${name} in hard mode`} owned={hard} />
                  </th>
                </tr>
              </thead>
              <tbody>
                {goals.map((it) => (
                  <tr key={it.slug}>
                    <td>
                      <a href={linkTo("campaign", it.step ?? it.slug)}>{it.name}</a>
                    </td>
                    {box(it, normal, "normal mode")}
                    {box(it, hard, "hard mode")}
                  </tr>
                ))}
              </tbody>
            </table>
          </OfCampaign>
        );
      })}
    </>
  );
}

export function Heroes({ heroes, have, setWithout }: { heroes: readonly Hero[]; have: Have; setWithout: (without: string[]) => void }) {
  return (
    <section className="pane" aria-label="Heroes">
      <div className="head">
        <h2>Heroes</h2>
        <small>{count(heroes.filter((it) => isOwned(have, it.name)).length, "hero", "heroes")} that you have</small>
        {have.without.length > 0 && (
          <button type="button" className="plain last" onClick={() => setWithout([])}>
            I have all of them
          </button>
        )}
      </div>
      {have.without.length === 0 && (
        <p className="about-list">
          All of them are ticked until you say what you have.{" "}
          <button type="button" className="plain" onClick={() => setWithout(heroes.map((it) => slugOf(it.name)))}>
            Begin with none
          </button>
        </p>
      )}
      <ul className="by-class">
        {CLASSES.map((profession) => (
          <li key={profession}>
            <h3>
              <ClassTile of={profession} />
              {capital(profession)}
            </h3>
            {heroes
              .filter((it) => it.profession === profession)
              .map((it) => (
                <label key={it.id} className="check">
                  <input type="checkbox" checked={isOwned(have, it.name)} onChange={() => setWithout(toggled(have.without, slugOf(it.name)))} />
                  {it.name}
                </label>
              ))}
          </li>
        ))}
      </ul>
      <p className="note">
        The <a href={linkTo("team-finder", null)}>team finder</a> only shows teams that you can put together with these heroes.
      </p>
    </section>
  );
}

export function Elites({ elites, owned }: { elites: ReadonlyMap<string, Elite[]>; owned: Owned }) {
  const [done, tick] = owned;
  const [profession, setProfession] = useState<string | null>(null);
  const [isMissing, setMissing] = useState(false);
  /** Those that were ticked since then stay in the list, so that nothing jumps away under the finger. */
  const [before, setBefore] = useState<ReadonlySet<string>>(done);
  return (
    <>
      <div className="elite-filters">
        <Classes value={profession} choose={setProfession} />
        <label className="check">
          <input
            type="checkbox"
            checked={isMissing}
            onChange={(event) => {
              setMissing(event.currentTarget.checked);
              setBefore(done);
            }}
          />
          Only those I don't have
        </label>
        <a className="button" href={linkTo("foes", null, { elite: "missing", mode: "hard" })}>
          <Sign of="route" size={15} />
          Shortest tour for the missing ones
        </a>
      </div>
      {[...elites].map(([of, all]) => {
        if (profession !== null && of !== profession) return null;
        const shown = isMissing ? all.filter((it) => !before.has(it.slug)) : all;
        return (
          <section key={of} className="pane of-class" aria-label={capital(of)}>
            <div className="head">
              <ClassTile of={of} />
              <h2>{capital(of)}</h2>
              <small>{`${all.filter((it) => done.has(it.slug)).length} of ${all.length}`}</small>
              <span className="last">
                <AllButton of={all} what={`the ${of}`} owned={owned} />
              </span>
            </div>
            {shown.length === 0 ? (
              <p className="about-list">You have them all.</p>
            ) : (
              <ul className="elites">
                {shown.map((it) => (
                  <li key={it.slug}>
                    <label className="check">
                      <input type="checkbox" checked={done.has(it.slug)} onChange={(event) => tick(it.slug, event.currentTarget.checked)} />
                      <SkillTile name={it.name} profession={it.profession} elite />
                      <span>{it.name}</span>
                    </label>
                  </li>
                ))}
              </ul>
            )}
          </section>
        );
      })}
    </>
  );
}
