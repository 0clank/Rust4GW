import "../site/look.css";
import "../site/lists.css";
import "./style.css";
import { render } from "preact";
import { useFiles, Waiting } from "../database/frame";
import { FarmFinder } from "./finder";

function Page() {
  const { files, failed } = useFiles("maps", "foes", "items", "runs");
  return files ? <FarmFinder files={files} /> : <Waiting failed={failed} what="farms" />;
}
render(<Page />, document.getElementById("page")!);
