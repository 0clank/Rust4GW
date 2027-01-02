# The website on a server

`docker-compose.yaml` starts three containers: `pages` is the whole website, with a start page at `/` and an address for each tool, such as
`/build-editor` and `/map-viewer`. `database` is Postgres with the accounts, and `backup` copies it once a day. Links from before, to `/maps/` and
to a team at `/`, still lead to the right page. It is made for [Coolify](https://coolify.io), and works with Docker alone too.

## With Coolify

1. Open a project, **+ New**, and choose the public repository `https://github.com/0clank/Rust4GW`, branch `main`.
2. Set the build strategy (in older versions "Build Pack") to **Docker Compose**, the base directory to `/` and the location of the compose file to
   `/docker-compose.yaml`.
3. Under **Domains**, give the service `pages` your address with the port of the container behind it, such as `https://builds.example.com:8080`.
   The port is only for Coolify: the page is opened without it. Coolify makes an address up if you have a wildcard domain.
4. **Deploy**. The first time takes some minutes, because the simulation is compiled there for the browsers. At the
   end it makes the files for the pages of the database, which takes half a minute, and checks that all files for a simulation are there. If one is missing, the deployment fails and the old pages stay.

The password of the database and the secret for the cookies are made up by Coolify, so everybody can sign in with an email and a password right
away. For more, write these under **Environment Variables**, and deploy again:

| | |
|---|---|
| `DISCORD_CLIENT_ID`, `DISCORD_CLIENT_SECRET` | To sign in with Discord: [below](#sign-in-with-discord) |
| `DISCORD_PUBLIC_KEY` | For the bot with `/foe`, `/team`, `/best` and `/today`: [below](#the-bot-in-discord) |
| `DISCORD_TODAY_WEBHOOK` | The channel that gets the Zaishen quests of each day: [below](#the-quests-of-each-day-in-a-channel) |
| `SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASSWORD`, `MAIL_FROM` | Who sends emails for the website. With them, a new address has to be confirmed, and whoever forgot the password gets a link. The port is 587 if nothing else is said |
| `CONTACT` | How to reach you. It is shown on `/privacy` |

To become an admin, sign in on the website, open `/admin`, and write the value of `SERVICE_PASSWORD_ADMIN` there. Coolify has made it up and shows
it with the other variables. From there you can make others admins too.

### Sign in with Discord

1. Open the [Discord Developer Portal](https://discord.com/developers/applications) and create an application. Its name and picture are what
   people see when they sign in.
2. Under **OAuth2**, copy the client ID and the client secret into Coolify, as `DISCORD_CLIENT_ID` and `DISCORD_CLIENT_SECRET`.
3. There, add the redirect `https://builds.example.com/api/auth/callback/discord` with your address.

The website only asks Discord who somebody is, and not for the email.

### The bot in Discord

It uses the same application, so do the steps above first.

1. In the portal, copy the **Public Key** from **General Information** into Coolify, as `DISCORD_PUBLIC_KEY`, and **Deploy**. The server tells Discord
   its commands when it starts. If that does not work, `/admin` says why.
2. Back under **General Information**, write `https://builds.example.com/api/discord` with your address into **Interactions Endpoint URL** and save.
   Discord asks the website at once whether it is right, so this only works after the deployment.
3. Under **Installation**, switch on **User Install** and **Guild Install**, both with the scope `applications.commands`, and choose the
   **Discord Provided Link**. This link adds the bot to a server or to an account, and `/api` on the website shows it too.

### The quests of each day in a channel

This works without the bot too.

1. In Discord, open the settings of the channel, then **Integrations**, **Webhooks** and **New Webhook**. Give it a name and a picture, and press
   **Copy Webhook URL**.
2. Write it into Coolify as `DISCORD_TODAY_WEBHOOK`, and **Deploy**. The quests of today come a minute after the start, and from then on new ones each
   day at 16:00 UTC. If that does not work, `/admin` says why.

Whoever has this address can write into the channel, so keep it to yourself. The links in the messages have the address that Coolify gives to `pages`.
Without Coolify, write it into `.env` as `SERVICE_URL_PAGES_8080`.

### New versions

Steps and names are those of the [Coolify documentation](https://coolify.io/docs/applications/build-packs/docker-compose).

Nothing is updated by itself unless you switch it on in Coolify. Many commits come in here each day, and each one would build it again, so
**Deploy** by hand is better.

## What the server needs

| | |
|---|---|
| To build | Up to 2 GB of memory for the compilers, and 7 GB of disk with what is kept for the next time |
| To run | About 20 MB of memory for the pages, and 120 to 250 MB once somebody has opened one. While it checks a run for the leaderboards, up to 400 MB more. They never get more than 1 GB, the database 512 MB, and the backup 256 MB |
| Processor | The browsers simulate, and the server only plays some of the best runs again: one core for half of the time while there are any, with the lowest priority. The first visitor after a start waits two seconds longer for the files |

It runs on Linux with an x86-64 or ARM processor, though only x86-64 was tried.

## How it simulates

"Simulate" plays on the device of the visitor, and the server hands out the files for it. It plays only to check runs that visitors have sent, with the
same files as a browser: [Leaderboards](../tools/website/README.md#leaderboards). On the own computer, with
`npm run dev`, the page lets `mcp simulate` play instead: it is faster, and needs no compiler for WebAssembly. Both give the same runs.

- **What is loaded**: the program and the database once, 8 MB, and up to 0.3 MB for each map. The browser keeps them, and asks each time whether
  they have changed. The server makes them from the files in `world/` when somebody asks for them first: `tools/website/server/browser.ts`.
- **How fast**: a run takes about one and a half times as long as `mcp simulate` on the same computer. As many play at once as there are cores
  without one, up to 8, and 2 on phones and tablets.
- **Memory**: 100 to 200 MB for each run that plays at the same time.
- **A whole campaign**, on `/campaign-simulator`, loads 28 MB, the ground of more than a hundred maps, and needs 600 MB and about three minutes. When
  somebody asks for these files first, the server needs 520 MB for a few seconds to make them.
- **How it is made**: `tools/web-simulation/build.sh` compiles the simulation to WebAssembly. The container does that by itself. SQLite needs a C
  compiler for WebAssembly there, so it runs on Linux, or on Windows in WSL. Without it the page says that it is not built.
- **Which maps there are**: the server asks the same program, once after each start.
- **Tried with** Chromium only. Firefox and Safari have all that it needs.

## Who may use it

- Everybody who knows the address, and everybody can start simulations. Nobody needs an account for a tool.
- Other programs and websites can ask for the data of the game at `/api/v1`: [Public API](../tools/website/README.md#public-api).
- Nobody waits for others, because each visitor simulates on the own device, up to 20 runs at a time.
- Other programs on the server come first when the processor is busy.

## What is on the server

- The pages, the program for the simulation, and the databases from `world/`, which are in this repository too: numbers and names from the Guild
  Wars Wiki and from recordings, what the quest log says about each quest, and the shape of the ground from the files of the game.
- No pictures and no models from the game. The browser of the visitor loads pictures, costs and descriptions of skills from the
  Guild Wars Wiki. The symbols of the map viewer are drawn by itself.
- In the database: teams that visitors have simulated, without names, and how their runs ended. How often each page was opened on a day, and by how
  many visitors, without who it was. Who has an account, and what they keep in it. What players say about teams that they have played. With which team
  somebody takes part in a [contest](../tools/website/README.md#contests), and the simulation that it is played with.
  Admins see names, emails and how much somebody has stored, but not what. "Save" keeps a team in the browser of the visitor, and only goes to the server
  for those who are signed in. `/privacy` says it to visitors, so it has to change with what is stored.

## The database

It is in the volume `database`, and stays when a new version is deployed. The website brings its tables up to date when it starts, with the steps in
`tools/website/migrations`. While the database does not answer, all tools still work, and nobody can sign in.

`backup` copies it once a day into the volume `backups`, and keeps the last 14 copies. They are on the same server, so take one away from time to
time. On the server, with the names that `docker ps` shows:

```bash
docker exec <backup> ls -l /backups
docker cp <backup>:/backups/2026-12-28.dump .
```

To bring one back, stop `pages` in Coolify and let the copy replace what is there:

```bash
docker exec <backup> pg_restore --clean --if-exists --dbname rust4gw /backups/2026-12-28.dump
```

[Recordings that people send in](recordings.md#recordings-of-others) are not in the copies, because they are large: up to 5 GB, all of them in the volume `database`.
After a copy is brought back, there are none on the website. The same goes for the first films of the
[fight cinema](../tools/website/README.md#fight-cinema), which only admins could make. New ones are not on the server at all.
The simulations that are kept for [contests](../tools/website/README.md#contests) are not in the copies either, about 12 MB for each. After a copy is brought back, a contest
goes on with the simulation of today. Then everybody has to enter again, and the finals from before cannot be watched any more.

Devices that are signed in notice it, and send again what the copy does not have yet.

## Without Coolify

Write what Coolify would make up into a file `.env` next to `docker-compose.yaml`: `SERVICE_PASSWORD_DATABASE` and
`SERVICE_PASSWORD_ADMIN` with letters and digits, and `SERVICE_BASE64_64_AUTH` with at least 32 of them.

```bash
docker compose up -d --build
```

Then something has to pass on requests to port 8080 of the container.
