import { createFileRoute } from "@tanstack/react-router";
import { DatabasePage } from "../database/main";
import { titled } from "../site/titled";

export const Route = createFileRoute("/npcs/{-$name}")({ head: () => titled("NPCs"), component: DatabasePage });
