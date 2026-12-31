// The shopping list of one team: what somebody still needs for it, where that is, and what they have already.

import { useEffect, useRef, useState, type ReactNode } from "react";
import type { Game } from "../build-editor/numbers";
import type { Member } from "../build-editor/team";
import { listed, some } from "../database/words";
import { useAddress } from "../site/address";
import { useArrived } from "../site/arrived";
import { linkTo, remember } from "../site/now";
import { useOwned } from "../site/owned";
import { ClassTile, Menu, Sign, SkillTile, Tabs, useNarrow } from "../site/ui";
import { amount, count } from "../site/words";
import { HAVE, isOwned, readHave } from "../team-finder/have";
import { OpenButton } from "../team-finder/open";
import type { Capture, Seller, Sources, Town } from "./sources";
import { huntsFor, lessonsFor, type Rewarded } from "./stops";
import { chosenOf, LINKED, type Choice } from "./teams";
import { slugsOf, wantedOf, type Wanted, type WantedSkill, type WantedUpgrade } from "./wanted";

const GROUPS = ["Yours", "Known teams"] as const;

export function ShoppingList({ game, choices, sources }: { game: Game; choices: Choice[]; sources: Sources }) {
  const address = useAddress();
  const chosen = chosenOf(choices, address.get("team"));
  if (!chosen) return null;
  const choose = (key: string) => {
    address.set({ team: key });
    const { team } = chosenOf(choices, key)!;
    if (key === LINKED) return;
    remember({ tool: "shopping-list", title: team.name, note: "shopping list", link: linkTo("shopping-list", null, { team: key }) });
  };
  const pick = (
    <label className="choose">
      <span>What this team needs</span>
      <select value={chosen.key} onChange={(event) => choose(event.currentTarget.value)}>
        {GROUPS.map((group) => {
          const own = choices.filter((it) => it.group === group);
          return (
            own.length > 0 && (
              <optgroup key={group} label={group}>
                {own.map((it) => (
                  <option key={it.key} value={it.key}>
                    {it.note ? `${it.team.name}, ${it.note}` : it.team.name}
                  </option>
                ))}
              </optgroup>
            )
          );
        })}
      </select>
    </label>
  );
  return <OfTeam key={chosen.key} game={game} chosen={chosen} sources={sources} pick={pick} />;
}

type Tab = "elites" | "skills" | "runes";
type Tick = (slugs: string | readonly string[], isOwned: boolean) => void;

/** What one had when the list was opened is out of the way, and what is ticked since then stays in its place, crossed out. */
function useList(list: "elites" | "skills" | "runes") {
  const [owned, tick] = useOwned(list);
  const [first] = useState(owned);
  return { owned, tick, isDone: (slugs: readonly string[]) => slugs.every((it) => owned.has(it) && first.has(it)) };
}

function OfTeam({ game, chosen: { team }, sources, pick }: { game: Game; chosen: Choice; sources: Sources; pick: ReactNode }) {
  const isNarrow = useNarrow();
  const [tab, setTab] = useState<Tab>("elites");
  const [wanted] = useState(() => wantedOf(game, team));
  const elites = useList("elites");
  const skills = useList("skills");
  const runes = useList("runes");
  const missing = {
    elites: wanted.elites.filter((it) => !elites.owned.has(it.slug)),
    skills: wanted.skills.filter((it) => !skills.owned.has(it.slug)),
    runes: wanted.upgrades.flatMap((it) => slugsOf(it).filter((slug) => !runes.owned.has(slug))),
  };
  const gold = wanted.upgrades.reduce((sum, it) => sum + (sources.prices[it.mod] ?? 0) * slugsOf(it).filter((slug) => !runes.owned.has(slug)).length, 0);
  const { members } = team;
  const [have, setHave] = useState(() => readHave(""));
  useArrived(HAVE, () => setHave(readHave("")));
  const heroes = members.filter((it) => it.hero !== null && !isOwned(have, it.name)).map((it) => it.name);
  const parts = [
    ...(missing.elites.length > 0 ? [count(missing.elites.length, "elite")] : []),
    ...(missing.skills.length > 0 ? [count(missing.skills.length, "other skill")] : []),
    ...(missing.runes.length > 0 ? [`${count(missing.runes.length, "rune or insignia", "runes and insignias")} for about ${amount(gold)} gold`] : []),
  ];
  const panes: Record<Tab, ReactNode> = {
    elites: <Elites wanted={wanted.elites} {...elites} missing={missing.elites} members={members} sources={sources} />,
    skills: <Skills wanted={wanted.skills} {...skills} missing={missing.skills} members={members} sources={sources} />,
    runes: <Runes wanted={wanted.upgrades} {...runes} missing={missing.runes} members={members} sources={sources} gold={gold} />,
  };
  return (
    <main className="shopping">
      <header className="top">
        <h1 className="unseen">Shopping list</h1>
        {pick}
        <p>
          {parts.length > 0 ? <>You still need <b>{listed(parts)}</b>.</> : isEmpty(wanted) ? "Nobody in this team has a skill or a rune yet." : <b className="good">You have everything for this team.</b>}
          {heroes.length > 0 && (
            <>
              {" "}
              You don't have {listed(heroes)} yet, as <a href={linkTo("progress", null, { show: "heroes" })}>your heroes</a> say.
            </>
          )}
        </p>
        <OpenButton game={game} team={team} text="Open the team" isMain={false} />
      </header>
      {isNarrow ? panes[tab] : Object.entries(panes).map(([key, it]) => <div key={key} className="column">{it}</div>)}
      {isNarrow && (
        <Tabs
          tabs={[
            ["elites", named("Elites", missing.elites)],
            ["skills", named("Skills", missing.skills)],
            ["runes", named("Runes", missing.runes)],
          ]}
          at={tab}
          show={setTab}
        />
      )}
    </main>
  );
}

