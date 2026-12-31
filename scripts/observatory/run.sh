#!/usr/bin/env bash
# Looks at the home page of a server of this machine with the HTTP Observatory of Mozilla.
#
#   scripts/observatory/run.sh <cert.pem> <port of http> <port of https>
#   scripts/observatory/run.sh --test     runs the tests of the check, on sites of its own
#
# The certificate is that of the server, for 127.0.0.1. The first time it installs Node and the packages of
# package-lock.json in target/observatory; the scanner itself speaks with nobody but the server.
# Exit status: 0 when everything is right, 1 when something is not, or 2 on a usage error.
set -euo pipefail

if [[ $# -ne 3 && "$*" != --test ]]; then
  sed -n '2,9p' "$0" >&2
  exit 2
fi
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
tool=$root/target/observatory
mkdir -p "$tool"

# The Node of the machine does when it is of the pinned major version: only Linux has a pinned one.
if [[ $(uname -s) == Linux ]]; then
  archive=$("$root/scripts/fetch-pinned.sh" node "$root/target/pinned/node")
  home=$tool/$(basename "$archive" .tar.xz)
  if [[ ! -x $home/bin/node ]]; then
    tar -xf "$archive" -C "$tool"
  fi
  export PATH=$home/bin:$PATH
fi

cp "$here"/*.mjs "$here"/package*.json "$tool"
if ! cmp -s "$here/package-lock.json" "$tool/installed.json"; then
  (cd "$tool" && npm ci --ignore-scripts --no-audit --no-fund >&2)
  # The script of the package that does not run brings the sites that browsers open with HTTPS alone. No server of this
  # machine is one of them.
  echo '{}' >"$tool/node_modules/@mdn/mdn-http-observatory/conf/hsts-preload.json"
  cp "$here/package-lock.json" "$tool/installed.json"
fi

if [[ $1 == --test ]]; then
  export CERTIFICATE_FOLDER=$tool/certificate
  mkdir -p "$CERTIFICATE_FOLDER"
  openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 30 -subj /CN=127.0.0.1 \
    -addext subjectAltName=IP:127.0.0.1 -keyout "$CERTIFICATE_FOLDER/key.pem" -out "$CERTIFICATE_FOLDER/cert.pem" \
    2>/dev/null
  NODE_EXTRA_CA_CERTS=$CERTIFICATE_FOLDER/cert.pem exec node --test "$tool/check.test.mjs"
fi
NODE_EXTRA_CA_CERTS=$1 exec node "$tool/check.mjs" "$2" "$3"
