# Build editor and map viewer on a server

`docker-compose.yaml` builds one container with both: the build editor with its simulation at `/`, and the map viewer at `/maps/`. It is made for
[Coolify](https://coolify.io), and works with Docker alone too.

## With Coolify

1. Open a project, **+ New**, and choose the public repository `https://github.com/0clank/Rust4GW`, branch `main`.
2. Set the build strategy (in older versions "Build Pack") to **Docker Compose**, the base directory to `/` and the location of the compose file to
   `/docker-compose.yaml`.
3. Under **Domains**, give the service `pages` your address with the port of the container behind it, such as `https://builds.example.com:8080`.
   The port is only for Coolify: the page is opened without it. Coolify makes an address up if you have a wildcard domain.
4. **Deploy**. The first time takes some minutes, because the simulation is compiled on the server.

Steps and names are those of the [Coolify documentation](https://coolify.io/docs/applications/build-packs/docker-compose).

Nothing is updated by itself unless you switch it on in Coolify. Many commits come in here each day, and each one would build it again, so
**Deploy** by hand is better.

## What the server needs

| | |
|---|---|
| To build | Up to 2 GB of memory for the compilers, and 7 GB of disk with what is kept for the next time |
| To run | About 50 MB of memory, and 65 MB more while something is simulated. The container never gets more than 1 GB |
| Simulation on the server | One processor core needs about 9 s for one run on Jaya Bluffs with eight members, and 6 s for each further one. More cores play more runs at once |

| Simulation in the browser | Only the files. The first visitor after a start waits two seconds longer for them, and the memory grows to about 250 MB |

It runs on Linux with an x86-64 or ARM processor, though only x86-64 was tried.

## Simulating in the browser

The page has two buttons. "Simulate" plays on the server, and "Simulate in the browser" on the device of the visitor, with the same runs as
result. The second one is new, and once it has proved itself the server does not need to simulate any more.

- **What is loaded**: the program and the database once, 8 MB, and up to 0.3 MB for each map. The browser keeps them, and asks each time whether
  they have changed. The server makes them from the files in `world/` when somebody asks for them first: `tools/build-editor/server/browser.ts`.
- **How fast**: a run takes about one and a half times as long as `mcp simulate` on the same computer. As many play at once as there are cores
  without one, up to 8, and 2 on phones and tablets.
- **Memory**: 100 to 200 MB for each run that plays at the same time.
- **How it is made**: `tools/web-simulation/build.sh` compiles the simulation to WebAssembly. The container does that by itself. SQLite needs a C
  compiler for WebAssembly there, so it runs on Linux, or on Windows in WSL. Without it the second button says that it is not built.
- **Tried with** Chromium only. Firefox and Safari have all that it needs.

## Who may use it

- Everybody who knows the address, and everybody can start simulations. There is no login.
- One simulation plays on the server at a time, with up to 20 runs. Five more wait for their turn, and others are asked to come back later. One that needs
  more than 20 minutes is stopped. `SIMULATIONS_AT_ONCE` allows more of them.
- Other programs on the server come first when the processor is busy.

## What is on the server

- The pages, the program for the simulation, and the databases from `world/`, which are in this repository too: numbers and names from the Guild
  Wars Wiki and from recordings, what the quest log says about each quest, and the shape of the ground from the files of the game.
- No pictures and no models from the game. The browser of the visitor loads pictures, costs and descriptions of skills from the
  Guild Wars Wiki. The symbols of the map viewer are drawn by itself.
- No builds: "Save" keeps them in the browser of the visitor. A simulated team is deleted as soon as its simulation is over.

## Without Coolify

```bash
docker compose up -d --build
```

Then something has to pass on requests to port 8080 of the container.
