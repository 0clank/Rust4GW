// The Zaishen quests of today, or of another day: /today and /today?day=2027-01-02

import "../site/look.css";
import "../site/lists.css";
import "./style.css";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { linkToMissions, linkToPlaces, sharesOf, tenths } from "../leaderboard/words";
import { Classes } from "../measured/maps";
import { Bar } from "../site/bar";
import { SmallMap, type Crowd } from "../site/board";
import { follow, loadOutline } from "../site/load";
import { LoadingScreen } from "../site/loading";
import { openedTool } from "../site/needs";
import { linkTo } from "../site/now";
import { slugOf, type Outline } from "../site/data";
import { Portrait, Sign, SkillTile } from "../site/ui";
import { capital, clock, whyOf } from "../site/words";
import { askToday } from "./calls";
import { beginOf, dayAfter, endOf, isDay, questDay, questsOf, ZAISHEN } from "./rotation";
import { KINDS, SIGN_OF, timeLeft, whereIs, type QuestOfDay, type Target, type TeamOfDay, type Today } from "./today";

/** Days in the list, with today. */
const DAYS = 14;
const MINUTE = 60_000;

// In the time of whoever looks at the page
const dateOf = new Intl.DateTimeFormat("en-GB", { weekday: "long", day: "numeric", month: "long" });
const shortDate = new Intl.DateTimeFormat("en-GB", { weekday: "short", day: "numeric", month: "short" });
const timeOf = new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" });

const linkToDay = (day: string, today: string) => linkTo("today", null, { day: day === today ? null : day });

/** Draws the page again each minute, and loads it again once there are new quests. */
function useToday(isOther: boolean): { now: number; today: string } {
  const [opened] = useState(() => questDay(Date.now()));
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const look = () => {
      if (!isOther && questDay(Date.now()) !== opened) location.reload();
      else setNow(Date.now());
    };
    const timer = setInterval(look, MINUTE / 6);
    // A phone stops the timer while the page is not seen
    document.addEventListener("visibilitychange", look);
    return () => {
      clearInterval(timer);
      document.removeEventListener("visibilitychange", look);
    };
  }, []);
  return { now, today: questDay(now) };
}

export function TodayPage() {
  const [wanted] = useState(() => new URLSearchParams(location.search).get("day"));
  const chosen = wanted !== null && isDay(wanted) ? wanted : null;
  const { now, today } = useToday(chosen !== null);
  const [shown, setShown] = useState<Today | null>(null);
  const [failed, setFailed] = useState("");
  useEffect(() => {
    follow("today", () => askToday({ data: { day: chosen ?? today } })).then(setShown, (error: unknown) => setFailed(whyOf(error)));
  }, []);
  return (
    <>
      <Bar at="today" />
      {shown ? <Day of={shown} now={now} today={today} /> : <LoadingScreen of={openedTool("today")} failed={failed} />}
    </>
  );
}

function Day({ of: { day, quests }, now, today }: { of: Today; now: number; today: string }) {
  const isToday = day === today;
  const [begin, end] = [beginOf(day), endOf(day)];
  return (
    <main className="today">
      <header>
        <div>
          <h1>{isToday ? "Today's Zaishen quests" : `Zaishen quests from ${dateOf.format(begin)}`}</h1>
          <p>
            {isToday ? (
              <>
                New ones come in <b>{timeLeft(end - now)}</b>, at {timeOf.format(end)}.
              </>
            ) : (
              `They ${end < now ? "were" : "are"} there from ${timeOf.format(begin)} until ${timeOf.format(end)} on ${dateOf.format(end)}.`
            )}
          </p>
        </div>
        <nav aria-label="Other days">
          <a className="button" href={linkToDay(dayAfter(day, -1), today)}>
            <Sign of="left" size={14} />
            Day before
          </a>
          {!isToday && (
            <a className="button" href={linkTo("today", null)}>
              Today
            </a>
          )}
          <a className="button" href={linkToDay(dayAfter(day), today)}>
            Next day
            <Sign of="right" size={14} />
          </a>
        </nav>
      </header>
      <div className="quests-of-day">
        {quests.map((it) => (
          <Quest key={it.kind} of={it} />
        ))}
      </div>
      <NextDays today={today} shown={day} />
    </main>
  );
}