const isEmpty = ({ elites, skills, upgrades }: Wanted) => elites.length + skills.length + upgrades.length === 0;
const named = (name: string, { length }: readonly unknown[]) => (length > 0 ? `${name} (${length})` : name);

interface Pane<T> {
  wanted: readonly T[];
  owned: ReadonlySet<string>;
  tick: Tick;
  isDone: (slugs: readonly string[]) => boolean;
  members: readonly Member[];
  sources: Sources;
}

function Frame({ name, about, missing, tick, children, note }: { name: string; about: string; missing: readonly string[]; tick: Tick; children: ReactNode; note: ReactNode }) {
  const isNarrow = useNarrow();
  const hint = <p className="note">{note}</p>;
  /** What the last click on the button has ticked, so that it can be taken back. */
  const [last, setLast] = useState<readonly string[]>([]);
  const isUndo = missing.length === 0 && last.length > 0;
  const press = () => {
    tick(isUndo ? last : missing, !isUndo);
    setLast(isUndo ? [] : missing);
  };
  return (
    <section className="pane" aria-label={name}>
      <div className="head">
        <h2>{name}</h2>
        <small>{about}</small>
        {(missing.length > 0 || isUndo) && (
          <button type="button" className="ghost last" onClick={press}>
            {isUndo ? "Undo" : "I have them all"}
          </button>
        )}
      </div>
      <div className="scrolls">
        {children}
        {isNarrow && hint}
      </div>
      {!isNarrow && hint}
    </section>
  );
}

const Stop = ({ title, about, children }: { title: ReactNode; about?: ReactNode; children: ReactNode }) => (
  <section className="stop">
    <h3>
      {title}
      {about && <small>{about}</small>}
    </h3>
    <ul>{children}</ul>
  </section>
);

/** What one had before. It can still be unticked there. */
const Have = ({ many, children }: { many: number; children: ReactNode }) =>
  many > 0 && (
    <details className="stop have">
      <summary>{`You have ${many} already`}</summary>
      <ul>{children}</ul>
    </details>
  );

const namesOf = (by: readonly number[], members: readonly Member[]) => some(by.map((it) => (members[it]!.hero === null ? "you" : members[it]!.name)), 4);

function SkillRow({ wanted: { skill, slug, by }, owned, tick, members, from, others }: { wanted: WantedSkill; owned: ReadonlySet<string>; tick: Tick; members: readonly Member[]; from?: ReactNode; others?: ReactNode }) {
  const isOwned = owned.has(slug);
  return (
    <li className={isOwned ? "is-owned" : undefined}>
      <label>
        <input type="checkbox" checked={isOwned} onChange={(event) => tick(slug, event.currentTarget.checked)} aria-label={`I have ${skill.name}`} />
        <SkillTile {...skill} />
      </label>
      <span>
        <b>{skill.name}</b>
        <small>
          {from}
          {from && ", "}
          {`for ${namesOf(by, members)}`}
        </small>
      </span>
      {others}
    </li>
  );
}

const Others = ({ many, what, children }: { many: number; what: string; children: ReactNode }) =>
  many > 0 && (
    <Menu button={`${many} more`} label={`${many} more ${what}`} kind="ghost">
      {children}
    </Menu>
  );

const bossLink = ({ slug, map }: Capture) => linkTo("map-viewer", null, { foe: slug, map: map.slug, mode: "hard" });
const whenOf = ({ words }: Capture) => (words === "always there" || words === "was recorded there" ? "" : ` (${words === "somewhere on it" ? "place not known" : words})`);

