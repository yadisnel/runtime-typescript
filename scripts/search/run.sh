#!/usr/bin/env bash
# Looks at a site as a search engine does, with Lighthouse and the schema of sitemaps.org.
#
#   scripts/search/run.sh <origin>   checks the site that a server has at that origin
#   scripts/search/run.sh --speed <address>   writes how fast the page at that address is, on a desktop
#   scripts/search/run.sh --test     runs the tests of both, on sites of their own
#
# It installs Node, the packages of package-lock.json and the schema in target/search the first time. `CHROME_PATH`
# names the browser; by default, the `chromium` of the path.
# Exit status: 0 when everything is right, 1 when something is not, or 2 on a usage error.
set -euo pipefail

readonly SCHEMA_URL=https://www.sitemaps.org/schemas/sitemap/0.9/sitemap.xsd
readonly SCHEMA_SHA256=fbec77e84467050d5667394a57cc5cdfe1239d80aca1d61e9e0827173c3d9df9

if [[ $# -ne 1 && ! ($# -eq 2 && $1 == --speed) ]]; then
  sed -n '2,11p' "$0" >&2
  exit 2
fi
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
tool=$root/target/search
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

sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d' ' -f1
  else
    shasum -a 256 "$1" | cut -d' ' -f1
  fi
}

export SITEMAP_XSD=$tool/sitemap.xsd
if [[ ! -f $SITEMAP_XSD || $(sha256_of "$SITEMAP_XSD") != "$SCHEMA_SHA256" ]]; then
  curl -sSfL --retry 3 -o "$SITEMAP_XSD" "$SCHEMA_URL"
  if [[ $(sha256_of "$SITEMAP_XSD") != "$SCHEMA_SHA256" ]]; then
    echo "search: the schema of $SCHEMA_URL is not the pinned one" >&2
    exit 1
  fi
fi

cp "$here"/*.mjs "$here"/package*.json "$tool"
if ! cmp -s "$here/package-lock.json" "$tool/installed.json"; then
  (cd "$tool" && npm ci --ignore-scripts --no-audit --no-fund >&2)
  cp "$here/package-lock.json" "$tool/installed.json"
fi

CHROME_PATH=${CHROME_PATH:-$(command -v chromium || true)}
if [[ -z $CHROME_PATH ]]; then
  echo "search: no chromium in the path, and CHROME_PATH names none" >&2
  exit 1
fi
export CHROME_PATH
if [[ $1 == --test ]]; then
  exec node --test "$tool/check.test.mjs" "$tool/speed.test.mjs"
fi
if [[ $1 == --speed ]]; then
  exec node "$tool/speed.mjs" "$2"
fi
exec node "$tool/check.mjs" "$1" "$SITEMAP_XSD"
