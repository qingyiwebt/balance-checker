# balance-checker

## Docker (Alpine x86_64)

The image is built and run for `linux/amd64`. Its only data directory is
`/app`: place both `config.toml` and the SQLite database there. The program
binary remains outside that mount.

Create the mounted directory and configuration:

```sh
mkdir -p app
cp config.toml.example app/config.toml
```

Initialize the database, then start the service. `PUID` and `PGID` make the
container process match the host user; the entrypoint applies that ownership to
`/app` before dropping privileges.

```sh
PUID=$(id -u) PGID=$(id -g) docker compose -f compose.example.yml run --rm balance-checker init
PUID=$(id -u) PGID=$(id -g) docker compose -f compose.example.yml up -d
```

The compose example has exactly one mount, `./app:/app`. Do not mount a config
file or database separately. Build manually with:

```sh
docker build --platform linux/amd64 -t balance-checker:local .
```
