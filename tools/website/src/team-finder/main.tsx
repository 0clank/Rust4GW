import "../site/look.css";
import "../site/lists.css";
import "./style.css";
import { useFiles, Waiting } from "../database/frame";
import { TeamFinder } from "./finder";
import { useKnown } from "./known";

export function TeamFinderPage() {
  const { files, failed } = useFiles("maps");
  const { known, wrong } = useKnown();
  return files && known ? <TeamFinder maps={files.maps.maps} known={known} /> : <Waiting failed={failed || wrong} what="teams" />;
}
