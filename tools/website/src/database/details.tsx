// What the pages of one foe, item, pet or NPC are made of.

import type { ComponentChildren } from "preact";
import { useEffect, useRef, useState } from "preact/hooks";
import { Dots, StillMap, type Point } from "../site/board";
import type { MapOf, Outline } from "../site/data";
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
  picture: ComponentChildren;
  /** One or two sentences. */
  about: string;
  /** The first one is the most important. */
  buttons: ComponentChildren;
  source: string | null;
  children: ComponentChildren;
}) {
  const isNarrow = useNarrow();
  useEffect(() => {
    document.title = `${props.name} - Rust4GW`;
  }, [props.name]);
  return (
    <main class="detail">
      <nav class="crumbs" aria-label="Where you are">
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
        <div class="face">{props.picture}</div>
        <div>
          <h1>{props.name}</h1>
          <p>{props.about}</p>
        </div>
        <div class="buttons">
          {props.buttons}
          {props.source && (
            <a class="button" href={props.source} target="_blank" rel="noreferrer">
              Wiki page
            </a>
          )}
        </div>
      </header>
      <div class="columns">{props.children}</div>
    </main>
  );
}

export const MainButton = ({ href, children }: { href: string; children: ComponentChildren }) => (
  <a class="button is-main" href={href}>
    <Sign of="map" size={15} />
    {children}
  </a>
);

export function Pane(props: { title: string; more?: ComponentChildren; right?: ComponentChildren; foot?: ComponentChildren; kind?: string; children: ComponentChildren }) {
  return (
    <section class={`pane ${props.kind ?? ""}`}>
      <div class="head">
        <h2>{props.title}</h2>
        {props.more && <small>{props.more}</small>}
        {props.right && <div class="last">{props.right}</div>}
      </div>
      <div class="inside">{props.children}</div>
      {props.foot && <footer>{props.foot}</footer>}
    </section>
  );
}

/** "Health 720" */
export const Facts = ({ all }: { all: [name: string, value: ComponentChildren][] }) => (
  <dl class="facts">
    {all.map(([name, value]) => (
      <div key={name}>
        <dt>{name}</dt>
        <dd>{value}</dd>
      </div>
    ))}
  </dl>
);

/** A line that leads somewhere: a picture, a name, a line below it, and something at its end. */
export function Line({ href, picture, name, about, right }: { href?: string | null; picture?: ComponentChildren; name: ComponentChildren; about?: ComponentChildren; right?: ComponentChildren }) {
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
export function Some<T>({ all, most, what, children }: { all: readonly T[]; most: number; what: string; children: (it: T) => ComponentChildren }) {
  const [isOpen, setOpen] = useState(false);
  const isLong = all.length > most + 1;
  return (
    <>
      {(isLong && !isOpen ? all.slice(0, most) : all).map(children)}
      {isLong && !isOpen && (
        <li class="more">
          <button type="button" class="plain" onClick={() => setOpen(true)}>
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
export function useOutline(map: number, isSeen = true): Outline | null {
  const [outline, setOutline] = useState<{ map: number; it: Outline } | null>(null);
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

function Mini({ map, points, gold = [], count, href }: OnGround & { href: string }) {
  const box = useRef<HTMLAnchorElement>(null);
  const ground = useOutline(map.id, useSeen(box) && map.hasGround);
  return (
    <a ref={box} class="mini" href={href}>
      <div>
        {ground && (
          <StillMap ground={ground}>
            <Dots at={points} />
            <Dots at={gold} kind="gold" />
          </StillMap>
        )}
      </div>
      <span>
        {nameOfMap(map)}
        {count !== undefined && <i>{amount(count)}</i>}
      </span>
    </a>
  );
}

/** Small maps with the places on them. A click opens the map viewer. */
export function Minis({ all, href, missing = [] }: { all: OnGround[]; href: (map: MapOf) => string; missing?: string[] }) {
  const [isOpen, setOpen] = useState(false);
  const shown = isOpen ? all : all.slice(0, FIRST_MAPS);
  return (
    <div class="minis">
      {shown.map((it) => (
        <Mini key={it.map.id} {...it} href={href(it.map)} />
      ))}
      {shown.length === all.length && missing.length > 0 && (
        <div class="mini is-missing">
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
export function OnlyIn({ chosen, isThere, children }: { chosen: Chosen; isThere: boolean; children: ComponentChildren }) {
  const other = chosen.mode === "hard" ? "normal" : "hard";
  return (
    <div class="empty">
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
  <main class="starting">
    <p>There is nothing with this name.</p>
    <p>
      <a href={linkTo(tool, null)}>{`Look through the ${list}`}</a>
    </p>
  </main>
);
