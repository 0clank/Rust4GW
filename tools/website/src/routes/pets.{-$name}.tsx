import { createFileRoute } from "@tanstack/react-router";
import { DatabasePage } from "../database/main";
import { titled } from "../site/titled";

export const Route = createFileRoute("/pets/{-$name}")({ head: () => titled("Pets"), component: DatabasePage });
