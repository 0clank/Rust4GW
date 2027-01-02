// What somebody has besides the skills: attributes, armor with its insignias and runes, and weapons, each with what it gives.

import type { Game, Numbers, Sum } from "../build-editor/numbers";
import { weakness } from "../build-editor/rules";
import { newTeam, PIECES, withSet, type Held, type Member, type Piece } from "../build-editor/team";
import { PIECE_NAMES, wordsOfUpgrade, wordsOfWeapon, WORDS_OF_USE } from "../build-editor/words";
import { capital } from "../site/words";

/** Without consumables, which belong to a team. */
export function Worn({ game, member }: { game: Game; member: Member }) {
  const team = newTeam(game.basics);
  const { ranks, health, energy, energyArrows, armor } = game.numbers(team, member);
  const pet = game.petOf(member);
  const attributes = Object.entries(ranks)
    .filter(([, { total }]) => total > 0)
    .sort(([, a], [, b]) => b.total - a.total);
  const sets = [member, ...member.otherSets].map((_, at) => withSet(member, at));
  return (
    <div className="worn">
      <dl className="worn-numbers">
        {[
          ["Health", health.total],
          ["Energy", energy.total],
          ["Energy regeneration", energyArrows.total],
          ["Armor", armor.total],
        ].map(([name, points]) => (
          <div key={name}>
            <dt>{name}</dt>
            <dd>{points}</dd>
          </div>
        ))}
      </dl>
      {attributes.length > 0 && (
        <section>
          <h3>Attributes</h3>
          <table>
            <tbody>
              {attributes.map(([name, sum]) => (
                <tr key={name}>
                  <td className="number">{sum.total}</td>
                  <th scope="row">{name}</th>
                  <td className="quiet">{wordsOfSum(sum)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      )}
      <Armor game={game} member={member} />
      {sets.map((own, at) => (
        <section key={at}>
          <h3>{sets.length === 1 ? "Weapons" : `Weapon set ${at + 1}`}</h3>
          {at > 0 && <TakenFor game={game} set={member.otherSets[at - 1]!} />}
          {[own.main, own.off].map((held, hand) => held && <InHand key={hand} game={game} held={held} ranks={at === 0 ? ranks : game.numbers(team, own).ranks} />)}
          {!own.main && !own.off && <p className="quiet">None chosen.</p>}
        </section>
      ))}
      {pet && (
        <section>
          <h3>Pet</h3>
          <p>
            {pet.evolution.name} {pet.animal.name}
          </p>
        </section>
      )}
    </div>
  );
}

/** "12 + 3 Superior Domination Magic + 1 Headgear", or nothing if it is only from points. */
const wordsOfSum = ({ parts: [first, ...more] }: Sum) => (more.length === 0 ? "" : [first!.points, ...more.map((it) => `${it.points} ${it.from}`)].join(" + "));

function Armor({ game, member }: { game: Game; member: Member }) {
  const headgear = game.headgearOf(member);
  const isPlain = PIECES.every((it) => !member.armor[it].insignia && !member.armor[it].rune);
  return (
    <section>
      <h3>Armor</h3>
      {isPlain ? (
        <p className="quiet">No insignias or runes chosen.{headgear && ` The headgear gives one more rank in ${headgear}.`}</p>
      ) : (
        <table className="worn-armor">
          <thead>
            <tr>
              <th>Piece</th>
              <th>Insignia</th>
              <th>Rune</th>
            </tr>
          </thead>
          <tbody>
            {PIECES.map((piece) => (
              <tr key={piece}>
                <th scope="row">
                  {PIECE_NAMES[piece]}
                  {piece === "head" && headgear && <small>+1 {headgear}</small>}
                </th>
                <Upgraded game={game} member={member} piece={piece} of="insignia" />
                <Upgraded game={game} member={member} piece={piece} of="rune" />
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </section>
  );
}

/** What it gives is only there once for the same on several pieces below each other. */
function Upgraded({ game, member: { armor }, piece, of }: { game: Game; member: Member; piece: Piece; of: "insignia" | "rune" }) {
  const mod = armor[piece][of];
  const above = PIECES[PIECES.indexOf(piece) - 1];
  const upgrade = mod === null ? undefined : game.upgrades.get(mod);
  if (!upgrade) return <td className="quiet">None</td>;
  return (
    <td>
      {upgrade.name}
      {(!above || armor[above][of] !== mod) && <small>{capital(wordsOfUpgrade(upgrade))}</small>}
    </td>
  );
}

function InHand({ game, held, ranks }: { game: Game; held: Held; ranks: Numbers["ranks"] }) {
  const weapon = game.weapons.get(held.weapon);
  const upgrades = [held.prefix, held.suffix, held.inscription, held.inherent].flatMap((it) => (it && game.upgrades.get(it)) || []);
  const less = weakness(game, held, ranks);
  return (
    <div className="worn-weapon">
      <p>
        <b>{capital(held.weapon)}</b>
        {held.attribute && <span className="quiet">{` needs ${held.needs} ${held.attribute}`}</span>}
      </p>
      {weapon && <p className="quiet">{capital(wordsOfWeapon(weapon))}{weapon.damage && held.customised && ", customised for +20% damage"}</p>}
      {less && <p className="fair">{less}</p>}
      {upgrades.length > 0 && (
        <ul>
          {upgrades.map((it) => (
            <li key={it.mod}>
              {it.name} <span className="quiet">{wordsOfUpgrade(it)}</span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

function TakenFor({ game, set: { uses, skills } }: { game: Game; set: Member["otherSets"][number] }) {
  const all = [...uses.map((it) => WORDS_OF_USE[it]), ...skills.map((it) => game.skillName(it))];
  return all.length === 0 ? null : <p className="quiet">For: {all.join("; ")}</p>;
}
