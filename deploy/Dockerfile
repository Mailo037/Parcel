# Parcel as a website. Built from the main folder:
#   docker build -f deploy/Dockerfile -t parcel .
# deploy/compose.yaml does that by itself, see docs/SERVER.md.

FROM node:24-trixie-slim AS ui
WORKDIR /src
COPY package.json package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY vite.config.ts ./
COPY ui ui
RUN npm run build

# The same Debian as below, so that the program finds the C library it was built with.
FROM rust:1-slim-trixie AS server
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
# Never built here, but cargo reads every part of the workspace.
COPY native native
# The server draws two small pages itself and takes their texts from here.
COPY ui/src/lib/i18n/locales ui/src/lib/i18n/locales
# The libraries stay built for the next update. Files from a downloaded archive can be older than
# the last build, and cargo would take them for unchanged, so they get a new date.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    find crates native ui -type f -exec touch {} + \
    && cargo build --release --locked -p parcel-server \
    && install target/release/parcel-server /usr/local/bin/

FROM debian:trixie-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --uid 10001 --no-create-home --home-dir /data --shell /usr/sbin/nologin parcel \
    && install -d -o parcel -g parcel -m 700 /data
COPY --from=ui /src/ui/dist /usr/local/share/parcel
COPY --from=server /usr/local/bin/parcel-server /usr/local/bin/
ENV PARCEL_DATA=/data PARCEL_UI=/usr/local/share/parcel PARCEL_LISTEN=0.0.0.0:4600
USER 10001:10001
VOLUME /data
EXPOSE 4600
HEALTHCHECK --interval=30s --timeout=6s --start-period=30s CMD ["parcel-server", "health"]
CMD ["parcel-server"]
