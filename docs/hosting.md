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
5. The password is `SERVICE_PASSWORD_PAGES` under **Environment Variables**. The browser also asks for a name: any will do.

Steps and names are those of the [Coolify documentation](https://coolify.io/docs/applications/build-packs/docker-compose).

Nothing is updated by itself unless you switch it on in Coolify. Many commits come in here each day, and each one would build it again, so
**Deploy** by hand is better.

## What the server needs

| | |
|---|---|
| To build | Up to 2 GB of memory for the compilers, and 5 GB of disk with what is kept for the next time |
| To run | About 50 MB of memory, and 65 MB more while something is simulated. The container never gets more than 1 GB |
| Simulation | One processor core needs about 9 s for one run on Jaya Bluffs with eight members, and 6 s for each further one. More cores play more runs at once |

It runs on Linux with an x86-64 or ARM processor, though only x86-64 was tried.

## Who may use it

- Without the password one sees nothing. To let everybody in, set `WITHOUT_LOGIN` to `yes`.
- One simulation plays at a time, with up to 20 runs. Five more wait for their turn, and others are asked to come back later. One that needs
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
SERVICE_PASSWORD_PAGES=choose-one docker compose up -d --build
```

Then something has to pass on requests to port 8080 of the container, with HTTPS: the password is only safe with it.
