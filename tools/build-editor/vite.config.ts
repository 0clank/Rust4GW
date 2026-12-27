import { resolve } from "node:path";
import { defineConfig, type Plugin } from "vite";
import { answersFrom } from "./server/answers.ts";

function server(): Plugin {
  return {
    name: "rust4gw",
    configureServer({ middlewares }) {
      const answers = answersFrom(resolve(import.meta.dirname, "../.."), "server");
      middlewares.use((request, response, next) => {
        answers(request, response).then((isAnswered) => isAnswered || next(), next);
      });
    },
  };
}

export default defineConfig({
  plugins: [server()],
  appType: "mpa",
  // The map viewer has 5173
  // The picture of the terrain is made as in there
  server: { port: 5180, strictPort: true, fs: { allow: [".", "../map-viewer/src"] } },
});
