import "../site/look.css";
import "../site/lists.css";
import "./style.css";
import { useFiles } from "../database/frame";
import { Bar } from "../site/bar";
import { LoadingScreen } from "../site/loading";
import { PLACES, PLACES_OPENED } from "../site/needs";
import { QUESTIONS } from "../site/pages";
import { PlacesPage } from "./places";

export default function PlacesOfOne() {
  const address = new URLSearchParams(location.search);
  const asked = QUESTIONS.find((it) => address.has(it)) ?? "drops";
  const { files, failed } = useFiles(...PLACES);
  if (files) return <PlacesPage files={files} asked={asked} slug={address.get(asked) ?? ""} />;
  return (
    <>
      <Bar at="map-viewer" />
      <LoadingScreen of={PLACES_OPENED} failed={failed} />
    </>
  );
}
