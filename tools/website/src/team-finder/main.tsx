import "../site/look.css";
import "../site/lists.css";
import "./style.css";
import { useFiles } from "../database/frame";
import { Bar } from "../site/bar";
import { LoadingScreen } from "../site/loading";
import { openedTool } from "../site/needs";
import { TeamFinder } from "./finder";
import { useKnown } from "./known";

export function TeamFinderPage() {
  const { files, failed } = useFiles("maps");
  const { known, wrong } = useKnown();
  if (files && known) return <TeamFinder maps={files.maps.maps} known={known} />;
  return (
    <>
      <Bar at="team-finder" />
      <LoadingScreen of={openedTool("team-finder")} failed={failed || wrong} />
    </>
  );
}
