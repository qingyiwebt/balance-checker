# Select the target platform at build time, for example: --platform linux/amd64.
FROM rust:1.94-alpine AS builder

RUN apk add --no-cache build-base musl-dev pkgconfig

WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src ./src
RUN cargo build --release --locked

FROM alpine:3.21

RUN apk add --no-cache ca-certificates libgcc libstdc++ su-exec \
    && mkdir /app

COPY --from=builder /src/target/release/balance-checker /usr/local/bin/balance-checker
COPY --chmod=755 docker/entrypoint.sh /usr/local/bin/entrypoint

WORKDIR /app
VOLUME ["/app"]
EXPOSE 8082

ENTRYPOINT ["/usr/local/bin/entrypoint"]
CMD ["balance-checker"]
