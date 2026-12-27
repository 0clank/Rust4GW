import { createReadStream } from "node:fs";
import { resolve } from "node:path";
import { defineConfig, type Plugin } from "vite";
import { MOVED, pageAt, PAGES } from "./src/site/pages.ts";

const home = resolve(import.meta.dirname, "../..");
const pathOf = (key: string) => `pages/${key}.html`;

/** Gives each page its address, and answers what the pages ask for, as `server/host.ts` does for others. */
function server(): Plugin {
  return {
    name: "rust4gw",
    async configureServer(dev) {
      // Through Vite, because the server shares code with the pages
      const load = <T,>(path: string) => dev.ssrLoadModule(path) as Promise<T>;
      const { answersFrom } = await load<typeof import("./server/answers.ts")>("/server/answers.ts");
      const { DATABASES } = await load<typeof import("./server/host.ts")>("/server/host.ts");
      const answers = answersFrom(home, "server");
      dev.middlewares.use((request, response, next) => {
        const { pathname, search } = new URL(request.url ?? "/", "http://localhost");
        const moved = MOVED[pathname];
        if (moved) return void response.writeHead(302, { location: moved }).end();
        if (DATABASES.has(pathname)) return void createReadStream(resolve(home, DATABASES.get(pathname)!)).on("error", next).pipe(response);
        const page = pageAt(pathname, search);
        if (page) request.url = `/${pathOf(page)}${search}`;
        answers(request, response).then((isAnswered) => isAnswered || next(), next);
      });
    },
  };
}

export default defineConfig(({ isSsrBuild }) => ({
  plugins: [server()],
  appType: "mpa",
  build: isSsrBuild ? {} : { rolldownOptions: { input: PAGES.map(pathOf) } },
  // The map viewer has the lists of outposts and exits in it
  server: { port: 5180, strictPort: true, fs: { allow: [".", "../../crates/gw-data/src"] } },
}));
