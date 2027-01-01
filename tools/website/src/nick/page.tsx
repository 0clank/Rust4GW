// What Nicholas the Traveler wants this week, where to farm it, and the way to him: /nicholas-the-traveler and /nicholas-the-traveler?week=2027-01-04

import "../site/look.css";
import "../site/lists.css";
import "../shared/style.css";
import "../community/picture.css";
import "../community/style.css";
import "./style.css";
import { useEffect, useState } from "react";
import { Bar } from "../site/bar";
import { loadNick, loadNickWeek } from "../site/load";
import { LoadingPart, LoadingScreen } from "../site/loading";
import { openedTool } from "../site/needs";
import { linkTo } from "../site/now";
import { ItemTile, Portrait, Sign } from "../site/ui";
import { amount as written, capital, count, whyOf } from "../site/words";
import { timeLeft } from "../today/today";
import { FarmsOf } from "./farms";
import type { NickRow, NickWeek, Trader } from "./nick";
import { PlaceOfNick } from "./there";
import { AllWeeks } from "./weeks-list";
import { dayOfWeek, MOST_GIFTS, weekFrom, wishAt } from "./weeks";

const MINUTE = 60_000;
const DAY = 24 * 60 * MINUTE;

// In the time of whoever looks at the page
const dateOf = new Intl.DateTimeFormat("en-GB", { weekday: "long", day: "numeric", month: "long" });
const timeOf = new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" });

/** "3 days", or "5 h 12 min" on the last day. */
const left = (milliseconds: number) => (milliseconds >= 2 * DAY ? count(Math.floor(milliseconds / DAY), "day") : timeLeft(milliseconds));

/** `from` is the moment when the week begins. */
export const linkToWeek = (from: number, now: number) => linkTo("nicholas-the-traveler", null, { week: wishAt(now).from === from ? null : dayOfWeek(from) });

function useMinutes(): number {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const look = () => setNow(Date.now());
    const timer = setInterval(look, MINUTE);
    // A phone stops the timer while the page is not seen
    document.addEventListener("visibilitychange", look);
    return () => {
      clearInterval(timer);
      document.removeEventListener("visibilitychange", look);
    };
  }, []);
  return now;
}

export function NickPage() {
  const now = useMinutes();
  const [asked] = useState(() => weekFrom(new URLSearchParams(location.search).get("week")));
  const { wish, from, until } = wishAt(asked ?? now);
  const [rows, setRows] = useState<readonly NickRow[] | null>(null);
  const [week, setWeek] = useState<NickWeek | null>(null);
  const [failed, setFailed] = useState("");
  useEffect(() => {
    loadNick().then(setRows, (error: unknown) => setFailed(whyOf(error)));
  }, []);
  useEffect(() => {
    // The week can end while the page is open
    loadNickWeek(wish.at).then(setWeek, (error: unknown) => setFailed(whyOf(error)));
  }, [wish.at]);
  return (
    <>
      <Bar at="nicholas-the-traveler" />
      {rows ? (
        <main className="nick">
          <Head row={rows[wish.at]!} from={from} until={until} now={now} />
          {week?.at === wish.at ? <Week key={week.at} of={week} /> : <LoadingPart what={failed || "Loading the farms"} />}
          <AllWeeks rows={rows} now={now} shown={from} />
        </main>
      ) : (
        <LoadingScreen of={openedTool("nicholas-the-traveler")} failed={failed} />
      )}
    </>
  );
}

