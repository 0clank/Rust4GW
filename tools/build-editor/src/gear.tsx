// Attributes, armor and weapons of a member.

import type { Upgrade, UpgradeKind, Weapon } from "./facts";
import { capital, type Game, type Numbers } from "./numbers";
import { weakness } from "./rules";
import { PIECES, type Held, type Member, type Piece } from "./team";
import { Choose, hint, SumCard } from "./ui";
import { wordsOfUpgrade } from "./words";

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
    <section>
      <div class="line">
        <h3>Attributes</h3>
        <p class={left < 0 ? "wrong" : "quiet"}>{left < 0 ? `${-left} points too many` : `${left} of ${all} points left`}</p>
      </div>
      <table class="attributes">
        <thead class="unseen">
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
                  {name === primary && <span class="quiet"> primary</span>}
                </th>
                <td class="steps">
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
                <td class="total" tabIndex={0} {...hint(() => <SumCard name={name} sum={all} />)}>
                  {all.total}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </section>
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
      <div class="line">
        <h3>Armor</h3>
        {!isSame && first && (
          <button type="button" class="plain" onClick={everywhere}>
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
        <p class="quiet">
          {headgear
            ? `The headgear of heroes goes by the rune on it: one more rank in ${headgear}.`
            : "The headgear of heroes gives one more rank in the attribute of the rune on it. There is none yet."}
        </p>
      )}
      <div class="pieces">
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
    <fieldset class="hand">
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
          <p class="quiet">{capital(wordsOfWeapon(weapon))}.</p>
          <div class="two">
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
          {less && <p class="less">{less}</p>}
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
            <label class="check">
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

export function Weapons(props: Props) {
  const { game, member, change } = props;
  const isBeside = (it: Weapon) => it.kind === "shield" || it.kind === "focus";
  const needsBoth = (held: Held | null) => (held ? (game.weapons.get(held.weapon)?.hands ?? 1) > 1 : false);
  return (
    <section>
      <h3>Weapons</h3>
      <div class="hands">
        <InHand
          {...props}
          label="Main hand"
          held={member.main}
          weapons={game.facts.weapons.filter((it) => !isBeside(it))}
          put={(main) => change({ ...member, main, off: needsBoth(main) ? null : member.off })}
        />
        {needsBoth(member.main) && !member.off ? (
          <p class="quiet">Nothing fits beside a {member.main!.weapon}, which needs both hands.</p>
        ) : (
          <InHand
            {...props}
            label="Off hand"
            held={member.off}
            weapons={game.facts.weapons.filter(isBeside)}
            put={(off) => change({ ...member, off })}
          />
        )}
      </div>
    </section>
  );
}
