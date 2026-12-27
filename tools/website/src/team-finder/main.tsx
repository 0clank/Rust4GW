import "../site/look.css";
import "../site/lists.css";
import "./style.css";
import { render } from "preact";
import { useFiles, Waiting } from "../database/frame";
import { TeamFinder } from "./finder";
import { useKnown } from "./known";

function Page() {
  const { files, failed } = useFiles("maps");
  const { known, wrong } = useKnown();
  return files && known ? <TeamFinder maps={files.maps.maps} known={known} /> : <Waiting failed={failed || wrong} what="teams" />;
}
render(<Page />, document.getElementById("page")!);