function Head({ row, from, until, now }: { row: NickRow; from: number; until: number; now: number }) {
  const isNow = from <= now && now < until;
  const isOver = until <= now;
  return (
    <header>
      <ItemTile name={row.item} />
      <div>
        <h1>{`Nicholas the Traveler wants ${written(row.amount * MOST_GIFTS)} ${row.item}`}</h1>
        <p>
          {isNow ? (
            <>
              He is in <b>{row.map}</b> for another <b>{left(until - now)}</b>, until {dateOf.format(until)}, {timeOf.format(until)}.
            </>
          ) : (
            <>
              He {isOver ? "was" : "will be"} in <b>{row.map}</b> from {dateOf.format(from)}, {timeOf.format(from)}, for a week.
            </>
          )}
        </p>
      </div>
      <nav aria-label="Other weeks">
        <a className="button" href={linkToWeek(wishAt(from - 1).from, now)}>
          <Sign of="left" size={14} />
          Week before
        </a>
        {!isNow && (
          <a className="button" href={linkTo("nicholas-the-traveler", null)}>
            This week
          </a>
        )}
        <a className="button" href={linkToWeek(until, now)}>
          Next week
          <Sign of="right" size={14} />
        </a>
      </nav>
    </header>
  );
}

function Week({ of: week }: { of: NickWeek }) {
  return (
    <div className="week-of-nick">
      <TheSet of={week} />
      <FarmsOf week={week} />
      <PlaceOfNick week={week} />
    </div>
  );
}

const Who = ({ of }: { of: readonly Trader[] }) =>
  of.map((it, at) => (
    <span key={it.slug}>
      {at === 0 ? "" : at === of.length - 1 ? " or " : ", "}
      <a href={linkTo("npcs", it.slug)}>{it.name}</a>
      {it.where && ` (${it.where})`}
    </span>
  ));

/** What the gifts need, and how one gets it without a fight. */
function TheSet({ of: { item, slug, amount, farmed, made, sold, isTraded, droppers, source } }: { of: NickWeek }) {
  const all = amount * MOST_GIFTS;
  const farm = farmed ?? { item, slug };
  const drops = farm.slug && droppers.length > 0 ? linkTo("map-viewer", null, { drops: farm.slug }) : null;
  return (
    <section className="pane the-set" aria-label="What he wants">
      <div className="head">
        <h2>What he wants</h2>
        <a className="last" href={source} target="_blank" rel="noreferrer">
          Wiki page
        </a>
      </div>
      <dl className="facts">
        <div>
          <dt>For one Gift of the Traveler</dt>
          <dd>{`${written(amount)} ${item}`}</dd>
        </div>
        <div>
          <dt>{`For all ${MOST_GIFTS} that you can get in a week`}</dt>
          <dd>
            <b>{`${written(all)} ${item}`}</b>
          </dd>
        </div>
        {farmed && (
          <div>
            <dt>What you farm for it</dt>
            <dd>
              <b>{`${written(all * farmed.each)} ${farmed.item}`}</b>
            </dd>
          </div>
        )}
      </dl>
      {farmed && (
        <p>
          <Who of={farmed.traders} /> gives one {item} for {farmed.each === 1 ? "each" : written(farmed.each)} {farmed.item}.
        </p>
      )}
      {sold && (
        <p>
          <Who of={sold.traders} /> sells it for {written(sold.gold)} gold, so all of them cost {written(sold.gold * all)}.
        </p>
      )}
      {made && (
        <p>
          <Who of={made.traders} /> makes one from {made.costs.map(([name, needed]) => `${written(needed)} ${name}`).join(" and ")}
          {made.gold !== null && ` for ${written(made.gold)} gold`}.
        </p>
      )}
      {isTraded && <p>Traders for rare materials have it as well, for a price that changes.</p>}
      {droppers.length > 0 && (
        <>
          <h3>{farmed ? `${farmed.item}: who drops it` : "Who drops it"}</h3>
          <ul className="droppers">
            {droppers.map((it) => (
              <li key={it.slug}>
                <a href={linkTo("foes", it.slug)} title={it.profession ? capital(it.profession) : undefined}>
                  <Portrait file={it.picture} sign="skull" of={it.profession} />
                  {it.name}
                </a>
              </li>
            ))}
          </ul>
        </>
      )}
      <div className="buttons-of-nick">
        {drops && (
          <a className="button" href={drops}>
            <Sign of="map" size={15} />
            All places on the map
          </a>
        )}
        {farm.slug && (
          <a className="button" href={linkTo("items", farm.slug)}>
            {`About ${farm.item}`}
          </a>
        )}
      </div>
    </section>
  );
}
