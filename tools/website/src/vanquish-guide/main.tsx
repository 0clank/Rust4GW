import "../site/look.css";
import "../site/lists.css";
import "./style.css";
import { render } from "preact";
import { useEffect, useState } from "preact/hooks";
import { useFiles, Waiting } from "../database/frame";
import { useKnown } from "../team-finder/known";
import { Guide } from "./guide";
import { readGuides } from "./store";

const [, , slug = ""] = location.pathname.split("/");

function Page() {
  const { files, failed } = useFiles("maps", "foes", "runs");
  const { known, wrong } = useKnown();
  const [isRead, setRead] = useState(false);
  useEffect(() => void readGuides().then(() => setRead(true)), []);
  return files && known && isRead ? <Guide files={files} known={known} slug={decodeURIComponent(slug)} /> : <Waiting failed={failed || wrong} what="guide" />;
}
render(<Page />, document.getElementById("page")!);
