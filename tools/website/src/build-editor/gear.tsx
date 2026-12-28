// Attributes, armor and weapons of a member.

import type { Upgrade, UpgradeKind, Weapon } from "./facts";
import { type Game, type Numbers } from "./numbers";
import { capital } from "../site/words";
import { weakness, withUses } from "./rules";
import { MOST_SETS, PIECES, USES, withSet, type Held, type Member, type Piece, type Team } from "./team";
import { Choose, hint, Icon, SkillCard, SkillPicture, SumCard } from "./ui";
import { wordsOfSet, wordsOfUpgrade, WORDS_OF_USE } from "./words";

interface Props {
  game: Game;
  member: Member;
  numbers: Numbers;
  change: (member: Member) => void;
}

export function Attributes({ game, member, numbers, change }: Props) {
  const { attributePoints: all, costs } = game.basics;
  const left = all - game.pointsUsed(member);
  const primary = game.profession(member.profession).attributes[0]?.name;
  const set = (name: string, rank: number) => change({ ...member, points: { ...member.points, [name]: rank } });
  return (
    <>
      <div className="line of-points">
        <h3>Attributes</h3>
        <p className={left < 0 ? "wrong" : "quiet"}>{left < 0 ? `${-left} points too many` : `${left} of ${all} points left`}</p>
      </div>
      <table className="attributes">
        <thead className="unseen">
          <tr>
            <th>Attribute</th>
            <th>Rank from points</th>
            <th>Rank with everything</th>
          </tr>
        </thead>
        <tbody>
          {game.attributesOf(member).map((name) => {
            const rank = member.points[name] ?? 0;
            const all = numbers.ranks[name]!;
            const next = game.costOf(rank + 1) - game.costOf(rank);
            return (
              <tr key={name}>
                <th scope="row">
                  {name}
                  {name === primary && <span className="quiet"> primary</span>}
                </th>
                <td className="steps">
                  <button type="button" aria-label={`Less ${name}`} disabled={rank === 0} onClick={() => set(name, rank - 1)}>
                    −
                  </button>
                  <span aria-live="polite">{rank}</span>
                  <button
                    type="button"
                    aria-label={`More ${name}`}
                    title={rank < costs.length - 1 ? `The next rank costs ${next}` : undefined}
                    disabled={rank === costs.length - 1 || next > left}
                    onClick={() => set(name, rank + 1)}
                  >
                    +
                  </button>
                </td>
                <td className="total" tabIndex={0} {...hint(() => <SumCard name={name} sum={all} />)}>
                  {all.total}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </>
  );
}

const PIECE_NAMES: Record<Piece, string> = { head: "Head", chest: "Chest", hands: "Hands", legs: "Legs", feet: "Feet" };

const byName = (a: Upgrade, b: Upgrade) => a.name.localeCompare(b.name);
const asChoice = (upgrade: Upgrade) => {
  const words = wordsOfUpgrade(upgrade);
  return { value: upgrade.mod, text: words ? `${upgrade.name}: ${words}` : upgrade.name };
};

export function Armor({ game, member, change }: Props) {
  const all = game.facts.upgrades;
  const own = capital(member.profession);
  const fitting = (kind: UpgradeKind) => {
    const of = (profession: string | null) =>
      all.filter((it) => it.kind === kind && it.profession === profession).sort(byName).map(asChoice);
    return [
      { name: own, choices: of(member.profession) },
      { name: "Every profession", choices: of(null) },
    ];
  };
  const insignias = fitting("insignias");
  const runes = fitting("runes").reverse();
  const set = (piece: Piece, more: Partial<Member["armor"][Piece]>) =>
    change({ ...member, armor: { ...member.armor, [piece]: { ...member.armor[piece], ...more } } });
  const first = member.armor.head.insignia;
  const isSame = PIECES.every((piece) => member.armor[piece].insignia === first);
  const everywhere = () => {
    const armor = { ...member.armor };
    for (const piece of PIECES) armor[piece] = { ...armor[piece], insignia: first };
    change({ ...member, armor });
  };
  const headgear = game.headgearOf(member);
  return (
    <section>
      <div className="line">
        <h3>Armor</h3>
        {!isSame && first && (
          <button type="button" className="plain" onClick={everywhere}>
            Insignia of the head on all pieces
          </button>
        )}
      </div>
      {member.hero === null ? (
        <Choose
          label="Headgear, one more rank in"
          value={member.headgear}
          none="Nothing"
          groups={[{ choices: game.profession(member.profession).attributes.map(({ name }) => ({ value: name, text: name })) }]}
          choose={(name) => change({ ...member, headgear: name })}
        />
      ) : (
        <p className="quiet">
          {headgear
            ? `The headgear of heroes goes by the rune on it: one more rank in ${headgear}.`
            : "The headgear of heroes gives one more rank in the attribute of the rune on it. There is none yet."}
        </p>
      )}
      <div className="pieces">
        {PIECES.map((piece) => (
          <fieldset key={piece}>
            <legend>{PIECE_NAMES[piece]}</legend>
            <Choose
              label={`Insignia on the ${piece}`}
              hidden
              value={member.armor[piece].insignia}
              none="No insignia"
              groups={insignias}
              choose={(insignia) => set(piece, { insignia })}
            />
            <Choose
              label={`Rune on the ${piece}`}
              hidden
              value={member.armor[piece].rune}
              none="No rune"
              groups={runes}
              choose={(rune) => set(piece, { rune })}
            />
          </fieldset>
        ))}
      </div>
    </section>
  );
}

/** The attribute of the member with the most ranks among those that the weapon can need. */
function bestFor(game: Game, member: Member, weapon: Weapon): string | null {
  const all = game.usualAttributesFor(weapon);
  const own = game.attributesOf(member).filter((it) => all.includes(it));
  const [best] = own.sort((a, b) => (member.points[b] ?? 0) - (member.points[a] ?? 0));
  return best ?? all[0] ?? null;
}

const SLOTS: { kind: UpgradeKind; at: "prefix" | "suffix" | "inscription" | "inherent"; none: string; label: string }[] = [
  { kind: "prefixes", at: "prefix", none: "No prefix", label: "Prefix" },
  { kind: "suffixes", at: "suffix", none: "No suffix", label: "Suffix" },
  { kind: "inscriptions", at: "inscription", none: "No inscription", label: "Inscription" },
  { kind: "inherent", at: "inherent", none: "Nothing built in", label: "Built in" },
];

/** What a weapon does without upgrades. */
function wordsOfWeapon(weapon: Weapon): string {
  const words = [
    weapon.damage && `${weapon.damage[0]} to ${weapon.damage[1]} damage`,
    weapon.attackTime && `one attack in ${weapon.attackTime} s`,
    weapon.armor && `+${weapon.armor} armor`,
    weapon.energy && `+${weapon.energy} energy`,
    weapon.fasterRecharge && `${weapon.fasterRecharge}% chance to halve the recharge of skills of its attribute`,
  ];
  return words.filter(Boolean).join(", ");
}

function InHand(props: Props & { label: string; held: Held | null; weapons: Weapon[]; put: (held: Held | null) => void }) {
  const { game, member, numbers, label, held, weapons, put } = props;
  const weapon = held && game.weapons.get(held.weapon);
  const less = held && weakness(game, held, numbers.ranks);
  const choose = (name: string | null) => {
    const chosen = name ? game.weapons.get(name) : undefined;
    if (!chosen) return put(null);
    // Upgrades that also fit on the new one stay on it
    const stays = (at: (typeof SLOTS)[number]) => {
      const mod = held?.[at.at] ?? null;
      return mod && game.upgradesFor(chosen, at.kind).some((it) => it.mod === mod) ? mod : null;
    };
    const [prefix, suffix, inscription, inherent] = SLOTS.map(stays);
    put({
      weapon: chosen.name,
      attribute: bestFor(game, member, chosen),
      // The least that weapons with the most damage need
      needs: 9,
      prefix: prefix!,
      suffix: suffix!,
      inscription: inscription!,
      inherent: inherent!,
      customised: held?.customised ?? true,
    });
  };
  return (
    <fieldset className="hand">
      <legend>{label}</legend>
      <Choose
        label={`Weapon in the ${label.toLowerCase()}`}
        hidden
        value={held?.weapon ?? null}
        none="Nothing"
        groups={[{ choices: weapons.map((it) => ({ value: it.name, text: capital(it.name) })) }]}
        choose={choose}
      />
      {held && weapon && (
        <>
          <p className="quiet">{capital(wordsOfWeapon(weapon))}.</p>
          <div className="two">
            <Choose
              label="Needs"
              value={held.attribute}
              groups={[
                {
                  choices: game.attributesFor(weapon).map((name) => ({
                    value: name,
                    text: game.usualAttributesFor(weapon).includes(name) ? name : `${name} (anniversary ${weapon.name})`,
                  })),
                },
              ]}
              choose={(attribute) => put({ ...held, attribute })}
            />
            <Choose
              label="Rank"
              value={String(held.needs)}
              groups={[{ choices: Array.from({ length: 14 }, (_, rank) => ({ value: String(rank), text: String(rank) })) }]}
              choose={(rank) => put({ ...held, needs: Number(rank) })}
            />
          </div>
          {less && <p className="less">{less}</p>}
          {SLOTS.map((slot) => {
            const choices = game.upgradesFor(weapon, slot.kind).sort(byName).map(asChoice);
            if (choices.length === 0) return null;
            return (
              <Choose
                key={slot.at}
                label={slot.label}
                value={held[slot.at]}
                none={slot.none}
                groups={[{ choices }]}
                choose={(mod) => put({ ...held, [slot.at]: mod })}
              />
            );
          })}
          {weapon.damage && (
            <label className="check">
              <input
                type="checkbox"
                checked={held.customised}
                onChange={(event) => put({ ...held, customised: event.currentTarget.checked })}
              />
              Customised: +20% damage
            </label>
          )}
        </>
      )}
    </fieldset>
  );
}

interface SetProps extends Props {
  team: Team;
  /** The weapon set in the hands, 0 for the first one. */
  set: number;
  chooseSet: (at: number) => void;
}

export function Weapons(props: SetProps) {
  const { game, member, change, set } = props;
  const now = withSet(member, set);
  const put = (hands: Partial<Pick<Member, "main" | "off">>) => {
    if (set === 0) return change({ ...member, ...hands });
    change({ ...member, otherSets: member.otherSets.map((it, at) => (at === set - 1 ? { ...it, ...hands } : it)) });
  };
  const isBeside = (it: Weapon) => it.kind === "shield" || it.kind === "focus";
  const needsBoth = (held: Held | null) => (held ? (game.weapons.get(held.weapon)?.hands ?? 1) > 1 : false);
  return (
    <section>
      <h3>{member.otherSets.length > 0 ? `Weapon set ${set + 1}: ${wordsOfSet(now)}` : "Weapons"}</h3>
      {set > 0 && <Uses {...props} />}
      {set === 0 && member.otherSets.length > 0 && (
        <p className="quiet">You attack with this set, and hold it whenever no other set is for the moment.</p>
      )}
      <div className="hands">
        <InHand
          {...props}
          label="Main hand"
          held={now.main}
          weapons={game.facts.weapons.filter((it) => !isBeside(it))}
          put={(main) => put({ main, off: needsBoth(main) ? null : now.off })}
        />
        {needsBoth(now.main) && !now.off ? (
          <p className="quiet">Nothing fits beside a {now.main!.weapon}, which needs both hands.</p>
        ) : (
          <InHand {...props} label="Off hand" held={now.off} weapons={game.facts.weapons.filter(isBeside)} put={(off) => put({ off })} />
        )}
      </div>
    </section>
  );
}

/** The weapon sets that the player changes between. */
export function SetTabs({ member, change, set, chooseSet }: Pick<SetProps, "member" | "change" | "set" | "chooseSet">) {
  const { otherSets } = member;
  const add = () => {
    change({ ...member, otherSets: [...otherSets, { main: null, off: null, uses: [], skills: [] }] });
    chooseSet(otherSets.length + 1);
  };
  return (
    <div className="sets">
      {[member, ...otherSets].map((it, at) => (
        <button key={at} type="button" className="ghost" aria-pressed={at === set} title={wordsOfSet(it)} onClick={() => chooseSet(at)}>
          Set {at + 1}
        </button>
      ))}
      {otherSets.length < MOST_SETS - 1 && (
        <button type="button" className="ghost" aria-label="Add a weapon set" title="Add a weapon set" onClick={add}>
          <Icon of="plus" />
        </button>
      )}
    </div>
  );
}

function Uses({ game, team, member, numbers, change, set, chooseSet }: SetProps) {
  const { uses, skills } = member.otherSets[set - 1]!;
  const first = game.numbers(team, member);
  const remove = () => {
    change({ ...member, otherSets: member.otherSets.filter((_, at) => at !== set - 1) });
    chooseSet(set - 1);
  };
  const toggled = <T,>(all: T[], it: T) => (all.includes(it) ? all.filter((other) => other !== it) : [...all, it]);
  const bar = member.skills.filter((id) => game.skills.has(id));
  const isUsed = uses.length > 0 || bar.some((id) => skills.includes(id));
  const { health, energy, armor } = numbers;
  return (
    <fieldset className="uses">
      <legend>In a fight you take it for</legend>
      {USES.map((use) => (
        <label key={use} className="check">
          <input
            type="checkbox"
            checked={uses.includes(use)}
            onChange={() => change(withUses(member, set, { uses: USES.filter((it) => toggled(uses, use).includes(it)), skills }))}
          />
          {WORDS_OF_USE[use]}
        </label>
      ))}
      {bar.length > 0 && (
        <div className="picks" role="group" aria-label="Skills that it is for">
          <span>These skills:</span>
          {bar.map((id) => (
            <button
              key={id}
              type="button"
              aria-pressed={skills.includes(id)}
              aria-label={game.skillName(id)}
              {...hint(() => <SkillCard game={game} skill={game.skills.get(id)!} numbers={numbers} team={team} />)}
              onClick={() => change(withUses(member, set, { uses, skills: toggled(skills, id) }))}
            >
              <SkillPicture game={game} id={id} />
            </button>
          ))}
        </div>
      )}
      {!isUsed && <p className="less">Nothing is chosen, so the simulation never takes this set.</p>}
      <p className="quiet">
        With it you have {health.total} health, {energy.total} energy and {armor.total} armor. With the first set it is {first.health.total},{" "}
        {first.energy.total} and {first.armor.total}.
      </p>
      <button type="button" className="plain" onClick={remove}>
        Remove set {set + 1}
      </button>
    </fieldset>
  );
}

/** Only for those who have a skill for one. */
export function PetOf({ game, member, change }: Props) {
  const pet = game.petOf(member);
  if (!pet) return null;
  const { animal, evolution } = pet;
  const words = (it: typeof evolution) => {
    const health = it.health === 0 ? "" : `${Math.abs(it.health)} ${it.health > 0 ? "more" : "less"} health, `;
    return `${it.name}: ${health}${it.damage.join(" to ")} damage`;
  };
  return (
    <section>
      <h3>Pet</h3>
      <div className="hands">
        <Choose
          label="Animal"
          value={animal.name}
          groups={[{ choices: game.facts.animals.map(({ name }) => ({ value: name, text: name })) }]}
          choose={(kind) => kind && change({ ...member, pet: { ...member.pet, kind } })}
        />
        <Choose
          label="Grown up as"
          value={evolution.name}
          groups={[{ choices: game.facts.evolutions.map((it) => ({ value: it.name, text: words(it) })) }]}
          choose={(name) => name && change({ ...member, pet: { ...member.pet, evolution: name } })}
        />
      </div>
      <p className="quiet">
        {pet.health} health, {evolution.damage.join(" to ")} {pet.damageType} damage with 12 ranks of Beast Mastery, one attack in {animal.attackTime} s
        {animal.eachFourthAttack && `, and each fourth one is ${animal.eachFourthAttack}`}.{" "}
        {animal.fasterMove > 0 ? `It walks ${animal.fasterMove}% faster than you.` : "It walks as fast as you."}
      </p>
    </section>
  );
}
