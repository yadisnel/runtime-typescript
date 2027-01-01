#!/usr/bin/env bash
# The registry as it is deployed, in the Docker of this machine: its executable, PostgreSQL, the image of `builder/` and
# containers that open real packages.
#
#   registry/tests/local/run.sh <rt of this machine> <folder of an rt toolchain for Linux of the same architecture>
#
# Both are of one commit and built with it in `RT_COMMIT`, as the toolchains of a release are.
#
# It leaves nothing in Docker but the images. Exit status: 0 when everything goes well, 2 for wrong arguments.
set -euo pipefail

if [[ $# -ne 2 || ! -x $1 || ! -d $2 ]]; then
  echo "usage: registry/tests/local/run.sh <rt> <toolchain folder for Linux>" >&2
  exit 2
fi
rt=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
toolchain=$(cd "$2" && pwd)
registry=$(cd "$(dirname "$0")/../.." && pwd)
case $(uname -m) in
  x86_64 | amd64) target=linux-x64 engine=X64 ;;
  *) target=linux-arm64 engine=ARM64 ;;
esac

run=rt-registry-local-$$
work=$(mktemp -d)
version=$("$rt" version | cut -d' ' -f2)
# What this machine has compiled before does not count.
export XDG_CACHE_HOME=$work/cache
postgres=postgres:18
builder="rt-registry-builder:local"
tunnel="rt-registry-tunnel:local"
containers=("$run-app" "$run-database" "$run-engine")

clean() {
  docker rm --force --volumes "${containers[@]}" >/dev/null 2>&1 || true
  docker network rm "$run-inside" "$run-outside" >/dev/null 2>&1 || true
  rm -rf "${work:?}"
}
trap clean EXIT

fail() {
  echo "FAILED: $1" >&2
  docker logs --tail 60 "$run-app" >&2 || true
  exit 1
}

# Waits for a command to go well: `until_ok <seconds> <what> <command…>`.
until_ok() {
  local left=$1 what=$2
  shift 2
  until "$@" >/dev/null 2>&1; do
    left=$((left - 1))
    [[ $left -gt 0 ]] || fail "$what does not come"
    sleep 1
  done
}

query() {
  docker exec --interactive "$run-database" psql --username postgres --quiet --tuples-only --no-align \
    --set ON_ERROR_STOP=1
}

echo "== the images and the executable"
docker build --quiet --build-context "toolchain=$toolchain" --tag "$builder" "$registry/builder" >/dev/null
printf 'FROM debian:trixie-slim\nRUN apt-get update && apt-get install --yes --no-install-recommends socat\n' |
  docker build --quiet --tag "$tunnel" - >/dev/null
# The code of the registry that runs at compile time needs a Linux that can confine it.
mkdir "$work/registry"
tar --create --directory "$registry" --exclude ./.rt --file - . | tar -xf - -C "$work/registry"
docker run --rm --user "$(id -u):$(id -g)" --env HOME=/tmp --volume "$work:/build" "$builder" \
  rt build -C /build/registry --out /build/dist
cp -R "$registry/migrations" "$work/dist/migrations"

echo "== the registry"
docker network create --internal "$run-inside" >/dev/null
docker network create "$run-outside" >/dev/null
docker run --detach --name "$run-database" --network "$run-outside" --env POSTGRES_HOST_AUTH_METHOD=trust \
  "$postgres" >/dev/null
docker run --detach --name "$run-engine" --network "$run-outside" --volume /var/run/docker.sock:/var/run/docker.sock \
  "$tunnel" socat TCP-LISTEN:2375,fork,reuseaddr UNIX-CONNECT:/var/run/docker.sock >/dev/null
until_ok 60 "the database" docker exec "$run-database" pg_isready --host 127.0.0.1 --username postgres

pair() {
  local key
  key=$(openssl genpkey -algorithm ed25519 -outform DER | openssl base64 -A)
  {
    printf %s "$key" | openssl base64 -d -A | tail -c 32
    printf %s "$key" | openssl base64 -d -A | openssl pkey -inform DER -pubout -outform DER | tail -c 32
  } | openssl base64 -A
}
{
  echo "DATABASE_URL=postgres://postgres@$run-database:5432/postgres"
  echo "APP_ADDRESS=http://localhost:3000"
  echo "APP_SIGNING_KEY=$(pair)"
  echo "APP_SECRET=$(openssl rand -hex 32)"
  echo "APP_STORAGE_FOLDER=/tmp/objects"
  echo "APP_BUILDER_IMAGE=$builder"
  echo "APP_BUILDER_TOOLCHAIN=$version"
  echo "APP_BUILDER_NETWORK=$run-inside"
  echo "APP_BUILDER_REGISTRY=http://registry:3000"
  echo "APP_BUILDER_${engine}_URL=http://$run-engine:2375"
} > "$work/environment"
docker create --name "$run-app" --network "$run-outside" --publish 127.0.0.1::3000 --env-file "$work/environment" \
  --volume "$work/dist:/app:ro" --workdir /app debian:trixie-slim /app/rt-registry >/dev/null
docker network connect --alias registry "$run-inside" "$run-app"
docker start "$run-app" >/dev/null
address=http://$(docker port "$run-app" 3000/tcp | head -1)
address=${address/127.0.0.1/localhost}
until_ok 60 "the registry" curl --fail --silent "$address/api/v1/search"

