import "../site/look.css";
import "../site/lists.css";
import "./style.css";
import { render } from "preact";
import { useFiles, Waiting } from "../database/frame";
import { useKnown } from "../team-finder/known";
import { Guide } from "./guide";

const [, , slug = ""] = location.pathname.split("/");

function Page() {
  const { files, failed } = useFiles("maps", "foes", "runs");
  const { known, wrong } = useKnown();
  return files && known ? <Guide files={files} known={known} slug={decodeURIComponent(slug)} /> : <Waiting failed={failed || wrong} what="guide" />;
}
render(<Page />, document.getElementById("page")!);
