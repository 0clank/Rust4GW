// Plays a whole campaign on this device, or on the computer of the page if it has the program.

import { playOnce } from "../build-editor/browser";
import { equipStory, TEAMS_FILE } from "../build-editor/equipment";
import { askServer } from "../build-editor/runs";
import { loadFacts } from "../site/load";
import mercenaries from "./mercenaries.json";
import { NOTHING, orderFor, withLine, type Story, type Wanted } from "./story";

/** Hands over the story after each step. */
export async function play(wanted: Wanted, hear: (story: Story) => void, signal: AbortSignal): Promise<void> {
  let story = NOTHING;
  const tell = (line: string) => hear((story = withLine(story, line)));
  const { plays } = await loadFacts();
  if (plays === "server") return askServer({ story: wanted }, tell, signal);
  await playOnce(await equipStory(mercenaries, signal), orderFor(wanted, TEAMS_FILE), tell, signal);
}
