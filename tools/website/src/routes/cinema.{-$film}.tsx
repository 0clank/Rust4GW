import { createFileRoute } from "@tanstack/react-router";
import { CinemaPage } from "../cinema/page";
import { titled } from "../site/titled";

// Everybody may load the page, but the server gives films only to those who may see them: server/films-here.ts
export const Route = createFileRoute("/cinema/{-$film}")({ head: () => titled("Fight cinema"), component: Page });

function Page() {
  return <CinemaPage id={Route.useParams().film} />;
}
