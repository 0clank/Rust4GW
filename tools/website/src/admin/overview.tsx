// The first page of the dashboard: what to do, how many people there are, and how the server is.

import { Fragment, useEffect, useState, type ReactNode } from "react";
import { LoadingPart } from "../site/loading";
import { GROUPS } from "../site/pages";
import { Sign } from "../site/ui";
import { amount, count } from "../site/words";
import { bytes, lasting, MEASURES, SPANS, type Measure, type Named, type Overview, type Span } from "./admin";
import { askOverview } from "./calls";
import { Columns, nameOfDay } from "./chart";
import { useAnswer } from "./page";

const DAY = 24 * 60 * 60 * 1000;
const AGAIN = 60_000;

export function OverviewPart() {
  const [span, setSpan] = useState<Span>(30);
  const { answer, failed, again } = useAnswer(() => askOverview({ data: { days: span } }), [span]);
  useEffect(() => {
    // Nobody has to load it again while it is open
    const timer = setInterval(() => document.visibilityState === "visible" && void again(), AGAIN);
    return () => clearInterval(timer);
  }, [again]);
  return (
    <>
      {failed && <p className="wrong">{failed}</p>}
      {answer ? <Shown of={answer} span={span} choose={setSpan} /> : !failed && <LoadingPart what="Counting everything" isBig />}
    </>
  );
}

