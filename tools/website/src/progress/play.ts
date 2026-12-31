// Lets a team play in the places that somebody has left, in this browser.

import { useEffect, useMemo, useRef, useState } from "react";
import { playersHere, playJobs } from "../build-editor/browser";
import type { Mode } from "../build-editor/team";
import type { Field } from "../leaderboard/overall";
import { mostOn, type Worth } from "../measured/known";
import { loadTeams } from "../measured/measured";
import { keptOf as keptOfRun, type Kept } from "../measured/sums";
import { Shelf } from "../site/kept";
import { whyOf } from "../site/words";
import type { Known } from "../team-finder/known";
import { jobsFor, withRun } from "../team-finder/search";
import { keepPlayed, keptOf, readPlayed, signOf, type Played } from "../team-finder/store";
import { teamsFor } from "../team-finder/teams";
import type { Goal } from "./goals";
import { bestKnown, inOrder, leftToPlay, missingIn, optionOf, playable, ROUNDS, shelfOf, signOfTeam, worthOf, type About, type Goes, type Option, type Spot } from "./next";

/** More than any device plays at once. */
const MOST_PLAYERS = 99;
/** What the members of a team do, by the sign of the team, so that the same ones go along the next time. */
const WORTHS = new Shelf<Worth[]>("progress.worth", { most: 50, version: 1 });

export interface Doing {
  done: number;
  of: number;
  /** The names of the places where it plays now. */
  at: string[];
}

/** All places of a kind that can be played, with what is known there. `spots` is `null` until that is loaded. */
export function useSpots(known: Known, goals: readonly Goal[], mode: Mode, field: Field) {
  const can = useMemo(() => playable(known.game, goals, mode), [goals, mode]);
  const [loaded, setLoaded] = useState<{ of: typeof can; spots: Spot[]; played: Map<string, Played>; best: string[] } | null>(null);
  const [failed, setFailed] = useState("");
  useEffect(() => {
    let isGone = false;
    const read = async () => {
      const played = new Map<string, Played>();
      const spots = await Promise.all(
        can.places.map(async ({ goal, place }): Promise<Spot> => {
          const measured = await loadTeams(goal.map.slug, mode);
          const spot = { goal, place, mode, teams: teamsFor(known, place, mode), measured };
          played.set(shelfOf(spot), await readPlayed(shelfOf(spot), signOf(measured)));
          return spot;
        }),
      );
      if (!isGone) setLoaded({ of: can, spots, played, best: bestKnown(spots, field) });
    };
    setFailed("");
    read().catch((error: unknown) => !isGone && setFailed(whyOf(error)));
    return () => {
      isGone = true;
    };
  }, [can]);
  return { ...can, loaded: loaded?.of === can ? loaded : null, failed };
}

type Loaded = NonNullable<ReturnType<typeof useSpots>["loaded"]>;

/** Where the team can go, the best place first, and what lets it play there. `left` are the goals that nobody has ticked. */
export function useNext({ spots, played }: Loaded, about: Omit<About, "worth" | "goes">, goes: Goes, left: ReadonlySet<string>) {
  const { game } = about.known;
  const sign = "yours" in goes ? signOfTeam(goes.yours.team) : null;
  const [worth, setWorth] = useState<{ of: string | null; is: Worth[] | null }>({ of: null, is: null });
  useEffect(() => {
    if (sign !== null) void WORTHS.read(sign).then((is) => setWorth({ of: sign, is }));
  }, [sign]);
  const [version, setVersion] = useState(0);
  const [doing, setDoing] = useState<Doing | null>(null);
  const [failed, setFailed] = useState("");
  const running = useRef<AbortController | null>(null);
  useEffect(() => () => running.current?.abort(), [spots, sign, "known" in goes ? goes.known : null]);

  const isHere = (it: Spot) => left.has(it.goal.slug);
  const read = (worth: readonly Worth[] | null, spot: Spot) => optionOf({ ...about, goes, worth }, spot, played.get(shelfOf(spot)) ?? {});
  const options = useMemo(
    () => inOrder(spots.filter(isHere).map((it) => read(worth.of === sign ? worth.is : null, it))),
    [spots, left, goes, about, worth, sign, version],
  );
  // What somebody ticks while it plays counts at once
  const now = useRef({ isHere, read });
  now.current = { isHere, read };

  const play = async () => {
    const stop = new AbortController();
    const { signal } = stop;
    running.current?.abort();
    running.current = stop;
    setFailed("");
    setDoing({ done: 0, of: leftToPlay(options), at: [] });
    const people = "yours" in goes ? goes.yours.team.members.length : 0;
    let known = worth.of === sign ? worth.is : null;
    /** Runs of the whole team, to find out what each member does. */
    const whole: Kept[] = [];

    const playIn = async (spot: Spot, runs: number) => {
      if (!now.current.isHere(spot)) return;
      // The team finder may have played there in the meantime
      const place = shelfOf(spot);
      const of = signOf(spot.measured);
      played.set(place, { ...played.get(place), ...(await readPlayed(place, of)) });
      const option = now.current.read(known, spot);
      if (!option.entry || missingIn(option, runs) === 0) return;
      let entry = option.entry;
      const { name } = spot.goal;
      setDoing((it) => it && { ...it, at: [...it.at, name] });
      try {
        await playJobs(
          game,
          jobsFor([entry], () => missingIn(option, runs)),
          (_, run) => {
            entry = withRun(entry, run);
            played.set(place, { ...played.get(place), [entry.key]: keptOf(entry) });
            void keepPlayed(place, of, played.get(place)!);
            if (entry.team.members.length === people) whole.push(keptOfRun(run));
            setVersion((it) => it + 1);
            setDoing((it) => it && { ...it, done: it.done + 1 });
          },
          signal,
        );
      } catch (error) {
        // One place that does not work says nothing about the others
        if (!signal.aborted) setFailed((it) => it || `${name} could not be played. ${whyOf(error)}`);
      } finally {
        setDoing((it) => it && { ...it, at: it.at.filter((one) => one !== name) });
      }
    };
    const playAll = async (spots: Spot[], runs: number) => {
      const waiting = [...spots];
      const work = async () => {
        for (let spot = waiting.shift(); spot && !signal.aborted; spot = waiting.shift()) await playIn(spot, runs);
      };
      await Promise.all(Array.from({ length: Math.max(1, Math.floor(playersHere(MOST_PLAYERS) / runs)) }, work));
    };

    // So that a device that is left alone does not go to sleep
    const awake = await navigator.wakeLock?.request("screen").catch(() => null);
    try {
      for (const round of ROUNDS) {
        const here = spots.filter(now.current.isHere).map((it) => now.current.read(known, it));
        const chosen = inOrder(here).slice(0, round.places).map((it) => it.spot);
        const isWhole = (it: Spot) => mostOn(it.place) >= people;
        await playAll(chosen.filter(isWhole), round.runs);
        if (sign !== null && !known && whole.length > 0) {
          known = worthOf(whole);
          setWorth({ of: sign, is: known });
          void WORTHS.keep(sign, known);
        }
        await playAll(chosen.filter((it) => !isWhole(it)), round.runs);
      }
    } finally {
      awake?.release().catch(() => null);
      if (running.current === stop) {
        running.current = null;
        setDoing(null);
      }
    }
  };
  return { options, doing, failed, toPlay: leftToPlay(options), play: () => void play(), stop: () => running.current?.abort() };
}
export type Next = ReturnType<typeof useNext>;
export type { Option };
