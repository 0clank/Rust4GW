import { createFileRoute } from "@tanstack/react-router";
import { TeamFinderPage } from "../team-finder/main";
import { titled } from "../site/titled";

export const Route = createFileRoute("/team-finder")({ head: () => titled("Team finder"), component: TeamFinderPage });
