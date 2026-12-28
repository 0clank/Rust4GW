import { createFileRoute } from "@tanstack/react-router";
import { FarmFinderPage } from "../farm-finder/main";
import { titled } from "../site/titled";

export const Route = createFileRoute("/farm-finder")({ head: () => titled("Farm finder"), component: FarmFinderPage });
