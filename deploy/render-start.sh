#!/bin/sh
# Starts one program on Render: `render-start api` or `render-start worker`.
#
# Render puts a service's secret files at /etc/secrets/<name>, and its docs do not say what mode they have. Our programs refuse
# a key file that group or others can read, so this copies each secret file into a private directory with mode 600 and the
# settings point there (/tmp/eschess-secrets/<name>). It then applies any pending migrations (on Render a pre-deploy command
# is paid-only; migrating here works on any plan, and two programs migrating at once take turns) and starts the program.
set -eu

dir=/tmp/eschess-secrets
mkdir -p "$dir"
chmod 700 "$dir"
if [ -d /etc/secrets ]; then
  for f in /etc/secrets/*; do
    [ -f "$f" ] || continue
    name=$(basename "$f")
    if ! (umask 077 && cat "$f" > "$dir/$name"); then
      # Only file details are printed, never what is inside.
      echo "cannot read the secret file $f as user $(id -u):$(id -g)" >&2
      ls -ln /etc/secrets >&2
      exit 1
    fi
  done
fi

case "${1:-}" in
  api)    eschess-migrate; exec eschess-api ;;
  worker) eschess-migrate; exec eschess-worker ;;
  *)      echo "usage: render-start api|worker" >&2; exit 2 ;;
esac
