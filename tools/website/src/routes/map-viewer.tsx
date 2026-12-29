import { createFileRoute } from "@tanstack/react-router";
import { lazy, Suspense } from "react";
import { Opening } from "../site/loading";
import { titled } from "../site/titled";
import { asksForPlaces } from "../site/pages";

// Each has its own look, so only one of them is loaded
const MapViewer = lazy(() => import("../map-viewer/page"));
const Places = lazy(() => import("../places/main"));

export const Route = createFileRoute("/map-viewer")({ head: () => titled("Map viewer"), component: Maps });

function Maps() {
  return <Suspense fallback={<Opening />}>{asksForPlaces(location.search) ? <Places /> : <MapViewer />}</Suspense>;
}
