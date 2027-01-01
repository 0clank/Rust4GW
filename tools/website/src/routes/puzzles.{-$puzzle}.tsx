import { createFileRoute } from "@tanstack/react-router";
import { PuzzlesPage } from "../puzzles/page";
import { titled } from "../site/titled";

export const Route = createFileRoute("/puzzles/{-$puzzle}")({ head: () => titled("Puzzle fights"), component: Page });

function Page() {
  const { puzzle } = Route.useParams();
  return <PuzzlesPage key={puzzle} slug={puzzle ?? null} />;
}