const Quests = ({ rewarded, ...row }: { rewarded: readonly Rewarded[]; owned: ReadonlySet<string>; tick: Tick; members: readonly Member[] }) =>
  rewarded.length > 0 && (
    <Stop title="From quests">
      {rewarded.map(({ wanted, quests: [quest] }) => (
        <SkillRow
          key={wanted.slug}
          {...row}
          wanted={wanted}
          from={
            quest && (
              <>
                <a href={linkTo("quests", quest.slug)}>{quest.name}</a>
                {quest.at && ` in ${quest.at}`}
              </>
            )
          }
        />
      ))}
    </Stop>
  );

function Elites({ wanted, owned, tick, isDone, missing, members, sources }: Pane<WantedSkill> & { missing: readonly WantedSkill[] }) {
  const row = { owned, tick, members };
  const listed = wanted.filter((it) => !isDone([it.slug]));
  const have = wanted.filter((it) => isDone([it.slug]));
  const { maps, quests } = huntsFor(sources, listed);
  const slugs = missing.map((it) => it.slug);
  return (
    <Frame
      name="Elite skills"
      about={maps.length > 1 ? `on ${count(maps.length, "map")}` : ""}
      missing={slugs}
      tick={tick}
      note={
        <>
          Take a Signet of Capture along, and have the class of the elite as your first or second one.{" "}
          {slugs.length > 0 && <a href={linkTo("foes", null, { elite: "all", skills: slugs.join("."), mode: "hard" })}>See the bosses on the map</a>}
        </>
      }
    >
      {wanted.length === 0 && <p className="empty">This team has no elite skills.</p>}
      {maps.map(({ map, elites }) => (
        <Stop key={map.id} title={<a href={linkTo("map-viewer", null, { map: map.slug, mode: "hard" })}>{map.name}</a>} about={map.region}>
          {elites.map(({ wanted, boss, others }) => (
            <SkillRow
              key={wanted.slug}
              {...row}
              wanted={wanted}
              from={
                <>
                  <a href={bossLink(boss)}>{boss.name}</a>
                  {whenOf(boss)}
                </>
              }
              others={
                <Others many={others.length} what="bosses have it">
                  {others.map((it) => (
                    <a key={`${it.slug} ${it.map.id}`} className="button" href={bossLink(it)}>
                      {it.name}
                      <span className="quiet">{`${it.map.name}${whenOf(it)}`}</span>
                    </a>
                  ))}
                </Others>
              }
            />
          ))}
        </Stop>
      ))}
      <Quests rewarded={quests} {...row} />
      <Have many={have.length}>
        {have.map((it) => (
          <SkillRow key={it.slug} {...row} wanted={it} />
        ))}
      </Have>
    </Frame>
  );
}

const sellerLink = ({ slug }: Seller, { map }: Town) => linkTo("npcs", slug, { map });

/** What somebody wants besides gold, for those of whom the wiki says it. */
const ASKS: Record<string, string> = {
  // https://wiki.guildwars.com/wiki/Kurzick_Bureaucrat and https://wiki.guildwars.com/wiki/Luxon_Scavenger
  "Kurzick Bureaucrat": "3,000 Kurzick faction each, from rank 1 of the title on",
  "Luxon Scavenger": "3,000 Luxon faction each, from rank 1 of the title on",
  // https://wiki.guildwars.com/wiki/Lightbringer_Signet
  "Seeker of Whispers": "for a rank of the Lightbringer title",
  // https://wiki.guildwars.com/wiki/Sunspear_Rebirth_Signet
  Runduk: "for the rank of a Sunspear Sergeant",
};
const asksOf = ({ name, forHeroPoints }: Seller) => ASKS[name] ?? (forHeroPoints ? "for a hero skill point each" : "");

function Skills({ wanted, owned, tick, isDone, missing, members, sources }: Pane<WantedSkill> & { missing: readonly WantedSkill[] }) {
  const row = { owned, tick, members };
  const listed = wanted.filter((it) => !isDone([it.slug]));
  const have = wanted.filter((it) => isDone([it.slug]));
  const { towns, quests } = lessonsFor(sources, listed);
  return (
    <Frame
      name="Other skills"
      about={towns.length > 1 ? `in ${count(towns.length, "town")}` : ""}
      missing={missing.map((it) => it.slug)}
      tick={tick}
      note="A skill point and up to 1,000 gold each. Heroes can use every skill that is unlocked on your account, but what you play yourself, this character has to learn."
    >
      {wanted.length === 0 && <p className="empty">This team has no other skills.</p>}
      {towns.flatMap(({ town, sellers }) =>
        sellers.map(({ seller, skills }) => (
          <Stop
            key={`${town.name} ${seller.slug}`}
            title={town.map ? <a href={linkTo("map-viewer", null, { map: town.map })}>{town.name}</a> : town.name}
            about={
              <span>
                <a href={sellerLink(seller, town)}>{seller.name}</a>
                {asksOf(seller) && `, ${asksOf(seller)}`}
              </span>
            }
          >
            {skills.map(({ wanted, others }) => (
              <SkillRow
                key={wanted.slug}
                {...row}
                wanted={wanted}
                others={
                  <Others many={others.length} what="trainers have it">
                    {others.map((it) => (
                      <a key={it.seller.slug} className="button" href={sellerLink(it.seller, it.town)}>
                        {it.town.name}
                        <span className="quiet">{it.seller.name}</span>
                      </a>
                    ))}
                  </Others>
                }
              />
            ))}
          </Stop>
        )),
      )}
      <Quests rewarded={quests} {...row} />
      <Have many={have.length}>
        {have.map((it) => (
          <SkillRow key={it.slug} {...row} wanted={it} />
        ))}
      </Have>
    </Frame>
  );
}

