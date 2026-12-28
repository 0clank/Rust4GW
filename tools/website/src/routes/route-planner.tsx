import { createFileRoute } from "@tanstack/react-router";
import { RoutePlannerPage } from "../route-planner/main";
import { titled } from "../site/titled";

export const Route = createFileRoute("/route-planner")({ head: () => titled("Route planner"), component: RoutePlannerPage });
