// The small pieces that all pages are made of: signs, menus, and pictures from the wiki.

import { useEffect, useId, useRef, useState, type ReactNode, type RefObject, type SyntheticEvent } from "react";
import { GLYPHS, type Glyph } from "./glyphs";
import { capital, LETTERS } from "./words";
import { askWiki, fileAddress, itemAddress, pictureAddress, type Described } from "./wiki";

/** A sign in lines, `size` pixels wide and high. */
export function Sign({ of, size = 16 }: { of: Glyph; size?: number }) {
  return (
    <svg
      className="sign-of"
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      // Only from the list above
      dangerouslySetInnerHTML={{ __html: GLYPHS[of] }}
    />
  );
}

const watched = new WeakMap<Element, () => void>();
/** Made by the first who needs it, because the server has nothing like that. */
let watcher: IntersectionObserver | null = null;
const watch = () =>
  (watcher ??= new IntersectionObserver(
    (all) => {
      for (const { isIntersecting, target } of all) if (isIntersecting) watched.get(target)?.();
    },
    { rootMargin: "300px" },
  ));

/** Becomes true once this is near the visible part of the page. */
export function useSeen(box: RefObject<Element | null>): boolean {
  const [isSeen, setSeen] = useState(false);
  useEffect(() => {
    const own = box.current!;
    watched.set(own, () => {
      setSeen(true);
      watch().unobserve(own);
    });
    watch().observe(own);
    return () => watch().unobserve(own);
  }, []);
  return isSeen;
}

/** Milliseconds until a picture that could not be loaded is asked for again, once. */
const AGAIN = 3_000;

/** A picture of the wiki. Nothing is shown as long as it is not there. */
export function Picture({ address }: { address: string }) {
  const [failed, setFailed] = useState(0);
  const [isShown, setShown] = useState(true);
  useEffect(() => {
    if (failed !== 1) return;
    const timer = setTimeout(() => setShown(true), AGAIN);
    return () => clearTimeout(timer);
  }, [failed]);
  const fail = () => {
    setShown(false);
    setFailed(failed + 1);
  };
  const show = (event: SyntheticEvent<HTMLImageElement>) => event.currentTarget.classList.add("is-there");
  return isShown && <img src={address} alt="" loading="lazy" draggable={false} onError={fail} onLoad={show} />;
}

