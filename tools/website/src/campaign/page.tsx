// The four campaigns from their first quest to their last mission: /campaign. Each of them has its steps, and its way if one of our bots
// plays it.

import "../site/look.css";
import "../site/lists.css";
import "../database/style.css";
import "../community/picture.css";
import "../community/style.css";
import "./style.css";
import { Fragment, useEffect, useMemo, useRef, useState } from "react";
import { askPlayed, askPlayedQuests } from "../community/calls";
import { Legs } from "../community/legs";
import { placesFrom } from "../community/places";
import type { OneOfOurs } from "../community/routes";
import { Choice, useChosen, useFiles } from "../database/frame";
import { listed, stepOf } from "../database/words";
import { Bar } from "../site/bar";
import type { MapOf } from "../site/data";
import { LoadingPart, LoadingScreen } from "../site/loading";
import { NEEDS, openedTool } from "../site/needs";
import { linkTo } from "../site/now";
import { Sign, useNarrow } from "../site/ui";
import { capital, CLASSES, count } from "../site/words";
import { partsFor, type Campaign, type Chapter, type StoryPart } from "./story";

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
  const { files, failed } = useFiles(...NEEDS.campaign);
  const [drawn, setDrawn] = useState<ReadonlySet<string> | null>(null);
  useEffect(() => void askPlayedQuests().then((it) => setDrawn(new Set(it)), console.error), []);
  return (
    <>
      <Bar at="campaign" choose={chosen.choose} />
      {files ? <Opened campaigns={files.story.campaigns} maps={files.maps.maps} slug={slug} drawn={drawn} chosen={chosen} /> : <LoadingScreen of={openedTool("campaign")} failed={failed} />}
    </>
  );
}

