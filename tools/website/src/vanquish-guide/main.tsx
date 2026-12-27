import "../site/look.css";
import "../site/lists.css";
import "./style.css";
import { render } from "preact";
import { useFiles, Waiting } from "../database/frame";
import { Guide } from "./guide";

const [, , slug = ""] = location.pathname.split("/");

function Page() {
  const { files, failed } = useFiles("maps", "foes", "runs");
  return files ? <Guide files={files} slug={decodeURIComponent(slug)} /> : <Waiting failed={failed} what="guide" />;
}
render(<Page />, document.getElementById("page")!);
