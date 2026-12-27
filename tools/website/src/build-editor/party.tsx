// The whole team as a table: who is in it with which skills, ranks and gear. On a phone each member is a card.

import { useMemo } from "preact/hooks";
import type { Hero } from "./facts";
import { professionsOf } from "./library";
import { type Game, type Numbers } from "./numbers";
import { capital } from "../site/words";
import { mistakes, templateOf } from "./rules";
import { Slots } from "./skills";
import { MOST_HEROES, newMember, PIECES, type Member, type Team } from "./team";
import { Choose, hint, Icon, Menu, SumCard } from "./ui";
import { wordsOfSet } from "./words";

/** As the game writes them behind a name: https://wiki.guildwars.com/wiki/Profession */
const SHORT: Record<string, string> = {
  warrior: "W",
  ranger: "R",
  monk: "Mo",
  necromancer: "N",
  mesmer: "Me",
  elementalist: "E",
  assassin: "A",
  ritualist: "Rt",
  paragon: "P",
  dervish: "D",
};

/** "16 Domination, 10 Inspiration", only those that the member has put points into. */
function ranksOf(member: Member, { ranks }: Numbers): string {
  return Object.keys(member.points)
    .filter((it) => member.points[it]! > 0 && ranks[it])
    .sort((a, b) => ranks[b]!.total - ranks[a]!.total)
    .map((it) => `${ranks[it]!.total} ${it.replace(/ (?:Magic|Prayers|Mastery|Arts|Power)$/, "")}`)
    .join(", ");
}

/** "Shaman's, Superior Vigor": what is on most pieces, and without the runes that are seen in the ranks. */
function armorOf(game: Game, { armor }: Member): string {
  const nameOf = (mod: string | null) => (mod ? game.upgrades.get(mod)?.name : undefined);
  const each = (names: (string | undefined)[]) => [...new Set(names.filter((it) => it !== undefined))];
  const insignias = each(PIECES.map((it) => nameOf(armor[it].insignia)));
  const runes = each(PIECES.map((it) => nameOf(armor[it].rune))).filter((it) => it.endsWith("Vigor"));
  return [...insignias, ...runes].join(", ");
}

export function heroGroups(heroes: Hero[]) {
  const asChoice = (hero: Hero) => ({ value: String(hero.id), text: hero.name });
  const professions = [...new Set(heroes.map((it) => it.profession))].filter((it) => it !== null).sort();
  return [
    ...professions.map((name) => ({
      name: capital(name),
      choices: heroes.filter((it) => it.profession === name).map(asChoice),
    })),
    { name: "Any profession", choices: heroes.filter((it) => it.profession === null).map(asChoice) },
  ];
}

interface Props {
  game: Game;
  team: Team;
  at: number;
  slot: number;
  free: Hero[];
  change: (team: Team) => void;
  /** Without a slot the one that was chosen stays. */
  choose: (member: number, slot?: number) => void;
  /** Opens the presets for this member. */
  preset: (member: number) => void;
  say: (words: string) => void;
}

export function Party(props: Props) {
  const { team, at, free, change, choose } = props;
  return (
    <section class="pane party" aria-label="Team">
      <table>
        <thead>
          <tr>
            <th class="number">
              <span class="unseen">Number</span>
            </th>
            <th>Member</th>
            <th>Professions</th>
            <th>Skills</th>
            <th class="of-ranks">Attributes</th>
            <th class="of-armor">Insignia and runes</th>
            <th class="of-weapon">Weapon</th>
            <th class="number">Health</th>
            <th class="number">Energy</th>
            <th>
              <span class="unseen">More</span>
            </th>
          </tr>
        </thead>
        <tbody>
          {team.members.map((member, index) => (
            <Row key={member.hero ?? "you"} {...props} member={member} index={index} isShown={index === at} />
          ))}
        </tbody>
      </table>
      {team.members.length <= MOST_HEROES && (
        <div class="add">
          <Choose
            label="Add a hero"
            hidden
            value={null}
            none="Add a hero"
            groups={heroGroups(free)}
            choose={(id) => {
              const hero = free.find((it) => String(it.id) === id);
              if (!hero) return;
              change({ ...team, members: [...team.members, newMember(hero.id, hero.name, hero.profession ?? "warrior")] });
              choose(team.members.length, 0);
            }}
          />
        </div>
      )}
    </section>
  );
}

function Row(props: Props & { member: Member; index: number; isShown: boolean }) {
  const { game, team, member, index, isShown, slot, change, choose, preset, say } = props;
  const numbers = useMemo(() => game.numbers(team, member), [game, team, member]);
  const wrong = mistakes(game, member);
  const put = (index: number, next: Member) => change({ ...team, members: team.members.map((it, own) => (own === index ? next : it)) });
  const copy = () =>
    navigator.clipboard.writeText(templateOf(game, member)).then(
      () => say(`The code of ${member.name} is copied. Paste it in the game to load it.`),
      () => say("The browser did not let the code be copied."),
    );
  return (
    <tr class={`of-${member.profession}`} aria-current={isShown} onClick={() => choose(index)}>
      <td class="place">{index + 1}</td>
      <td class="name">
        <button type="button" class="bare" aria-pressed={isShown}>
          {member.name}
        </button>
        {wrong.length > 0 && (
          <span class="flag" title={wrong.join("\n")}>
            {wrong.length}
            <span class="unseen"> {wrong.length === 1 ? "mistake" : "mistakes"}</span>
          </span>
        )}
      </td>
      <td class="professions" title={professionsOf(member)}>
        {capital(member.profession)} {member.secondary && <span class="quiet">{SHORT[member.secondary] ?? capital(member.secondary)}</span>}
      </td>
      <td class="skills" onClick={(event) => event.stopPropagation()}>
        <Slots
          game={game}
          team={team}
          member={member}
          at={index}
          numbers={numbers}
          slot={isShown ? slot : null}
          change={(next) => put(index, next)}
          choose={(slot) => choose(index, slot)}
        />
      </td>
      <td class="of-ranks">{ranksOf(member, numbers)}</td>
      <td class="of-armor">{armorOf(game, member)}</td>
      <td class="of-weapon">{member.main || member.off ? capital(wordsOfSet(member)) : <span class="quiet">None</span>}</td>
      <td class="number health" {...hint(() => <SumCard name="Health" sum={numbers.health} />)}>
        {numbers.health.total}
      </td>
      <td class="number energy" {...hint(() => <SumCard name="Energy" sum={numbers.energy} />)}>
        {numbers.energy.total}
      </td>
      <td class="more" onClick={(event) => event.stopPropagation()}>
        <Menu button={<Icon of="menu" />} label={`More for ${member.name}`} kind="ghost">
          <button type="button" onClick={() => preset(index)}>
            Choose a preset build
          </button>
          <button type="button" onClick={() => void copy()}>
            Copy the code for the game
          </button>
          <button type="button" onClick={() => put(index, { ...member, skills: member.skills.map(() => 0) })}>
            Take off all skills
          </button>
          {member.hero !== null && (
            <button
              type="button"
              class="danger"
              onClick={() => {
                change({ ...team, members: team.members.filter((_, own) => own !== index) });
                choose(Math.max(0, props.at >= index ? props.at - 1 : props.at));
              }}
            >
              Remove {member.name}
            </button>
          )}
        </Menu>
      </td>
    </tr>
  );
}
