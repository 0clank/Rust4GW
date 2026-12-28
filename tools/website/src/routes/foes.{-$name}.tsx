import { createFileRoute } from "@tanstack/react-router";
import { DatabasePage } from "../database/main";
import { titled } from "../site/titled";

export const Route = createFileRoute("/foes/{-$name}")({ head: () => titled("Foes"), component: DatabasePage });