function Opened({ campaigns, maps, slug, drawn, chosen }: { campaigns: Campaign[]; maps: readonly MapOf[]; slug: string | null; drawn: ReadonlySet<string> | null; chosen: ReturnType<typeof useChosen> }) {
  const isNarrow = useNarrow();
  const { address } = chosen;
  const has = (campaign: Campaign) => campaign.chapters.some((it) => it.parts.some((part) => part.slug === slug));
  const campaign = campaigns.find((it) => (slug === null ? it.slug === address.get("of") : has(it))) ?? campaigns[0]!;
  const own = campaign.chapters.flatMap((it) => it.parts).find((it) => it.slug === slug);
  const profession = own?.profession ?? CLASSES.find((it) => it === address.get("class")) ?? null;
  const parts = partsOf(campaign, profession);
  const part = own ?? (slug === null ? parts[0]! : null);
  const isDrawn = (it: StoryPart) => drawn?.has(it.slug) ?? false;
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
        {count(parts.length, "step")}, and our bots play {drawn ? parts.filter(isDrawn).length : "some"} of them. Those have their way on the maps.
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
      <Step key={part.slug} part={part} campaign={campaign} number={at + 1} before={parts[at - 1]} after={parts[at + 1]} profession={profession} link={link} maps={maps} />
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

function Step(props: { part: StoryPart; campaign: Campaign; number: number; before: StoryPart | undefined; after: StoryPart | undefined; profession: string | null; link: (it: StoryPart) => string; maps: readonly MapOf[] }) {
  const { part, campaign, number, before, after, profession, link, maps } = props;
  const [played, setPlayed] = useState<OneOfOurs[] | null>(null);
  const [failed, setFailed] = useState("");
  useEffect(() => {
    document.title = `${part.name} - Rust4GW`;
    askPlayed({ data: { slug: part.slug } }).then((it) => setPlayed(JSON.parse(it) as OneOfOurs[]), (error: unknown) => setFailed(String(error)));
  }, []);
  const chapter = campaign.chapters.find((it) => it.parts.includes(part))!;
  const condition = conditionOf(part, campaign);
  const names = new Map(campaign.chapters.flatMap((it) => it.parts.map((one) => [one.slug, one.name])));
  return (
    <section className="pane story-step">
      <div className="head">
        <h1>{part.name}</h1>
        <a className="button" href={linkTo("quests", part.slug)}>
          <Sign of="quest" size={15} />
          About the {part.isMission ? "mission" : "quest"}
        </a>
      </div>
      <p className="about">
        Step {number} of {campaign.name}, {part.isMission ? "a mission" : "a quest"} in the chapter "{chapter.name}".{condition && ` ${condition}.`}
      </p>
      {part.isMission && played?.some((it) => it.route.before === undefined) && (
        <p className="story-tour">
          <a className="button" href={linkTo("tours", part.slug)}>
            <Sign of="play" size={14} />
            Watch the tour in 3D
          </a>
        </p>
      )}
      {part.steps.length > 0 && (
        <>
          <h2>What to do</h2>
          <ol className="todo">
            {part.steps.map(stepOf).map(({ text, mark }, at) => (
              <li key={at}>
                {mark && <b>{mark}: </b>}
                {text}
              </li>
            ))}
          </ol>
        </>
      )}
      {played === null ? (
        failed ? <p className="about wrong">The way could not be loaded. {failed}</p> : <LoadingPart what="Loading the way" />
      ) : played.length === 0 ? (
        <p className="about quiet">None of our bots plays this yet, so there is no way to show.</p>
      ) : (
        <Ways of={part.slug} played={played} names={names} profession={profession} maps={maps} />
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

/** What our bot does on the way to a quest or mission, and how it plays it. */
function Ways({ of, played, names, profession, maps }: { of: string; played: OneOfOurs[]; names: ReadonlyMap<string, string>; profession: string | null; maps: readonly MapOf[] }) {
  const classes = played.flatMap((it) => it.route.profession ?? []);
  const [own, setOwn] = useState(classes.find((it) => it === profession) ?? classes[0] ?? null);
  const ways = played.filter((it) => it.route.before === undefined && (it.route.profession ?? own) === own);
  const before = played.filter((it) => it.route.before !== undefined);
  return (
    <>
      {before.length > 0 && (
        <>
          <h2>What our bot does before it</h2>
          {before.map((it) => (
            <Before key={it.route.id} one={it} maps={maps} />
          ))}
        </>
      )}
      {ways.length === 0 && <p className="about quiet">None of our bots plays this one itself yet.</p>}
      {ways.map(({ route, unseen }, at) => {
        const others = (route.quests ?? []).filter((it) => it !== of).flatMap((it) => names.get(it) ?? []);
        return (
          <Fragment key={route.id}>
            <h2>{ways.length === 1 ? "The way of our bot" : route.name}</h2>
            {at === 0 && classes.length > 1 && (
              <div className="story-class">
                <Choice label="Your class" options={classes.map((it) => ({ value: it, name: `As a ${it}` }))} value={own} choose={setOwn} />
              </div>
            )}
            {others.length > 0 && <p className="note-text">The bot plays it in one go with {listed(others)}.</p>}
            {route.about && <p className="note-text">{route.about}</p>}
            <Way route={route} unseen={unseen} maps={maps} />
          </Fragment>
        );
      })}
    </>
  );
}

/** A side quest or the way to an outpost, which is only drawn when somebody wants to see it. */
function Before({ one: { route, unseen }, maps }: { one: OneOfOurs; maps: readonly MapOf[] }) {
  const [isOpen, setOpen] = useState(false);
  return (
    <details className="story-before" onToggle={(event) => setOpen(event.currentTarget.open)}>
      <summary>
        <b>{route.name}</b> <span>{route.about}</span>
      </summary>
      {isOpen && <Way route={route} unseen={unseen} maps={maps} />}
    </details>
  );
}

function Way({ route, unseen, maps }: OneOfOurs & { maps: readonly MapOf[] }) {
  const placeOf = useMemo(() => placesFrom(maps, unseen), [maps, unseen]);
  return <Legs legs={route.legs} first={route.first} again={route.again} placeOf={placeOf} />;
}
