FROM rust:1-bookworm AS builder
WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY index.html ./index.html
COPY offline.html ./offline.html
COPY manifest.webmanifest ./manifest.webmanifest
COPY sw.js ./sw.js
COPY og-image.png ./og-image.png
COPY icon-192.png ./icon-192.png
COPY icon-512.png ./icon-512.png

RUN cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates && rm -rf /var/lib/apt/lists/*
WORKDIR /app

COPY --from=builder /app/target/release/tnpschub-server /usr/local/bin/tnpschub-server
COPY index.html /app/index.html
COPY offline.html /app/offline.html
COPY manifest.webmanifest /app/manifest.webmanifest
COPY sw.js /app/sw.js
COPY og-image.png /app/og-image.png
COPY icon-192.png /app/icon-192.png
COPY icon-512.png /app/icon-512.png
COPY questions /app/questions

RUN mkdir -p /data
ENV PORT=8080
ENV DATABASE_URL=sqlite:///data/tnpschub.db?mode=rwc
EXPOSE 8080

CMD ["/usr/local/bin/tnpschub-server"]
