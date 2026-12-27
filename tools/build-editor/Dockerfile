# The build editor with its simulation, and the map viewer, for a server. Built from the folder of the repository by
# docker-compose.yaml. How to use it: docs/hosting.md

FROM rust:1.100-slim-trixie AS simulation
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
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,target=/src/target \
    cargo build --locked --release -p mcp && cp target/release/mcp /mcp

# The same program for the browsers of the visitors. SQLite in it is written in C, and for that Ubuntu has what was tried
FROM ubuntu:24.04 AS browser
RUN apt-get update && apt-get install -y --no-install-recommends build-essential ca-certificates clang llvm wasi-libc \
    && rm -rf /var/lib/apt/lists/*
ENV RUSTUP_HOME=/usr/local/rustup CARGO_HOME=/usr/local/cargo PATH=/usr/local/cargo/bin:$PATH
COPY --from=simulation /usr/local/rustup /usr/local/rustup
COPY --from=simulation /usr/local/cargo/bin /usr/local/cargo/bin
# Not before the other one is done, so that a small server does not run out of memory
COPY --from=simulation /src /src
WORKDIR /src
RUN --mount=type=cache,target=/usr/local/cargo/registry --mount=type=cache,id=browser,target=/src/target \
    tools/web-simulation/build.sh --locked && cp target/wasm32-wasip1/release/simulation.wasm /simulation.wasm

FROM node:22-trixie-slim AS pages
WORKDIR /src
COPY tools/build-editor/package.json tools/build-editor/package-lock.json tools/build-editor/
COPY tools/map-viewer/package.json tools/map-viewer/package-lock.json tools/map-viewer/
RUN npm --prefix tools/build-editor ci && npm --prefix tools/map-viewer ci
COPY tools tools
# The map viewer has the lists of outposts and exits in it
COPY crates/gw-data/src crates/gw-data/src
RUN npm --prefix tools/build-editor run build && npm --prefix tools/map-viewer run build \
    && npm --prefix tools/build-editor prune --omit=dev

FROM node:22-trixie-slim
WORKDIR /app
ENV NODE_ENV=production
# The same folders as in the repository, with only what is read. No picture of the game is in here: see .dockerignore
COPY world world
COPY bots/auto bots/auto
COPY bots/missions bots/missions
COPY skills skills
COPY crates/gw-data/src crates/gw-data/src
COPY crates/gw-simulate/src/summons.rs crates/gw-simulate/src/summons.rs
COPY --from=pages /src/tools/build-editor/dist tools/build-editor/dist
COPY --from=pages /src/tools/build-editor/dist-server tools/build-editor/dist-server
COPY --from=pages /src/tools/build-editor/node_modules tools/build-editor/node_modules
COPY --from=pages /src/tools/build-editor/package.json tools/build-editor/package.json
COPY --from=pages /src/tools/map-viewer/dist tools/map-viewer/dist
COPY --from=simulation /mcp target/release/mcp
COPY --from=browser /simulation.wasm target/wasm32-wasip1/release/simulation.wasm
USER node
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s \
    CMD ["node", "-e", "fetch('http://127.0.0.1:' + (process.env.PORT || 8080) + '/health').then((it) => process.exit(it.ok ? 0 : 1), () => process.exit(1))"]
CMD ["node", "tools/build-editor/dist-server/main.js"]
