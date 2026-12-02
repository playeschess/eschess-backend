# One image with the three programs: eschess-api, eschess-worker and eschess-migrate. The command picks which one runs.
#
#   docker build -t eschess-backend .
#
# The database migrations are compiled into eschess-migrate, so nothing else needs to be copied in.
FROM rust:1-bookworm AS build
WORKDIR /src
COPY . .
# --locked: build exactly what Cargo.lock says. The cache mounts only speed up rebuilds; the image does not contain them.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p eschess-api -p eschess-worker -p eschess-migrate \
    && mkdir /out \
    && cp target/release/eschess-api target/release/eschess-worker target/release/eschess-migrate /out/

FROM debian:bookworm-slim
# Certificates, so the programs can reach Stellar, Lichess and the fiat provider over https.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /out/ /usr/local/bin/
COPY deploy/render-start.sh /usr/local/bin/render-start
# Not root. The compose file sets the user to whoever owns the secret key files, because those files must be readable
# only by their owner and the programs refuse a key file that is not. Group 1000 is the group Render gives its secret
# files (/etc/secrets), so this user can read them there; render-start copies them somewhere private.
USER 10001:1000
EXPOSE 8080
CMD ["eschess-api"]
