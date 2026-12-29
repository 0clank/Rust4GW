// The four campaigns from their first quest to their last mission: /campaign. Each of them has its steps, and its way if one of our bots
// plays it.

import "../site/look.css";
import "../site/lists.css";
import "../database/style.css";
import "../community/picture.css";
import "../community/style.css";
import "./style.css";
import { useEffect, useMemo, useRef, useState } from "react";
import { askOurs, askPlayed } from "../community/calls";
import { Legs } from "../community/legs";
import { placesFrom } from "../community/places";
import type { OneOfOurs } from "../community/routes";
import { Choice, useChosen, useFiles, Waiting } from "../database/frame";
import { Bar } from "../site/bar";
import type { MapOf } from "../site/data";
import { linkTo } from "../site/now";
import { Sign, useNarrow } from "../site/ui";
import { capital, CLASSES, count } from "../site/words";
import { partsFor, routesOf, type Campaign, type Chapter, type StoryPart } from "./story";

const partsOf = (campaign: Campaign, profession: string | null) => campaign.chapters.flatMap((it) => partsFor(it, profession));

/** When a quest or mission is not for everybody. */
function conditionOf({ isNative, onlyIf, profession }: StoryPart, { name }: Campaign): string {
  const all = [
    ...(profession ? [`for the ${profession}`] : []),
    ...(isNative === null ? [] : [isNative ? `if your character began in ${name}` : "if your character is from another campaign"]),
    ...(onlyIf ? [onlyIf] : []),
  ];
  return capital(all.join(", "));
}

/** `slug` is `null` for the list alone, which a wide screen shows with its first quest. */
export function CampaignPage({ slug }: { slug: string | null }) {
  const chosen = useChosen(slug === null ? "campaign" : undefined);
  const { files, failed } = useFiles("story", "maps");
  const [ours, setOurs] = useState<ReadonlySet<string> | null>(null);
  useEffect(() => void askOurs().then((it) => setOurs(new Set(it)), console.error), []);
  return (
    <>
      <Bar at="campaign" choose={chosen.choose} />
      {files ? <Opened campaigns={files.story.campaigns} maps={files.maps.maps} slug={slug} ours={ours} chosen={chosen} /> : <Waiting failed={failed} what="campaign" />}
    </>
  );
}

function Opened({ campaigns, maps, slug, ours, chosen }: { campaigns: Campaign[]; maps: readonly MapOf[]; slug: string | null; ours: ReadonlySet<string> | null; chosen: ReturnType<typeof useChosen> }) {
  const isNarrow = useNarrow();
  const { address } = chosen;
  const has = (campaign: Campaign) => campaign.chapters.some((it) => it.parts.some((part) => part.slug === slug));
  const campaign = campaigns.find((it) => (slug === null ? it.slug === address.get("of") : has(it))) ?? campaigns[0]!;
  const own = campaign.chapters.flatMap((it) => it.parts).find((it) => it.slug === slug);
  const profession = own?.profession ?? CLASSES.find((it) => it === address.get("class")) ?? null;
  const parts = partsOf(campaign, profession);
  const part = own ?? (slug === null ? parts[0]! : null);
  const isDrawn = (it: StoryPart) => ours !== null && routesOf(it.slug, (id) => ours.has(id)).length > 0;
  const link = (it: StoryPart) => linkTo("campaign", it.slug, { class: profession });
  if (!part) {
    return (
      <p className="starting">
        There is no quest or mission like that in the four campaigns. <a href={linkTo("campaign", null)}>See the campaigns</a>
      </p>
    );
  }
  const at = parts.indexOf(part);
  const list = (
    <nav className="pane story" aria-label="All steps of the campaign">
      <div className="ways">
        {campaigns.map((it) => (
          <a key={it.slug} href={linkTo("campaign", null, { of: it.slug, class: profession })} aria-current={it === campaign ? "page" : undefined}>
            {it.name}
          </a>
        ))}
      </div>
      <p className="story-about">
        {count(parts.length, "step")}, and our bots play {ours ? parts.filter(isDrawn).length : "some"} of them. Those have their way on the maps.
      </p>
      {campaign.chapters.some((it) => it.parts.some((one) => one.profession !== null)) && slug === null && (
        <div className="story-class">
          <Choice label="Your class" options={[{ value: null, name: "Without the quests of a class" }, ...CLASSES.map((it) => ({ value: it, name: `With those of the ${it}` }))]} value={profession} choose={(value) => chosen.set({ class: value })} />
        </div>
      )}
      <Chapters chapters={campaign.chapters} profession={profession} part={isNarrow && slug === null ? null : part} isDrawn={isDrawn} link={link} />
    </nav>
  );
  if (isNarrow && slug === null) return <main className="campaign">{list}</main>;
  return (
    <main className="campaign">
      {isNarrow ? (
        <nav className="crumbs" aria-label="Where you are">
          <a href={linkTo("campaign", null, { of: campaign.slug, class: profession })}>
            <Sign of="left" size={14} />
            All of {campaign.name}
          </a>
        </nav>
      ) : (
        list
      )}
      <Step key={part.slug} part={part} campaign={campaign} number={at + 1} before={parts[at - 1]} after={parts[at + 1]} link={link} maps={maps} />
    </main>
  );
}

