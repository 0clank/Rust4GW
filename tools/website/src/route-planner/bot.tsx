// "Save as a file" in the route planner and at a shared way. It is the file of a bot, which the page does not say. Only admins have it: all others share their ways.

import { me } from "../account/me";
import type { Game } from "../build-editor/numbers";
import { slugOf, type Entrance } from "../site/data";
import { Sign } from "../site/ui";
import { toBot, type Way } from "./way";

interface Props {
  game: Game;
  way: Way;
  entrance: Entrance;
  /** How long it takes. */
  seconds: number;
  /** Hears what to do with the file. */
  said: (text: string) => void;
}

/** The time that a bot says it takes is a bit longer than a run, and never less than a minute. */
const minutesOf = (seconds: number) => Math.max(1, seconds / 60 + 0.5);

export function MakeBot({ game, way, entrance, seconds, said }: Props) {
  if (!me().user?.isAdmin) return null;
  const make = () => {
    const { bot } = toBot(game, way, entrance, minutesOf(seconds));
    const address = URL.createObjectURL(new Blob([`${JSON.stringify(bot, null, "\t")}\n`], { type: "application/json" }));
    const link = Object.assign(document.createElement("a"), { href: address, download: `${slugOf(way.name)}.json` });
    link.click();
    setTimeout(() => URL.revokeObjectURL(address), 10_000);
    said("The file is in your downloads, for Rust4GW on your PC.");
  };
  return (
    <button type="button" className="button" title="Only admins can do this" disabled={way.steps.length === 0} onClick={make}>
      <Sign of="save" size={16} />
      Save as a file
    </button>
  );
}