const initials = (name: string) => {
  const words = name.replace(/["!()]/g, "").split(/[\s-]+/).filter((it) => /^[A-Z0-9]/.test(it));
  return words.slice(0, 2).map((it) => it.charAt(0)).join("");
};

/** What the wiki says about a skill, as soon as it is there. It is only asked once `isSeen`. */
export function useWiki(name: string, isSeen = true): Described | null {
  const [known, setKnown] = useState<{ name: string; said: Described | null } | null>(null);
  useEffect(() => {
    if (!isSeen) return;
    let isGone = false;
    void askWiki(name).then((said) => {
      if (!isGone) setKnown({ name, said });
    });
    return () => {
      isGone = true;
    };
  }, [name, isSeen]);
  return known?.name === name ? known.said : null;
}

/** The letters of a class in its color. */
export function ClassTile({ of }: { of: string | null }) {
  return (
    <span className={`class-tile of-${of ?? "nobody"}`} title={of ? capital(of) : "No class"}>
      {of ? LETTERS[of] : ""}
    </span>
  );
}

/** The picture of an item, or a sign of its kind until there is one. */
export function ItemTile({ name, kind }: { name: string; kind?: string | null }) {
  const sign: Glyph = kind === "unique" || kind === "weapon" ? "swords" : kind === "material" || kind === "rare material" ? "gem" : "bag";
  return (
    <span className={`item-tile ${kind ? `is-${kind.replace(" ", "-")}` : ""}`}>
      <Sign of={sign} />
      <Picture key={name} address={itemAddress(name)} />
    </span>
  );
}

/** The picture of somebody, or a sign on the color of the class until there is one. */
export function Portrait({ file, sign, of }: { file: string | null; sign: Glyph; of?: string | null }) {
  return (
    <span className={`portrait of-${of ?? "nobody"}`}>
      <Sign of={sign} />
      {file && <Picture key={file} address={fileAddress(file)} />}
    </span>
  );
}

/** The picture of a skill, or its initials in the color of its profession until there is one. Without a name it is an empty place. */
export function SkillTile({ name, profession, elite, title }: { name: string; profession: string | null; elite: boolean; title?: string }) {
  return (
    <span className={`picture of-${profession ?? "nobody"} ${elite ? "elite" : ""}`} title={title}>
      <span aria-hidden="true">{initials(name)}</span>
      {name !== "" && <Picture key={name} address={pictureAddress(name)} />}
    </span>
  );
}

const GAP = 8;

const ICONS = {
  back: "M10 3 5 8l5 5",
  check: "M2.500 8.500 6.500 12 13.500 4",
  close: "M3.500 3.500l9 9m0-9-9 9",
  down: "M3.500 6 8 10.500 12.500 6",
  file: "M4 1.500h5l3.500 3.500v9.500H4ZM9 1.500V5h3.500",
  flag: "M4 14.500V2h8l-2 3 2 3H4",
  link: "M7 4.500 8.500 3a3 3 0 0 1 4.500 4.500L11.500 9M9 11.500 7.500 13A3 3 0 0 1 3 8.500L4.500 7M6 10l4-4",
  menu: "M3 8h.01M8 8h.01M13 8h.01",
  minus: "M3 8h10",
  pause: "M5.500 3v10M10.500 3v10",
  play: "M5 3v10l8-5Z",
  plus: "M8 3v10M3 8h10",
  redo: "M13 7H6a3.500 3.500 0 0 0 0 7h3M10 3.500 13.500 7 10 10.500",
  save: "M8 2v8M4.500 6.500 8 10l3.500-3.500M2.500 13.500h11",
  up: "M3.500 10 8 5.500 12.500 10",
  undo: "M3 7h7a3.500 3.500 0 0 1 0 7H7M6 3.500 2.500 7 6 10.500",
  whole: "M2.500 6V2.500H6M10 2.500h3.500V6M13.500 10v3.500H10M6 13.500H2.500V10",
} as const;

export function Icon({ of }: { of: keyof typeof ICONS }) {
  return (
    <svg className={`icon icon-${of}`} viewBox="0 0 16 16" aria-hidden="true">
      <path d={ICONS[of]} />
    </svg>
  );
}

/** Whether there is only room for one part of the page at a time, as on a phone. style.css has the same width. */
export function useNarrow(): boolean {
  const [wanted] = useState(() => matchMedia("(max-width: 900px)"));
  const [isNarrow, setNarrow] = useState(wanted.matches);
  useEffect(() => {
    const change = () => setNarrow(wanted.matches);
    wanted.addEventListener("change", change);
    return () => wanted.removeEventListener("change", change);
  }, []);
  return isNarrow;
}

/** A button that opens a small window under it. A click on a button in there closes it, unless it `stays`. */
export function Menu(props: { button: ReactNode; label?: string; kind?: string; stays?: boolean; children: ReactNode }) {
  const id = useId();
  const opener = useRef<HTMLButtonElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const place = () => {
    const { left, right, bottom, top } = opener.current!.getBoundingClientRect();
    const { style } = box.current!;
    const isLeft = left < innerWidth / 2;
    style.left = isLeft ? `${Math.max(GAP, left)}px` : "auto";
    style.right = isLeft ? "auto" : `${Math.max(GAP, innerWidth - right)}px`;
    // Below the button, or above it if it is far down
    const isBelow = bottom < innerHeight * 0.6;
    style.top = isBelow ? `${bottom + 4}px` : "auto";
    style.bottom = isBelow ? "auto" : `${innerHeight - top + 4}px`;
    style.maxHeight = `${(isBelow ? innerHeight - bottom : top) - 4 - GAP}px`;
  };
  /** How wide it is can only be seen once it is open. */
  const keepInside = () => {
    const { style, offsetLeft, offsetWidth } = box.current!;
    if (offsetLeft < GAP || offsetLeft + offsetWidth > innerWidth - GAP) {
      style.left = `${Math.max(GAP, innerWidth - GAP - offsetWidth)}px`;
      style.right = "auto";
    }
  };
  return (
    <>
      <button ref={opener} type="button" className={props.kind} aria-label={props.label} title={props.label} popoverTarget={id}>
        {props.button}
      </button>
      <div
        ref={box}
        id={id}
        popover="auto"
        className="popup"
        onBeforeToggle={(event) => event.newState === "open" && place()}
        onToggle={(event) => event.newState === "open" && keepInside()}
        onClick={(event) => {
          if (!props.stays && (event.target as Element).closest("button, a")) box.current?.hidePopover();
        }}
      >
        {props.children}
      </div>
    </>
  );
}

/** Parts of a page on a phone, one at a time, with buttons at the bottom. */
export function Tabs<T extends string>({ tabs, at, show }: { tabs: [key: T, name: string][]; at: T; show: (key: T) => void }) {
  return (
    <nav className="tabs" aria-label="Parts of this page">
      {tabs.map(([key, name]) => (
        <button key={key} type="button" aria-pressed={key === at} onClick={() => show(key)}>
          {name}
        </button>
      ))}
    </nav>
  );
}
