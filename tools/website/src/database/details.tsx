// What the pages of one foe, item, pet or NPC are made of.

import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { SmallMap, type Crowd, type Point } from "../site/board";
import type { MapOf, Outline, OutpostGround } from "../site/data";
import { loadOutline } from "../site/load";
import { linkTo, nameOfMap } from "../site/now";
import type { ToolKey } from "../site/pages";
import { Icon, Sign, useNarrow, useSeen } from "../site/ui";
import { amount } from "../site/words";
import type { Chosen } from "./frame";
import { listed } from "./words";

export function DetailPage(props: {
  tool: ToolKey;
  /** "Foes" */
  list: string;
  name: string;
  picture: ReactNode;
  /** One or two sentences. */
  about: string;
  /** The first one is the most important. */
  buttons: ReactNode;
  source: string | null;
  children: ReactNode;
}) {
  const isNarrow = useNarrow();
  useEffect(() => {
    document.title = `${props.name} - Rust4GW`;
  }, [props.name]);
  return (
    <main className="detail">
      <nav className="crumbs" aria-label="Where you are">
        {isNarrow ? (
          <a href={linkTo(props.tool, null)}>
            <Sign of="left" size={14} />
            {`All ${props.list === "NPCs" ? props.list : props.list.toLowerCase()}`}
          </a>
        ) : (
          <>
            <a href={linkTo(props.tool, null)}>{props.list}</a>
            <Sign of="right" size={12} />
            <span>{props.name}</span>
          </>
        )}
      </nav>
      <header>
        <div className="face">{props.picture}</div>
        <div>
          <h1>{props.name}</h1>
          <p>{props.about}</p>
        </div>
        <div className="buttons">
          {props.buttons}
          {props.source && (
            <a className="button" href={props.source} target="_blank" rel="noreferrer">
              Wiki page
            </a>
          )}
        </div>
      </header>
      <div className="columns">{props.children}</div>
    </main>
  );
}

export const MainButton = ({ href, children }: { href: string; children: ReactNode }) => (
  <a className="button is-main" href={href}>
    <Sign of="map" size={15} />
    {children}
  </a>
);

export function Pane(props: { title: string; more?: ReactNode; right?: ReactNode; foot?: ReactNode; kind?: string; children: ReactNode }) {
  return (
    <section className={`pane ${props.kind ?? ""}`}>
      <div className="head">
        <h2>{props.title}</h2>
        {props.more && <small>{props.more}</small>}
        {props.right && <div className="last">{props.right}</div>}
      </div>
      <div className="inside">{props.children}</div>
      {props.foot && <footer>{props.foot}</footer>}
    </section>
  );
}

/** "Health 720" */
export const Facts = ({ all }: { all: [name: string, value: ReactNode][] }) => (
  <dl className="facts">
    {all.map(([name, value]) => (
      <div key={name}>
        <dt>{name}</dt>
        <dd>{value}</dd>
      </div>
    ))}
  </dl>
);

/** A line that leads somewhere: a picture, a name, a line below it, and something at its end. */
export function Line({ href, picture, name, about, right }: { href?: string | null; picture?: ReactNode; name: ReactNode; about?: ReactNode; right?: ReactNode }) {
  const inside = (
    <>
      {picture}
      <span>
        <b>{name}</b>
        {about && <small>{about}</small>}
      </span>
      {right && <i>{right}</i>}
      {href && <Sign of="right" size={14} />}
    </>
  );
  return <li>{href ? <a href={href}>{inside}</a> : <div>{inside}</div>}</li>;
}

/** The first ones, and all of them after a click. */
export function Some<T>({ all, most, what, children }: { all: readonly T[]; most: number; what: string; children: (it: T) => ReactNode }) {
  const [isOpen, setOpen] = useState(false);
  const isLong = all.length > most + 1;
  return (
    <>
      {(isLong && !isOpen ? all.slice(0, most) : all).map(children)}
      {isLong && !isOpen && (
        <li className="more">
          <button type="button" className="plain" onClick={() => setOpen(true)}>
            {`All ${amount(all.length)} ${what}`}
          </button>
        </li>
      )}
    </>
  );
}

/** Something on a map: where, and which of it stand out. */
export interface OnGround {
  map: MapOf;
  points: Point[];
  gold?: Point[];
  /** What the number says. Without one, only the name is there. */
  count?: number;
}

/** The ground of a map, once it is near the visible part of the page. */
export function useOutline(map: number | OutpostGround, isSeen = true): Outline | null {
  const [outline, setOutline] = useState<{ map: number | OutpostGround; it: Outline } | null>(null);
  useEffect(() => {
    if (!isSeen) return;
    let isGone = false;
    loadOutline(map).then((it) => isGone || setOutline({ map, it }), console.error);
    return () => {
      isGone = true;
    };
  }, [map, isSeen]);
  return outline?.map === map ? outline.it : null;
}

const NO_POINTS: Point[] = [];

function Mini({ map, points, gold = NO_POINTS, count, href }: OnGround & { href: string }) {
  const box = useRef<HTMLDivElement>(null);
  const ground = useOutline(map.id, useSeen(box) && map.hasGround);
  const crowds = useMemo<Crowd[]>(() => [{ at: points }, { at: gold, kind: "gold", boss: true }], [points, gold]);
  return (
    <div ref={box} className="mini">
      <div>{ground && <SmallMap map={map.id} ground={ground} crowds={crowds} label={nameOfMap(map)} href={href} />}</div>
      <a href={href}>
        {nameOfMap(map)}
        {count !== undefined && <i>{amount(count)}</i>}
      </a>
    </div>
  );
}

/** Small maps with the places on them. A click opens the map viewer. */
export function Minis({ all, href, missing = [] }: { all: OnGround[]; href: (map: MapOf) => string; missing?: string[] }) {
  const [isOpen, setOpen] = useState(false);
  const shown = isOpen ? all : all.slice(0, FIRST_MAPS);
  return (
    <div className="minis">
      {shown.map((it) => (
        <Mini key={it.map.id} {...it} href={href(it.map)} />
      ))}
      {shown.length === all.length && missing.length > 0 && (
        <div className="mini is-missing">
          <b>Not recorded yet</b>
          <ul>
            {missing.map((it) => (
              <li key={it}>{it}</li>
            ))}
          </ul>
        </div>
      )}
      {shown.length < all.length && (
        <button type="button" onClick={() => setOpen(true)}>
          <Icon of="down" />
          {`All ${all.length} maps`}
        </button>
      )}
    </div>
  );
}
const FIRST_MAPS = 6;

/** "The wiki also names A, B and C." */
export const alsoNamed = (names: readonly string[]) => (names.length > 0 ? `The wiki also names ${listed(names)}.` : "");

/** Why there are no places, with a way to the other mode if it has some. */
export function OnlyIn({ chosen, isThere, children }: { chosen: Chosen; isThere: boolean; children: ReactNode }) {
  const other = chosen.mode === "hard" ? "normal" : "hard";
  return (
    <div className="empty">
      <p>{children}</p>
      {isThere && (
        <button type="button" onClick={() => chosen.setMode(other)}>
          {`Show ${other} mode, which was recorded`}
        </button>
      )}
    </div>
  );
}

export const Nobody = ({ list, tool }: { list: string; tool: ToolKey }) => (
  <main className="starting">
    <p>There is nothing with this name.</p>
    <p>
      <a href={linkTo(tool, null)}>{`Look through the ${list}`}</a>
    </p>
  </main>
);
