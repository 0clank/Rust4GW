// The loading screens: one for a whole page, which lists what is on its way, and a small one for a list or a pane.

import { useLocation } from "@tanstack/react-router";
import { useState, useSyncExternalStore } from "react";
import "./loading.css";
import { secondsLeft, sizeOf, wordsLeft } from "./download";
import { hearLoads, loadChanges, loadOf, type Load } from "./load";
import { openedAt, STEPS, type Opened, type Step } from "./needs";

/** Milliseconds after the page was opened until the box is there. Most pages that were open before are faster than that. */
const HIDDEN = 150;

const shareOf = (load: Load | undefined) => {
  if (load?.ended != null) return load.failed ? undefined : 100;
  const { done, total } = load?.progress ?? { done: 0, total: null };
  return total === null ? undefined : (100 * done) / total;
};

function Row({ step, load }: { step: Step; load: Load | undefined }) {
  const is = !load ? "" : load.failed ? "is-missing" : load.ended !== null ? "is-done" : "is-now";
  const share = shareOf(load);
  return (
    <li className={is === "is-now" && share === undefined ? "is-now is-unknown" : is}>
      <span className="loading-check" />
      <span className="loading-name">{STEPS[step]}</span>
      <span className="loading-size">{load?.progress && sizeOf(load.progress)}</span>
      <span className="loading-line">
        <i style={share === undefined ? undefined : { width: `${share}%` }} />
      </span>
      <span className="loading-time">{!load ? "" : load.failed ? "missing" : load.ended === null ? "now" : `${((load.ended - load.began) / 1_000).toFixed(1)} s`}</span>
    </li>
  );
}

/** How long the rest takes, once all files are on their way and the server has said how long they are. */
function wordsFor(steps: readonly Step[]): string {
  const all = steps.map(loadOf);
  const files = all.flatMap((it) => (it?.progress ? [it.progress] : []));
  const isKnown = all.every((it) => it && (it.progress !== null || it.ended !== null));
  const left = isKnown && files.length > 0 ? secondsLeft(files, (performance.now() - Math.min(...all.map((it) => it!.began))) / 1_000) : null;
  return `${wordsLeft(left)}The next time it opens faster.`;
}

/** `failed` says why the page cannot be opened. `isFirst` is what the server sends, before there is any script. */
export function LoadingScreen({ of: { what, steps }, failed = "", isFirst = false }: { of: Opened; failed?: string; isFirst?: boolean }) {
  useSyncExternalStore(hearLoads, loadChanges, () => 0);
  const [opened] = useState(() => (isFirst ? null : performance.now()));
  // The box does not fade in a second time when the scripts take over. On the server it is not known when that is
  const [delay] = useState(() => (typeof document === "undefined" ? undefined : { animationDelay: `${Math.round(HIDDEN - performance.now())}ms` }));
  return (
    <main className="loading-screen">
      <div className="loading-box" style={delay} suppressHydrationWarning role={failed ? "alert" : "status"} aria-live={failed ? undefined : "off"}>
        <h1>{failed ? `${what.charAt(0).toUpperCase()}${what.slice(1)} could not be opened` : `Opening ${what}`}</h1>
        <ul className="loading-steps">
          <Row step="page" load={{ progress: null, began: 0, ended: opened, failed: false }} />
          {steps.map((it) => (
            <Row key={it} step={it} load={isFirst ? undefined : loadOf(it)} />
          ))}
        </ul>
        {failed ? (
          <>
            <p className="loading-why">{failed}</p>
            <button type="button" onClick={() => location.reload()}>
              Try it again
            </button>
          </>
        ) : (
          <p>{isFirst ? "The next time it opens faster." : wordsFor(steps)}</p>
        )}
      </div>
    </main>
  );
}

/** In the page as the server sends it, until its scripts are there. The bar of the site comes with them. */
export function Opening() {
  const { pathname, searchStr } = useLocation();
  return (
    <div className="loading-first">
      <div className="loading-top" />
      <LoadingScreen of={openedAt(pathname, searchStr)} isFirst />
    </div>
  );
}

/** `what` is such as "Loading the teams". `isBig` fills a list or a map, and the other one fits into a pane between other things. */
export const LoadingPart = ({ what, isBig = false }: { what: string; isBig?: boolean }) => (
  <div className={isBig ? "loading-part is-big" : "loading-part"} role="status">
    <div>
      <span>{what}</span>
      <span className="loading-line is-alone">
        <i />
      </span>
    </div>
  </div>
);
