#!/bin/sh
set -eu

: "${PUID:=1000}"
: "${PGID:=1000}"

if [ "$(id -u)" = "0" ]; then
    # /app is the sole bind mount. Match its ownership to the host user before
    # dropping privileges so the SQLite database never remains root-owned.
    chown -R "${PUID}:${PGID}" /app
    exec su-exec "${PUID}:${PGID}" "$@"
fi

exec "$@"
