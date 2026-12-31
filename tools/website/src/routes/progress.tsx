import { createFileRoute } from "@tanstack/react-router";
import { ProgressPage } from "../progress/page";
import { titled } from "../site/titled";

export const Route = createFileRoute("/progress")({ head: () => titled("My progress"), component: ProgressPage });
