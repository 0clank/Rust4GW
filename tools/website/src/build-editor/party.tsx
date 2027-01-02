// The whole team as a table: who is in it with which skills, ranks and gear. On a phone each member is a card.

import { useMemo } from "react";
import type { Hero } from "./facts";
import type { Game } from "./numbers";
import { linkTo } from "../site/now";
import { capital } from "../site/words";
import { mistakes, templateOf } from "./rules";
import { Slots } from "./skills";
import { MOST_HEROES, newMember, type Member, type Team } from "./team";
import { Choose, hint, Icon, Menu, SumCard } from "./ui";
import { armorOf, professionsOf, ranksOf, wordsOfSet } from "./words";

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
  /** Shows the build of this member to everybody. */
  share: (member: number) => void;
  say: (words: string) => void;
}

export function Party(props: Props) {
  const { team, at, free, change, choose } = props;
  return (
    <section className="pane party" aria-label="Team">
      <table>
        <thead>
          <tr>
            <th className="number">
              <span className="unseen">Number</span>
            </th>
            <th>Member</th>
            <th>Professions</th>
            <th>Skills</th>
            <th className="of-ranks">Attributes</th>
            <th className="of-armor">Insignia and runes</th>
            <th className="of-weapon">Weapon</th>
            <th className="number">Health</th>
            <th className="number">Energy</th>
            <th>
              <span className="unseen">More</span>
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
        <div className="add">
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

/** The builds of other players for this member. The page of a build then puts it on them: shared/build.tsx */
const linkToShared = ({ hero, profession }: Member) => linkTo(hero === null ? "builds" : "hero-builds", null, { class: profession, on: hero === null ? "you" : String(hero) });

function Row(props: Props & { member: Member; index: number; isShown: boolean }) {
  const { game, team, member, index, isShown, slot, change, choose, preset, share, say } = props;
  const numbers = useMemo(() => game.numbers(team, member), [game, team, member]);
  const wrong = mistakes(game, member);
  const put = (index: number, next: Member) => change({ ...team, members: team.members.map((it, own) => (own === index ? next : it)) });
  const copy = () =>
    navigator.clipboard.writeText(templateOf(game, member)).then(
      () => say(`The code of ${member.name} is copied. Paste it in the game to load it.`),
      () => say("The browser did not let the code be copied."),
    );
  return (
    <tr className={`of-${member.profession}`} aria-current={isShown} onClick={() => choose(index)}>
      <td className="place">{index + 1}</td>
      <td className="name">
        <button type="button" className="bare" aria-pressed={isShown}>
          {member.name}
        </button>
        {wrong.length > 0 && (
          <span className="flag" title={wrong.join("\n")}>
            {wrong.length}
            <span className="unseen"> {wrong.length === 1 ? "mistake" : "mistakes"}</span>
          </span>
        )}
      </td>
      <td className="professions" title={professionsOf(member)}>
        {capital(member.profession)} {member.secondary && <span className="quiet">{SHORT[member.secondary] ?? capital(member.secondary)}</span>}
      </td>
      <td className="skills" onClick={(event) => event.stopPropagation()}>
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
      <td className="of-ranks">{ranksOf(member, numbers)}</td>
      <td className="of-armor">{armorOf(game, member)}</td>
      <td className="of-weapon">{member.main || member.off ? capital(wordsOfSet(member)) : <span className="quiet">None</span>}</td>
      <td className="number health" {...hint(() => <SumCard name="Health" sum={numbers.health} />)}>
        {numbers.health.total}
      </td>
      <td className="number energy" {...hint(() => <SumCard name="Energy" sum={numbers.energy} />)}>
        {numbers.energy.total}
      </td>
      <td className="more" onClick={(event) => event.stopPropagation()}>
        <Menu button={<Icon of="menu" />} label={`More for ${member.name}`} kind="ghost">
          <button type="button" onClick={() => preset(index)}>
            Choose a preset build
          </button>
          <a className="button" href={linkToShared(member)}>
            Choose a shared build
          </a>
          <button type="button" disabled={member.skills.every((it) => it === 0)} onClick={() => share(index)}>
            Share this build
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
              className="danger"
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
