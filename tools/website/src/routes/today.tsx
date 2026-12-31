import { createFileRoute } from "@tanstack/react-router";
import { titled } from "../site/titled";
import { TodayPage } from "../today/page";

export const Route = createFileRoute("/today")({ head: () => titled("Today"), component: TodayPage });