function Chapters({ chapters, profession, part, isDrawn, link }: { chapters: Chapter[]; profession: string | null; part: StoryPart | null; isDrawn: (it: StoryPart) => boolean; link: (it: StoryPart) => string }) {
  const here = useRef<HTMLAnchorElement>(null);
  // Only the list moves. `scrollIntoView` would move the page as well
  useEffect(() => {
    const [link, box] = [here.current, here.current?.closest<HTMLElement>(".story-list")];
    if (link && box) box.scrollTop = link.offsetTop - box.clientHeight / 2;
  }, [part]);
  let number = 0;
  return (
    <div className="story-list">
      {chapters.map((it, at) => {
        const own = partsFor(it, profession);
        return own.length === 0 ? null : (
          <section key={at}>
            <h2>{it.name}</h2>
            <ol>
              {own.map((one) => (
                <li key={one.slug}>
                  <a href={link(one)} ref={one === part ? here : undefined} aria-current={one === part ? "page" : undefined}>
                    <i>{++number}</i>
                    <span className={one.isMission ? "is-mission" : undefined}>
                      {one.name}
                      {one.onlyIf && <small>{capital(one.onlyIf)}</small>}
                    </span>
                    {isDrawn(one) && (
                      <span className="is-drawn" title="With its way on the maps">
                        <Sign of="route" size={16} />
                      </span>
                    )}
                  </a>
                </li>
              ))}
            </ol>
          </section>
        );
      })}
    </div>
  );
}

/** What the quest log puts in front of some steps. */
const KINDS = [
  { name: "Bonus", of: /^\*\s*bonus\s*\*\s*/i },
  { name: "Optional", of: /^\*\s*optional\s*\*\s*/i },
  { name: "Later", of: /^added:\s*/i },
];

function Step(props: { part: StoryPart; campaign: Campaign; number: number; before: StoryPart | undefined; after: StoryPart | undefined; link: (it: StoryPart) => string; maps: readonly MapOf[] }) {
  const { part, campaign, number, before, after, link, maps } = props;
  const [played, setPlayed] = useState<OneOfOurs[] | null>(null);
  const [failed, setFailed] = useState("");
  useEffect(() => {
    document.title = `${part.name} - Rust4GW`;
    askPlayed({ data: { slug: part.slug } }).then((it) => setPlayed(JSON.parse(it) as OneOfOurs[]), (error: unknown) => setFailed(String(error)));
  }, []);
  const chapter = campaign.chapters.find((it) => it.parts.includes(part))!;
  const condition = conditionOf(part, campaign);
  return (
    <section className="pane story-step">
      <div className="head">
        <h1>{part.name}</h1>
      </div>
      <p className="about">
        Step {number} of {campaign.name}, {part.isMission ? "a mission" : "a quest"} in the chapter "{chapter.name}".{condition && ` ${condition}.`}
      </p>
      {part.steps.length > 0 && (
        <>
          <h2>What to do</h2>
          <ol className="todo">
            {part.steps.map((it, at) => {
              const kind = KINDS.find(({ of }) => of.test(it));
              return (
                <li key={at}>
                  {kind && <b>{kind.name}: </b>}
                  {kind ? it.replace(kind.of, "") : it}
                </li>
              );
            })}
          </ol>
        </>
      )}
      {played === null ? (
        <p className="about quiet">{failed ? `The way could not be loaded. ${failed}` : "Loading the way"}</p>
      ) : played.length === 0 ? (
        <p className="about quiet">None of our bots plays this yet, so there is no way to show.</p>
      ) : (
        played.map((it) => <Played key={it.route.id} one={it} maps={maps} isAlone={played.length === 1} />)
      )}
      <nav className="story-next" aria-label="Other steps">
        {before && (
          <a className="button" href={link(before)}>
            <Sign of="left" size={14} />
            <span>{before.name}</span>
          </a>
        )}
        {after && (
          <a className="button is-main" href={link(after)}>
            <span>{after.name}</span>
            <Sign of="right" size={14} />
          </a>
        )}
      </nav>
    </section>
  );
}

function Played({ one: { route, unseen }, maps, isAlone }: { one: OneOfOurs; maps: readonly MapOf[]; isAlone: boolean }) {
  const placeOf = useMemo(() => placesFrom(maps, unseen), [maps]);
  return (
    <>
      <h2>{isAlone ? "The way of our bot" : route.name}</h2>
      {route.about && <p className="note-text">{route.about}</p>}
      <Legs legs={route.legs} first={route.first} again={route.again} placeOf={placeOf} />
    </>
  );
}
