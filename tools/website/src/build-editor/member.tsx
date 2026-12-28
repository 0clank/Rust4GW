// The chosen member beside the skills: professions, attributes and gear.

import { useMemo, useState } from "react";
import type { Hero } from "./facts";
import { Armor, Attributes, PetOf, SetTabs, Weapons } from "./gear";
import { type Game, type Sum } from "./numbers";
import { capital } from "../site/words";
import { heroGroups } from "./party";
import { mistakes, templateOf, withProfession, withSecondary, withTemplate } from "./rules";
import { withSet, type Member, type Team } from "./team";
import { Choose, hint, Menu, SumCard, useNarrow } from "./ui";

interface Props {
  game: Game;
  team: Team;
  at: number;
  free: Hero[];
  change: (member: Member) => void;
  /** Another member. */
  choose: (at: number) => void;
}

export function OneMember({ game, team, at, free, change, choose }: Props) {
  const member = team.members[at]!;
  const [chosenSet, chooseSet] = useState(0);
  // Undo and another build can take it away
  const set = Math.min(chosenSet, member.otherSets.length);
  const numbers = useMemo(() => game.numbers(team, withSet(member, set)), [game, team, member, set]);
  const wrong = mistakes(game, member);
  const isNarrow = useNarrow();
  const hero = game.facts.heroes.find((it) => it.id === member.hero);
  const professions = game.facts.professions.map(({ name }) => ({ value: name, text: capital(name) }));
  const shared = { game, team, member, numbers, change };
  const total = (name: string, sum: Sum) => (
    <div tabIndex={0} {...hint(() => <SumCard name={name} sum={sum} />)}>
      <dt>{name}</dt>
      <dd>{sum.total}</dd>
    </div>
  );
  return (
    <>
      <section className={`pane who of-${member.profession}`} aria-label={member.name}>
        <div className="head">
          {isNarrow ? (
            <Choose
              label="Member"
              hidden
              value={String(at)}
              groups={[{ choices: team.members.map((it, index) => ({ value: String(index), text: it.name })) }]}
              choose={(value) => choose(Number(value ?? 0))}
            />
          ) : (
            <h2>{member.name}</h2>
          )}
          {set > 0 && <small>with weapon set {set + 1}</small>}
          <Menu button="Code" kind="ghost last" stays>
            <TemplateCode game={game} member={member} change={change} />
          </Menu>
        </div>
        <dl className="totals">
          {total("Health", numbers.health)}
          {total("Energy", numbers.energy)}
          {total("Regeneration", numbers.energyArrows)}
          {total("Armor", numbers.armor)}
        </dl>
        <div className="professions">
          {member.hero !== null && (
            <Choose
              label="Hero"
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
          <Choose
            label="Profession"
            value={member.profession}
            disabled={Boolean(hero?.profession)}
            groups={[{ choices: professions }]}
            choose={(name) => name && change(withProfession(game, member, name))}
          />
          <Choose
            label="Second"
            value={member.secondary}
            none="None"
            groups={[{ choices: professions.filter((it) => it.value !== member.profession) }]}
            choose={(name) => change(withSecondary(game, member, name))}
          />
        </div>
        {wrong.length > 0 && (
          <ul className="mistakes">
            {wrong.map((it) => (
              <li key={it}>{it}</li>
            ))}
          </ul>
        )}
        <Attributes {...shared} />
      </section>
      <section className="pane gear" aria-label="Gear">
        <div className="head">
          <h2>Gear</h2>
          {member.hero === null && <SetTabs {...shared} set={set} chooseSet={chooseSet} />}
        </div>
        <div className="body">
          <Armor {...shared} />
          <Weapons {...shared} set={set} chooseSet={chooseSet} />
          <PetOf {...shared} />
        </div>
      </section>
    </>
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
    <div className="code">
      <label>
        <span>Template code</span>
        <input
          spellCheck={false}
          autoComplete="off"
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
      <p className="quiet" role="status">
        {said || "Paste a code from the game here to use it."}
      </p>
    </div>
  );
}