function Quest({ of }: { of: QuestOfDay }) {
  const { kind, name, map, targets, marks, isAboutRight, foes, page, wiki, team } = of;
  const [first] = targets;
  /** Most bounties are on one foe of the same name. */
  const alone = targets.length === 1 && first && slugOf(first.name) === slugOf(name) ? first : null;
  const where = whereIs(of);
  const buttons: [href: string, text: string][] = [
    ...(map?.hasGround ? [[linkTo("map-viewer", null, { map: map.slug, mode: "hard" }), "Open the map"] as [string, string]] : []),
    ...(page ? [[page, "Step by step"] as [string, string]] : []),
    ...(kind === "vanquish" && map && team?.isFromHere ? [[linkTo("vanquish-guide", map.slug), "Vanquish guide"] as [string, string]] : []),
    ...(first ? [[linkTo("foes", first.slug), "What it can do"] as [string, string]] : []),
  ];
  const seen = [
    ...(marks.length > 0 ? [`Golden: ${targets.length > 1 ? "they are" : "it is"} ${isAboutRight ? "about there" : "there"}`] : []),
    ...(foes.length > 0 ? ["Red: foes in hard mode"] : []),
    ...(marks.length === 0 && of.levels > 1 ? ["Level 1"] : []),
  ];
  return (
    <section className="pane quest-of-day" aria-label={KINDS[kind].what}>
      <div className="head">
        <Sign of={SIGN_OF[kind]} size={15} />
        <small>{KINDS[kind].what}</small>
        <a className="last" href={wiki} target="_blank" rel="noreferrer">
          Wiki page
        </a>
      </div>
      {map?.hasGround ? (
        <div className="ground-of-day">
          <Ground of={of} />
          {seen.length > 0 && <span>{seen.join(". ")}</span>}
        </div>
      ) : (
        <div className="ground-of-day">
          <p>We have no map of this place yet.</p>
        </div>
      )}
      <div className="name-of-day">
        {alone && <Portrait file={alone.picture} sign="skull" of={alone.profession} />}
        <div>
          <h2>{name}</h2>
          <p>{capital([alone?.profession, where].filter(Boolean).join(", "))}</p>
        </div>
        {alone && <Elites of={alone} />}
      </div>
      {!alone && targets.length > 0 && (
        <ul className="targets">
          {targets.map((it) => (
            <li key={it.slug}>
              <Portrait file={it.picture} sign="skull" of={it.profession} />
              <span>
                <a href={linkTo("foes", it.slug)}>{it.name}</a>
                <small>{it.profession && capital(it.profession)}</small>
              </span>
              <Elites of={it} />
            </li>
          ))}
        </ul>
      )}
      <div className="buttons-of-day">
        {buttons.map(([href, text]) => (
          <a key={text} className="button" href={href}>
            {text}
          </a>
        ))}
      </div>
      {team && (team.isFromHere ? <TeamHere of={team} kind={kind} /> : <TeamOverall of={team} kind={kind} why={whyNone(of)} />)}
    </section>
  );
}

const Elites = ({ of }: { of: Target }) =>
  of.elites.map((it) => <SkillTile key={it.name} name={it.name} profession={it.profession} elite title={`${it.name}, its elite skill`} />);

/** Why there is no team of this very map. */
const whyNone = ({ kind, isPlayable }: QuestOfDay): ReactNode =>
  isPlayable ? (
    <>
      Nobody has simulated enough runs here yet. <a href={kind === "mission" ? linkToMissions("hard") : linkToPlaces("hard")}>Help simulate</a>
    </>
  ) : (
    <>
      No team was tried here, because nobody has recorded the foes yet. <a href="/recordings">Send in a recording</a>
    </>
  );

function TeamHere({ of: { name, mode, result, link, members }, kind }: { of: TeamOfDay; kind: QuestOfDay["kind"] }) {
  const what = kind === "bounty" ? "Best team for the whole map" : "Best team";
  return (
    <div className="team-of-day">
      <h3>{`${what} in ${mode} mode`}</h3>
      <a href={link}>
        <b>{name}</b>
        <Sign of="right" size={14} />
      </a>
      <p>{[`Won ${sharesOf(result)} simulated runs`, ...(result.seconds ? [`${clock(result.seconds)} each`] : []), `${tenths(result.deaths)} deaths`].join(", ")}</p>
      <ul>
        {members.map((it, at) => (
          <li key={at}>
            <span>{it.name}</span>
            {it.skills.map((skill, slot) => (
              <SkillTile key={slot} {...skill} title={skill.name} />
            ))}
          </li>
        ))}
      </ul>
    </div>
  );
}

const TeamOverall = ({ of: { name, link, members }, kind, why }: { of: TeamOfDay; kind: QuestOfDay["kind"]; why: ReactNode }) => (
  <div className="team-of-day">
    <h3>{kind === "mission" ? "Best team in other missions" : "Best team on other maps"}</h3>
    <a href={link}>
      <b>{name}</b>
      <Sign of="right" size={14} />
    </a>
    <Classes of={members.map((it) => it.profession)} />
    <p>{why}</p>
  </div>
);

function Ground({ of: { map, marks, foes } }: { of: QuestOfDay }) {
  const [ground, setGround] = useState<Outline | null>(null);
  useEffect(() => void loadOutline(map!.id).then(setGround, console.error), []);
  const crowds = useMemo<Crowd[]>(() => [{ at: foes }, { at: marks, kind: "gold", boss: true }], [foes, marks]);
  return ground && <SmallMap map={map!.id} ground={ground} crowds={crowds} label={map!.name} href={linkTo("map-viewer", null, { map: map!.slug, mode: "hard" })} />;
}

function NextDays({ today, shown }: { today: string; shown: string }) {
  const days = Array.from({ length: DAYS }, (_, at) => dayAfter(today, at));
  return (
    <section className="pane next-days" aria-label="The next days">
      <div className="head">
        <h2>The next days</h2>
        <small>{`Each day begins at ${timeOf.format(beginOf(today))}`}</small>
      </div>
      <div className="scrolls-x">
        <table>
          <thead>
            <tr>
              <th>Day</th>
              {ZAISHEN.map((it) => (
                <th key={it}>{KINDS[it].name}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {days.map((day) => {
              const quests = questsOf(day);
              return (
                <tr key={day} className={day === shown ? "shown" : undefined}>
                  <td>
                    <a href={linkToDay(day, today)}>{day === today ? "Today" : shortDate.format(beginOf(day))}</a>
                  </td>
                  {ZAISHEN.map((it) => (
                    <td key={it} data-kind={KINDS[it].name}>
                      {quests[it]}
                    </td>
                  ))}
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </section>
  );
}
