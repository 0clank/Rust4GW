import { createCsrfMiddleware, createStart } from "@tanstack/react-start";

export const startInstance = createStart(() => ({
  // The tools are made of what this browser keeps and what it simulates, so they are drawn there, and the server only knows their titles.
  // Pages that others get a link to say `ssr: true`
  defaultSsr: "data-only",
  // Other websites cannot do anything here in the name of somebody who is signed in
  requestMiddleware: [createCsrfMiddleware({ filter: ({ handlerType }) => handlerType === "serverFn" })],
}));