echo "== an account and its token"
RT_REGISTRY_TOKEN=rtr_$(openssl rand -hex 32)
export RT_REGISTRY_TOKEN
hash=$(printf %s "$RT_REGISTRY_TOKEN" | openssl dgst -sha256 -r | cut -d' ' -f1)
query <<SQL
insert into accounts (id, name, email) values ('00000000-0000-4000-8000-000000000001', 'Ann', 'ann@example.com');
insert into scopes (name, skeleton, created_by) values ('acme', 'acme', '00000000-0000-4000-8000-000000000001');
insert into members (scope, account, role) values ('acme', '00000000-0000-4000-8000-000000000001', 'owner');
insert into tokens (hash, id, account, scope, actions, label, expires_at)
values ('$hash', '00000000-0000-4000-8000-000000000002', '00000000-0000-4000-8000-000000000001', 'acme',
  array['publish', 'yank'], 'local', now() + interval '1 hour');
SQL

# Makes a package in a folder: `package <folder> <version> <body of its module>`.
package() {
  mkdir -p "$work/$1/src"
  printf '[package]\nname = "@acme/dates"\nversion = "%s"\ndescription = "Reads the days"\nlicense = "MIT"\nrepository = "https://git.example/acme/dates"\n\n[registries]\ndefault = "%s"\n' \
    "$2" "$address" > "$work/$1/rt.toml"
  printf '# Dates\n' > "$work/$1/README.md"
  printf '%s\n' "$3" > "$work/$1/src/mod.ts"
}

echo "== a valid package"
package good 1.0.0 'export function next(day: number): number { return day + 1; }'
printf 'import { expect, test } from "rt:test";\n\nimport { next } from "./mod.ts";\n\ntest("the next day", () => {\n  expect(next(1)).toBe(2);\n});\n' \
  > "$work/good/src/mod.test.ts"
"$rt" publish -C "$work/good" || fail "a valid package is refused"
"$rt" publish -C "$work/good" 2> "$work/again" && fail "a version is published twice"
grep -q "exists" "$work/again" || fail "the second time says something else: $(cat "$work/again")"

echo "== a package with an error of types, past the check of the client"
package wrong 2.0.0 'export const day: number = "one";'
tar --create --directory "$work/wrong" --format ustar README.md rt.toml src/mod.ts | zstd --quiet > "$work/wrong.zst"
answer=$(curl --silent --output "$work/refused" --write-out '%{http_code}' --request PUT \
  --header "authorization: Bearer $RT_REGISTRY_TOKEN" --header "content-type: application/zstd" \
  --data-binary "@$work/wrong.zst" "$address/api/v1/packages/acme/dates/2.0.0")
[[ $answer == 422 ]] || fail "a package with an error gets $answer: $(cat "$work/refused")"

echo "== its reference build"
built() {
  [[ $(echo "select state from builds where target = '$target'" | query) == passed ]]
}
ended() {
  [[ $(echo "select state from builds where target = '$target'" | query) =~ ^(passed|failed)$ ]]
}
until_ok 600 "the end of the reference build" ended
built || fail "the reference build fails: $(echo "select log from builds where target = '$target'" | query)"
[[ $(echo "select tests from builds where target = '$target'" | query) == passed ]] || fail "its tests did not run"
[[ $(echo "select count(*) from documents" | query) == 1 ]] || fail "it has no documentation"
curl --fail --silent --output "$work/ir" "$address/api/v1/packages/acme/dates/1.0.0/ir/$target?toolchain=$version" ||
  fail "its IR is not downloaded"
zstd --quiet --test "$work/ir" || fail "its IR is broken"

echo "== a project that uses it"
mkdir -p "$work/user/src"
printf '[package]\nname = "user"\nversion = "0.0.0"\n\n[registries]\ndefault = "%s"\n' "$address" > "$work/user/rt.toml"
printf 'import { next } from "@acme/dates";\n\nconsole.log(next(1));\n' > "$work/user/src/main.ts"
"$rt" add -C "$work/user" @acme/dates || fail "the package is not added"
"$rt" check -C "$work/user" || fail "the project that uses it has errors"

echo "== its compiled code"
"$rt" build -C "$work/user" --target "$target" --timings 2> "$work/build" || fail "the project that uses it is not built"
grep -q "@acme/dates/.* (cache)$" "$work/build" || fail "its compiled code is not used: $(cat "$work/build")"

echo "== the advisories that it sees"
"$rt" audit -C "$work/user" || fail "it is affected before there is an advisory"
# Warns of the packages with this condition, up to the version: `warn <number> <condition> <version>`.
warn() {
  query <<SQL
insert into advisories (id, package, affected, severity, description, written_by)
select 'RTSA-2026-000$1', $2, '<=$3', 'high', 'A test advisory', '00000000-0000-4000-8000-000000000001';
SQL
}
warn 1 "(select id from packages where name = 'dates')" 1.0.0
warn 2 null "$version"
"$rt" audit -C "$work/user" > "$work/audit" && fail "an advisory of a severity high does not fail"
[[ $(grep -c "A test advisory" "$work/audit") == 2 ]] || fail "it does not see both advisories: $(cat "$work/audit")"

left=$(docker ps --all --quiet --filter label=dev.rt.registry --filter "network=$run-inside" | wc -l)
[[ $left -eq 0 ]] || fail "$left containers of packages are left"
echo OK
