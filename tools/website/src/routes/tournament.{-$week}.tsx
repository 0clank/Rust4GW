import { createFileRoute } from "@tanstack/react-router";
import { titled } from "../site/titled";
import { TournamentPage } from "../tournament/page";

export const Route = createFileRoute("/tournament/{-$week}")({ head: () => titled("Weekly tournament"), component: Page });

function Page() {
  return <TournamentPage week={Route.useParams().week} />;
}
