#!/usr/bin/env bash
# Tests of e2e/run.sh (065 FR-004, contract api-e2e.md) with a fake `docker` and a fake scripts/test-linux.sh that record
# their arguments. Prints one line per failed check and exits 1 if any failed.
set -uo pipefail

repo=$(cd "$(dirname "$0")/../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
failures=0

fail() {
  echo "e2e_run_test: $1" >&2
  failures=$((failures + 1))
}

checkout=$work/checkout
mkdir -p "$checkout/scripts" "$work/bin" "$work/none"
for suite in cli examples tests security editors; do
  mkdir -p "$checkout/e2e/$suite"
  touch "$checkout/e2e/$suite/a_$suite.rs"
done
touch "$checkout/e2e/tests/b_tests.rs"
cp "$repo/e2e/run.sh" "$checkout/e2e/"
export FAKE_LOG=$work/log
cat > "$checkout/scripts/test-linux.sh" <<'FAKE'
#!/usr/bin/env bash
echo "linux $*" >> "$FAKE_LOG"
[[ -z ${FAKE_FAILS:-} || $* != *"$FAKE_FAILS"* ]]
FAKE
cat > "$work/bin/docker" <<'FAKE'
#!/usr/bin/env bash
echo "docker $*" >> "$FAKE_LOG"
[[ -z ${FAKE_NO_SERVICE:-} || $* != *" up "* ]]
FAKE
chmod +x "$checkout/scripts/test-linux.sh" "$work/bin/docker"
for tool in bash basename cksum cut dirname env; do
  ln -s "$(command -v "$tool")" "$work/bin/$tool"
  ln -s "$(command -v "$tool")" "$work/none/$tool"
done

# Runs the script with the given arguments; sets $code, $err and $log.
run() {
  : > "$FAKE_LOG"
  err=$(PATH=${BIN:-$work/bin} "$checkout/e2e/run.sh" "$@" 2>&1 >/dev/null)
  code=$?
  log=$(<"$FAKE_LOG")
}

run
[[ $code -eq 0 && $err == *"every suite passes"* ]] || fail "the suites do not pass: exit $code, $err"
[[ $(grep -c '^linux ' "$FAKE_LOG") -eq 5 ]] || fail "not every suite runs: $log"
[[ $log == *"--test a_tests --test b_tests"* ]] || fail "a test of the suite is missing: $log"
[[ ${log##*$'\n'} == *" down --volumes" ]] || fail "the services stay: $log"

run --suite lifecycle --target linux-x64
[[ $code -eq 0 && $log == *"linux --target linux-x64 -- cargo test -p rt-e2e"* ]] || fail "the target is not given: $log"
[[ $log != *" up "* && $log != *"--network"* ]] || fail "a suite without services starts some: $log"

run --suite examples
[[ $log == *" up --detach --wait postgres mailpit"* ]] || fail "the services do not start: $log"
name=rt-e2e-$(printf '%s' "$checkout" | cksum | cut -d' ' -f1)
[[ $log == *"linux --network ${name}_default -- cargo"* ]] || fail "the tests are not in the network: $log"

FAKE_FAILS=a_cli run --suite cli --suite editors
[[ $code -eq 1 && $err == *"e2e: failed: cli"* ]] || fail "a failed suite is not told: exit $code, $err"
[[ $log == *"a_editors"* ]] || fail "a failed suite stops the others: $log"

FAKE_NO_SERVICE=1 run --suite examples
[[ $code -eq 2 && $err == *"a service of the suite examples did not start"* ]] || fail "a dead service: exit $code, $err"
[[ $log == *" logs postgres mailpit"* && $log != *"linux "* ]] || fail "the logs of the services are not shown: $log"

run --suite other
[[ $code -eq 2 && $err == *"unknown suite other"* ]] || fail "an unknown suite: exit $code, $err"
run --all
[[ $code -eq 2 && $err == *"unknown option --all"* ]] || fail "an unknown option: exit $code, $err"
run --suite
[[ $code -eq 2 && $err == *"no value"* ]] || fail "an option without a value: exit $code, $err"
rm "$checkout/e2e/cli/a_cli.rs"
run --suite cli
[[ $code -eq 2 && $err == *"has no tests in e2e/cli"* ]] || fail "an empty suite: exit $code, $err"
BIN=$work/none run --suite editors
[[ $code -eq 2 && $err == *"docker is not installed"* ]] || fail "missing docker: exit $code, $err"

if [[ $failures -gt 0 ]]; then
  exit 1
fi
echo "e2e_run_test: OK"
