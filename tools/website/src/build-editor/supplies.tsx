// What the team has used before it goes out: food, consumables for the whole party, blessings, summoning stones and titles.

import { Field } from "../site/field";
import type { Consumable } from "./facts";
import { blessingName, type Game } from "./numbers";
import type { Team } from "./team";
import { nameOfStone, wordsOfConsumable } from "./words";

/** With it if it is not there, and without it if it is. */
const toggled = <T,>(all: T[], one: T) => (all.includes(one) ? all.filter((it) => it !== one) : [...all, one]);

function Check(props: { name: string; words: string; checked: boolean; toggle: () => void }) {
  return (
    <li>
      <label className="check">
        <input type="checkbox" checked={props.checked} onChange={props.toggle} />
        <span>
          {props.name}
          {props.words && <span className="quiet">{props.words}</span>}
        </span>
      </label>
    </li>
  );
}

interface Props {
  game: Game;
  team: Team;
  change: (team: Team) => void;
}

/** Only what is used, beside the member. */
export function Used({ game, team, change, edit }: Props & { edit: () => void }) {
  const all = [
    ...team.consumables.map((it) => ({
      name: game.consumables.get(it)?.item ?? `Effect ${it}`,
      without: { ...team, consumables: toggled(team.consumables, it) },
    })),
    ...team.blessings.map((it) => ({ name: blessingName(it), without: { ...team, blessings: toggled(team.blessings, it) } })),
    ...team.stones.map((it) => ({ name: nameOfStone(it), without: { ...team, stones: toggled(team.stones, it) } })),
  ];
  return (
    <section className="pane used" aria-label="Food and buffs">
      <div className="head">
        <h2>Food and buffs</h2>
        <small>{all.length > 0 ? "used all the time" : "none"}</small>
        <button type="button" className="ghost last" onClick={edit}>
          Edit
        </button>
      </div>
      {all.length > 0 && (
        <ul className="body">
          {all.map(({ name, without }) => (
            <Check key={name} name={name} words="" checked toggle={() => change(without)} />
          ))}
        </ul>
      )}
    </section>
  );
}

export function Supplies({ game, team, change, close }: Props & { close: () => void }) {
  const consumable = (it: Consumable) => (
    <Check
      key={it.effect}
      name={it.item}
      words={`${wordsOfConsumable(it)}. ${it.minutes} minutes`}
      checked={team.consumables.includes(it.effect)}
      toggle={() => change({ ...team, consumables: toggled(team.consumables, it.effect) })}
    />
  );
  const { basics, consumables, stones } = game.facts;
  return (
    <section className="pane supplies" aria-label="Food and buffs">
      <div className="head">
        <h2>Food and buffs</h2>
        <button type="button" className="ghost last" onClick={close}>
          Back to the skills
        </button>
      </div>
      <p className="quiet">The team uses them again as soon as they run out. The numbers of the members already count them.</p>
      <div className="columns">
        <section>
          <h3>For the whole party</h3>
          <ul>{consumables.filter((it) => it.wholeParty).map(consumable)}</ul>
          <h3>Food and sweets, only for you</h3>
          <ul>{consumables.filter((it) => !it.wholeParty).map(consumable)}</ul>
        </section>
        <section>
          <h3>Blessings, only for you</h3>
          <ul>
            {basics.blessings.map(({ side, health, healthRegeneration }) => (
              <Check
                key={side}
                name={blessingName(side)}
                words={`+${health} health, +${healthRegeneration} health regeneration`}
                checked={team.blessings.includes(side)}
                toggle={() => change({ ...team, blessings: toggled(team.blessings, side) })}
              />
            ))}
          </ul>
          <h3>Ranks of titles</h3>
          <p className="quiet">Skills that are only for PvE go by them.</p>
          <ul className="titles">
            {basics.titles.map(({ name: title, highest: most }) => (
              <li key={title}>
                <label>
                  <span>{title.replace(" rank", "")}</span>
                  <Field
                    type="number"
                    min={0}
                    max={most}
                    value={team.titles[title] ?? 0}
                    write={(text) => {
                      const rank = Math.round(Math.min(most, Math.max(0, Number(text) || 0)));
                      change({ ...team, titles: { ...team.titles, [title]: rank } });
                    }}
                  />
                  <span className="quiet">of {most}</span>
                </label>
              </li>
            ))}
          </ul>
        </section>
        <section>
          <h3>Summoning stones</h3>
          <p className="quiet">One ally at a time, and the next one 10 minutes later.</p>
          <ul>
            {stones.map((item) => (
              <Check
                key={item}
                name={nameOfStone(item)}
                words=""
                checked={team.stones.includes(item)}
                toggle={() => change({ ...team, stones: toggled(team.stones, item) })}
              />
            ))}
          </ul>
        </section>
      </div>
    </section>
  );
}
