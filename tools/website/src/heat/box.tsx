// The buttons for a heatmap and what its colors mean. It lies in a corner of a map.

import { createRoot } from "react-dom/client";
import type { Mode } from "../build-editor/team";
import "./style.css";
import { amountOf, SOURCES, WHATS, type Heat, type Source, type Spots, type What } from "./heat";
import { gradientOf } from "./paint";
import { fromWhere, fromYours, NAMES, shortOf, TITLES, UNITS, whyNot } from "./words";

export interface Shown {
  what: What | null;
  from: Source;
}

export interface BoxProps {
  shown: Shown;
  mode: Mode;
  /** What there is on this map in this mode. */
  of: (what: What, from: Source) => Spots | null;
  heat: Heat | null;
  choose: (shown: Shown) => void;
  /** All of it is from the own team, in simulated runs. */
  isYours?: boolean;
}

const NAMES_OF_SOURCES: Record<Source, string> = { simulated: "Simulated", recorded: "Recorded" };

export function HeatBox({ shown, mode, of, heat, choose, isYours }: BoxProps) {
  const { what, from } = shown;
  const spots = what && of(what, from);
  return (
    <section className="heat-box" aria-label="Heatmap">
      <div className="heat-choice" role="group" aria-label="Heatmap">
        <span>Heatmap</span>
        {WHATS.filter((it) => !isYours || it !== "loot").map((it) => (
          // A second click takes it away again
          <button key={it} type="button" title={TITLES[it]} aria-pressed={it === what} onClick={() => choose({ ...shown, what: it === what ? null : it })}>
            {NAMES[it]}
          </button>
        ))}
      </div>
      {what && (
        <div className="heat-about">
          {heat && heat.highest > 0 && (
            <figure>
              <i style={{ background: gradientOf(what) }} />
              <figcaption>
                {[0, 0.5, 1].map((share) => (
                  <span key={share}>{shortOf(what, amountOf(share, heat.highest))}</span>
                ))}
              </figcaption>
              <small>{UNITS[what]}, around each place</small>
            </figure>
          )}
          {!isYours && (
            <div className="heat-choice" role="group" aria-label="Which runs">
              {SOURCES.map((it) => (
                <button key={it} type="button" aria-pressed={it === from} disabled={of(what, it) === null} title={of(what, it) ? undefined : whyNot(it, mode, what)} onClick={() => choose({ ...shown, from: it })}>
                  {NAMES_OF_SOURCES[it]}
                </button>
              ))}
            </div>
          )}
          <p role="status">{spots ? (isYours ? fromYours(what, spots) : fromWhere(from, mode, what, spots)) : isYours ? "" : whyNot(from, mode, what)}</p>
          {what === "loot" && <p>The simulation does not play what foes drop.</p>}
        </div>
      )}
    </section>
  );
}

/** For the map viewer, which is not made of components. The result shows it again with something else, and `null` hides it. */
export function putHeatBox(place: HTMLElement): (props: BoxProps | null) => void {
  const root = createRoot(place);
  return (props) => root.render(props && <HeatBox {...props} />);
}
