# The website on a server

`docker-compose.yaml` builds one container with the whole website: a start page at `/`, and an address for each tool, such as `/build-editor` and
`/map-viewer`. Links from before, to `/maps/` and to a team at `/`, still lead to the right page. It is made for
[Coolify](https://coolify.io), and works with Docker alone too.

## With Coolify

1. Open a project, **+ New**, and choose the public repository `https://github.com/0clank/Rust4GW`, branch `main`.
2. Set the build strategy (in older versions "Build Pack") to **Docker Compose**, the base directory to `/` and the location of the compose file to
   `/docker-compose.yaml`.
3. Under **Domains**, give the service `pages` your address with the port of the container behind it, such as `https://builds.example.com:8080`.
   The port is only for Coolify: the page is opened without it. Coolify makes an address up if you have a wildcard domain.
4. **Deploy**. The first time takes some minutes, because the simulation is compiled there for the browsers. At the
   end it makes the files for the pages of the database, which takes half a minute, and checks that all files for a simulation are there. If one is missing, the deployment fails and the old pages stay.

Steps and names are those of the [Coolify documentation](https://coolify.io/docs/applications/build-packs/docker-compose).

Nothing is updated by itself unless you switch it on in Coolify. Many commits come in here each day, and each one would build it again, so
**Deploy** by hand is better.

## What the server needs

| | |
|---|---|
| To build | Up to 2 GB of memory for the compilers, and 7 GB of disk with what is kept for the next time |
| To run | About 20 MB of memory, and 120 to 250 MB once somebody has opened the page. The container never gets more than 1 GB |
| Processor | Nearly nothing, because the browsers simulate. The first visitor after a start waits two seconds longer for the files |

It runs on Linux with an x86-64 or ARM processor, though only x86-64 was tried.

## How it simulates

"Simulate" plays on the device of the visitor. The server only hands out files, and has no program that could simulate. On the own computer, with
`npm run dev`, the page lets `mcp simulate` play instead: it is faster, and needs no compiler for WebAssembly. Both give the same runs.

- **What is loaded**: the program and the database once, 8 MB, and up to 0.3 MB for each map. The browser keeps them, and asks each time whether
  they have changed. The server makes them from the files in `world/` when somebody asks for them first: `tools/website/server/browser.ts`.
- **How fast**: a run takes about one and a half times as long as `mcp simulate` on the same computer. As many play at once as there are cores
  without one, up to 8, and 2 on phones and tablets.
- **Memory**: 100 to 200 MB for each run that plays at the same time.
- **How it is made**: `tools/web-simulation/build.sh` compiles the simulation to WebAssembly. The container does that by itself. SQLite needs a C
  compiler for WebAssembly there, so it runs on Linux, or on Windows in WSL. Without it the page says that it is not built.
- **Which maps there are**: the server asks the same program, once after each start.
- **Tried with** Chromium only. Firefox and Safari have all that it needs.

## Who may use it

- Everybody who knows the address, and everybody can start simulations. There is no login.
- Nobody waits for others, because each visitor simulates on the own device, up to 20 runs at a time.
- Other programs on the server come first when the processor is busy.

## What is on the server

- The pages, the program for the simulation, and the databases from `world/`, which are in this repository too: numbers and names from the Guild
  Wars Wiki and from recordings, what the quest log says about each quest, and the shape of the ground from the files of the game.
- No pictures and no models from the game. The browser of the visitor loads pictures, costs and descriptions of skills from the
  Guild Wars Wiki. The symbols of the map viewer are drawn by itself.
- No builds: "Save" keeps them in the browser of the visitor, and a team that is simulated never leaves it.

## Without Coolify

```bash
docker compose up -d --build
```

Then something has to pass on requests to port 8080 of the container.
