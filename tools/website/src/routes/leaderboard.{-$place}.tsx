import { createFileRoute } from "@tanstack/react-router";
import { LeaderboardPage } from "../leaderboard/page";
import { titled } from "../site/titled";

export const Route = createFileRoute("/leaderboard/{-$place}")({ head: () => titled("Leaderboard"), component: Page });

function Page() {
  return <LeaderboardPage slug={Route.useParams().place} />;
}