function Shown({ of, span, choose }: { of: Overview; span: Span; choose: (span: Span) => void }) {
  const { users, stored, shared, comments, recordings, simulation, server } = of;
  const measures = Object.entries(MEASURES) as [Measure, (typeof MEASURES)[Measure]][];
  return (
    <>
      <ToDo of={of} />
      <ul className="admin-tiles">
        <Tile name="Accounts" value={amount(users.all)} about={`${amount(users.recent)} new in 7 days`} />
        <Tile name="Here in the last 7 days" value={amount(users.active)} about={users.all > 0 ? `${Math.round((users.active / users.all) * 100)}% of all accounts` : "nobody yet"} />
        <Tile name="Saved teams and routes" value={amount(stored.teams + stored.ways)} about={`${count(stored.teams, "team")}, ${count(stored.ways, "route")}`} />
        <Tile name="Shared with everybody" value={amount(shared.all)} about={`${amount(shared.hidden)} hidden`} />
        <Tile name="Comments on teams" value={amount(comments.all)} about={`${amount(comments.hidden)} hidden`} />
        <Tile name="Simulated runs" value={amount(simulation.runs)} about={`of ${count(simulation.teams, "team")}`} />
      </ul>
      <div className="admin-row">
        <h2>Each day</h2>
        <div className="toggles">
          {SPANS.map((it) => (
            <button key={it} type="button" aria-pressed={it === span} onClick={() => choose(it)}>
              {it} days
            </button>
          ))}
        </div>
      </div>
      <div className="charts">
        {measures.map(([key, { title, one }]) => (
          <Columns key={key} title={title} one={one} days={of.days} values={of.perDay[key]} />
        ))}
        <Checks of={simulation.checks} waiting={simulation.waiting} />
      </div>
      <div className="charts">
        <Bars title="Most opened pages" rows={of.pages.map((it) => ({ ...it, name: nameOfPage(it.name) }))} empty="Nobody was here in these days." />
        <Bars title="Most used parts of the API" rows={of.api} empty="Nobody has asked the public API in these days." />
        <section className="pane">
          <div className="head">
            <h2>Server</h2>
          </div>
          <dl className="facts">
            <Fact name="Running for">{lasting(server.since)}</Fact>
            <Fact name="Memory">{server.room ? `${bytes(server.memory)} of ${bytes(server.room)}` : bytes(server.memory)}</Fact>
            <Fact name="Database">{bytes(server.database)}</Fact>
            <Fact name="Recordings in it">{recordings.all > 0 ? `${amount(recordings.all)}, ${bytes(recordings.size)}` : "none"}</Fact>
            <Fact name="Last backup">{server.backup ? `${lasting(Date.now() - server.backup.at)} ago, ${bytes(server.backup.size)}` : "none yet"}</Fact>
            <Fact name="Backups kept">{amount(server.backup?.count ?? 0)}</Fact>
            <Fact name="Simulation">{simulation.version}</Fact>
            <Fact name="Runs of this version">{amount(simulation.current)}</Fact>
            <Fact name="Sign in by password">{amount(users.password)}</Fact>
            <Fact name="Sign in by Discord">{amount(users.discord)}</Fact>
            <Fact name="Blocked accounts">{amount(users.blocked)}</Fact>
          </dl>
        </section>
      </div>
      <details className="pane day-table">
        <summary>All days as a table</summary>
        <div className="scrolls-x">
          <table>
            <thead>
              <tr>
                <th>Day</th>
                {measures.map(([key, { title }]) => (
                  <th key={key} className="number">
                    {title}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {of.days.map((day, at) => ({ day, at })).reverse().map(({ day, at }) => (
                <tr key={day}>
                  <td>{nameOfDay(day)}</td>
                  {measures.map(([key]) => (
                    <td key={key} className="number">
                      {amount(of.perDay[key][at]!)}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </details>
    </>
  );
}

const Tile = ({ name, value, about }: { name: string; value: string; about: string }) => (
  <li className="pane">
    <h3>{name}</h3>
    <b>{value}</b>
    <small>{about}</small>
  </li>
);

const Fact = ({ name, children }: { name: string; children: ReactNode }) => (
  <div>
    <dt>{name}</dt>
    <dd>{children}</dd>
  </div>
);

const TOOLS = new Map<string, string>(GROUPS.flatMap(({ tools }) => tools.map((it) => [`/${it.key}`, it.name] as const)));
const OTHERS: Record<string, string> = { "/": "Start page", "/account": "Account", "/privacy": "What is stored", "/admin": "Admin dashboard", "/api": "About the API", "/recordings": "Send in recordings", "/cinema": "Fight cinema", "/other": "Something that is not there" };
const nameOfPage = (address: string) => TOOLS.get(address) ?? OTHERS[address] ?? address;

const MOST_BARS = 10;

/** A table with a bar in each row. */
function Bars({ title, rows, empty }: { title: string; rows: Named[]; empty: string }) {
  const most = Math.max(1, ...rows.map((it) => it.count));
  const [shown, rest] = [rows.slice(0, MOST_BARS), rows.slice(MOST_BARS)];
  return (
    <section className="pane">
      <div className="head">
        <h2>{title}</h2>
      </div>
      {rows.length === 0 ? (
        <p className="empty">{empty}</p>
      ) : (
        <dl className="bars">
          {[...shown, ...(rest.length > 0 ? [{ name: `${rest.length} others`, count: rest.reduce((sum, it) => sum + it.count, 0) }] : [])].map(({ name, count }) => (
            <Fragment key={name}>
              <dt>{name}</dt>
              <dd>
                <i style={{ "--part": Math.min(1, count / most) }} />
                {amount(count)}
              </dd>
            </Fragment>
          ))}
        </dl>
      )}
    </section>
  );
}

/** Whether visitors send runs that are true. */
function Checks({ of: { same, different, failed }, waiting }: { of: Overview["simulation"]["checks"]; waiting: number }) {
  return (
    <section className="pane">
      <div className="head">
        <h2>Runs that our server played again</h2>
      </div>
      <dl className="facts">
        <Fact name="Ended the same">{amount(same)}</Fact>
        <Fact name="Ended differently, so all runs of the team are gone">{amount(different)}</Fact>
        <Fact name="Could not be played">{amount(failed)}</Fact>
        <Fact name="Teams that still wait">{amount(waiting)}</Fact>
      </dl>
    </section>
  );
}

/** What an admin should look at. Nothing of this stops the website. */
function ToDo({ of: { shared, comments, recordings, server, has } }: { of: Overview }) {
  const isOld = !server.backup || Date.now() - server.backup.at > 2 * DAY;
  const all: { key: string; isBad: boolean; text: ReactNode }[] = [
    ...(shared.reported > 0
      ? [{ key: "reports", isBad: true, text: <><a href="/admin/reports">{count(shared.reported, "team, route or collection was", "teams, routes or collections were")} reported</a>, and somebody should look at it.</> }]
      : []),
    ...(comments.reported > 0 ? [{ key: "comments", isBad: true, text: <><a href="/admin/reports">{count(comments.reported, "comment was", "comments were")} reported</a>, and somebody should look at it.</> }] : []),
    ...(recordings.waiting > 0 ? [{ key: "recordings", isBad: false, text: <><a href="/admin/recordings">{count(recordings.waiting, "recording")}</a> can go into the database of the game.</> }] : []),
    ...(isOld ? [{ key: "backup", isBad: true, text: server.backup ? `The last backup is ${lasting(Date.now() - server.backup.at)} old. Look at the log of the container "backup".` : "There is no backup of the database yet. The first one is made a minute after the start." }] : []),
    ...(has.discord ? [] : [{ key: "discord", isBad: false, text: "Nobody can sign in with Discord yet. Coolify needs DISCORD_CLIENT_ID and DISCORD_CLIENT_SECRET for that." }]),
    ...(typeof has.bot === "object" ? [{ key: "bot", isBad: true, text: `The bot in Discord does not have its commands yet. ${has.bot.problem}` }] : []),
    ...(has.post === null ? [] : [{ key: "post", isBad: true, text: `The Zaishen quests of today are not in their channel of Discord. ${has.post}` }]),
    ...(has.bot === "off" && has.discord ? [{ key: "bot", isBad: false, text: "The bot is not in Discord yet. It needs DISCORD_PUBLIC_KEY in Coolify, and then its address in the Discord Developer Portal." }] : []),
    ...(has.mail ? [] : [{ key: "mail", isBad: false, text: "The website cannot send emails. Until Coolify has the SMTP values, you can give people a link for a new password under People." }]),
    ...(has.contact ? [] : [{ key: "contact", isBad: false, text: <>The page about <a href="/privacy">what is stored</a> says nothing about how to reach you. It shows what you write into CONTACT.</> }]),
  ];
  if (all.length === 0) return null;
  return (
    <section className="pane to-do">
      <div className="head">
        <h2>To do</h2>
      </div>
      <ul>
        {all.map(({ key, isBad, text }) => (
          <li key={key}>
            <span className={isBad ? "bad" : "quiet"}>
              <Sign of={isBad ? "warning" : "flag"} size={16} />
            </span>
            <span>{text}</span>
          </li>
        ))}
      </ul>
    </section>
  );
}
