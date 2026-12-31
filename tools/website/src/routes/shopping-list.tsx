import { createFileRoute } from "@tanstack/react-router";
import { ShoppingListPage } from "../shopping-list/main";
import { titled } from "../site/titled";

export const Route = createFileRoute("/shopping-list")({ head: () => titled("Shopping list"), component: ShoppingListPage });
