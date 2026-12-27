import "../site/look.css";
import "../site/lists.css";
import "./style.css";
import { render } from "preact";
import { useFiles, Waiting } from "../database/frame";
import { QUESTIONS } from "../site/pages";
import { PlacesPage } from "./places";

const address = new URLSearchParams(location.search);
const asked = QUESTIONS.find((it) => address.has(it)) ?? "drops";

function Page() {
  const { files, failed } = useFiles("maps", "foes", "items", "npcs", "pets");
  return files ? <PlacesPage files={files} asked={asked} slug={address.get(asked) ?? ""} /> : <Waiting failed={failed} what="places" />;
}
render(<Page />, document.getElementById("page")!);
