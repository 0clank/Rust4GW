# The website with all its tools, for a server. Built from the folder of the repository by
# docker-compose.yaml. How to use it: docs/hosting.md

# The simulation, for the browsers of the visitors. SQLite in it is written in C, and for that Ubuntu has what was tried
FROM ubuntu:24.04 AS simulation
RUN apt-get update && apt-get install -y --no-install-recommends build-essential ca-certificates clang llvm wasi-libc \
    && rm -rf /var/lib/apt/lists/*
ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo PATH=/usr/local/cargo/bin:$PATH
COPY --from=rust:1.100-slim-trixie /usr/local/rustup /usr/local/rustup
COPY --from=rust:1.100-slim-trixie /usr/local/cargo/bin /usr/local/cargo/bin
WORKDIR /src
COPY Cargo.toml Cargo.lock clippy.toml ./
COPY apps apps
COPY crates crates
# In the program, for its other uses
COPY docs/bot-format.md docs/python.md docs/
COPY tools/Cargo.toml tools/Cargo.toml
COPY tools/src tools/src
COPY tools/web-simulation tools/web-simulation
# Two tables of gw-data are made from it: crates/gw-data/build.rs
COPY world/world.db world/world.db
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,id=browser,target=/src/target \
    tools/web-simulation/build.sh --locked && cp target/wasm32-wasip1/release/simulation.wasm /simulation.wasm

FROM node:22-trixie-slim AS pages
WORKDIR /src
COPY tools/website/package.json tools/website/package-lock.json tools/website/
RUN npm --prefix tools/website ci
COPY tools tools
# The map viewer has the lists of outposts and exits in it
COPY crates/gw-data/src crates/gw-data/src
# The route planner has them as examples
COPY bots/farms bots/farms
RUN npm --prefix tools/website run build && npm --prefix tools/website prune --omit=dev

FROM node:22-trixie-slim
WORKDIR /app
ENV NODE_ENV=production
# The same folders as in the repository, with only what is read. No picture of the game is in here: see .dockerignore
COPY world world
COPY bots bots
COPY skills skills
COPY crates/gw-data/src crates/gw-data/src
COPY crates/gw-simulate/src/summons.rs crates/gw-simulate/src/summons.rs
COPY --from=pages /src/tools/website/dist tools/website/dist
COPY --from=pages /src/tools/website/dist-server tools/website/dist-server
COPY --from=pages /src/tools/website/node_modules tools/website/node_modules
COPY --from=pages /src/tools/website/package.json tools/website/package.json
# The steps that bring the database up to date
COPY --from=pages /src/tools/website/migrations tools/website/migrations
COPY --from=simulation /simulation.wasm target/wasm32-wasip1/release/simulation.wasm
# Makes what the pages of the database load. Without a file that they or the simulation need, nothing is built, and the old pages stay
RUN ["node", "tools/website/dist-server/main.js", "check"]
USER node
# The server is another user than the one that made them. If it cannot read them, no page has any data
RUN ["test", "-r", "tools/website/prepared/maps.json.gz"]
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s \
    CMD ["node", "-e", "fetch('http://127.0.0.1:' + (process.env.PORT || 8080) + '/health').then((it) => process.exit(it.ok ? 0 : 1), () => process.exit(1))"]
CMD ["node", "tools/website/dist-server/main.js"]
