import { createFileRoute } from "@tanstack/react-router";
import { AccountPage } from "../account/page";
import { titled } from "../site/titled";

export const Route = createFileRoute("/account")({ head: () => titled("Account"), component: AccountPage });