/** Is ticked, and half of it if only some have theirs. */
function SomeBox({ isAll, isSome, change, label }: { isAll: boolean; isSome: boolean; change: (is: boolean) => void; label: string }) {
  const box = useRef<HTMLInputElement>(null);
  useEffect(() => {
    box.current!.indeterminate = isSome && !isAll;
  }, [isSome, isAll]);
  return <input ref={box} type="checkbox" checked={isAll} aria-label={label} onChange={(event) => change(event.currentTarget.checked)} />;
}

function UpgradeRow({ wanted, owned, tick, members, price }: { wanted: WantedUpgrade; owned: ReadonlySet<string>; tick: Tick; members: readonly Member[]; price: number | undefined }) {
  const slugs = slugsOf(wanted);
  const left = slugs.filter((it) => !owned.has(it)).length;
  return (
    <li className={left === 0 ? "is-owned" : undefined}>
      <label>
        <SomeBox isAll={left === 0} isSome={left < slugs.length} change={(is) => tick(slugs, is)} label={`I have ${wanted.name}`} />
        {wanted.profession ? (
          <ClassTile of={wanted.profession} />
        ) : (
          <span className="class-tile of-nobody" title="For all classes">
            <Sign of="gem" size={14} />
          </span>
        )}
      </label>
      <span>
        <b>{slugs.length > 1 ? `${slugs.length} × ${wanted.name}` : wanted.name}</b>
        <span className="wearers">
          {wanted.by.map(({ member, slugs: own }) => {
            const { hero, name } = members[member]!;
            const has = own.every((it) => owned.has(it));
            return (
              <button key={member} type="button" className="ghost" aria-pressed={has} title={has ? "Has it" : "Needs it"} onClick={() => tick(own, !has)}>
                {`${hero === null ? "You" : name}${own.length > 1 ? ` × ${own.length}` : ""}`}
              </button>
            );
          })}
        </span>
      </span>
      {price !== undefined && (
        <span className="price">
          {amount(price * Math.max(1, left))}
          {left > 1 && <small>{`${amount(price)} each`}</small>}
        </span>
      )}
    </li>
  );
}

/** So many towns with a trader are named. */
const TOWNS = 4;

function Runes({ wanted, owned, tick, isDone, missing, members, sources, gold }: Pane<WantedUpgrade> & { missing: readonly string[]; gold: number }) {
  const row = (it: WantedUpgrade) => <UpgradeRow key={it.mod} wanted={it} owned={owned} tick={tick} members={members} price={sources.prices[it.mod]} />;
  const listed = wanted.filter((it) => !isDone(slugsOf(it)));
  const have = wanted.filter((it) => isDone(slugsOf(it)));
  const traders = sources.runeTraders
    .flatMap((at) => {
      const seller = sources.sellers[at]!;
      return seller.towns.map((it) => ({ seller, town: sources.towns[it]! })).filter(({ town }) => town.effort === 0);
    })
    .sort((a, b) => a.town.name.localeCompare(b.town.name));
  return (
    <Frame
      name="Runes and insignias"
      about={gold > 0 ? `about ${amount(gold)} gold` : ""}
      missing={missing}
      tick={tick}
      note="Prices go up and down with what players buy and sell. These are from one look at a rune trader. A trader can also be out of one."
    >
      {wanted.length === 0 ? (
        <p className="empty">Nobody in this team has a rune or an insignia yet.</p>
      ) : (
        <Stop
          title="Rune traders"
          about={
            <>
              {traders.slice(0, TOWNS).map(({ seller, town }) => (
                <a key={`${seller.slug} ${town.name}`} href={sellerLink(seller, town)} title={seller.name}>
                  {town.name}
                </a>
              ))}
              <a href={linkTo("npcs", null, { trades: "runes" })}>All of them</a>
            </>
          }
        >
          {listed.map(row)}
        </Stop>
      )}
      <Have many={have.length}>{have.map(row)}</Have>
    </Frame>
  );
}
