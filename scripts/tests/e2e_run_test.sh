#!/usr/bin/env bash
# Tests of e2e/run.sh (contract api-e2e.md) with a fake `docker` and a fake scripts/test-linux.sh that record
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
mkdir -p "$checkout/e2e"
# A test of the package: its name, its file, and what else its table says.
declare_test() {
  printf '\n[[test]]\nname = "%s"\npath = "%s"\n%s' "$1" "$2" "${3:+$3$'\n'}" >> "$checkout/e2e/Cargo.toml"
}
printf '[package]\nname = "rt-e2e"\n\n[lib]\npath = "src/lib.rs"\n' > "$checkout/e2e/Cargo.toml"
for suite in cli examples tests security editors; do
  declare_test "a_$suite" "$suite/a_$suite.rs"
done
declare_test b_tests tests/b_file.rs
declare_test c_tests tests/c_tests.rs 'required-features = ["services"]'
cp "$repo/e2e/run.sh" "$checkout/e2e/"
export FAKE_LOG=$work/log
for servers in databases services; do
  cat > "$checkout/scripts/test-$servers.sh" <<FAKE
#!/usr/bin/env bash
echo "$servers \$*" >> "\$FAKE_LOG"
[[ \${FAKE_FAILS:-} != $servers ]]
FAKE
done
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
chmod +x "$checkout"/scripts/*.sh "$work/bin/docker"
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
[[ $log != *"c_tests"* ]] || fail "a test runs without the servers that it needs: $log"

run --suite lifecycle --target linux-x64
[[ $code -eq 0 && $log == *"linux --target linux-x64 -- cargo test -p rt-e2e"* ]] || fail "the target is not given: $log"
[[ $log == *"databases --target linux-x64"*"services --target linux-x64"* ]] || fail "the tests with servers do not run: $log"
FAKE_FAILS=databases run --suite lifecycle
[[ $code -eq 1 && $err == *"e2e: failed: lifecycle"* ]] || fail "a failed test with servers is not told: exit $code, $err"
[[ $log == *$'\n'"services "* ]] || fail "a failed test with servers stops the others: $log"
run --suite cli
[[ $log != *"databases"* && $log != *"services"* ]] || fail "a suite runs the tests of another: $log"

FAKE_FAILS=a_cli run --suite cli --suite editors
[[ $code -eq 1 && $err == *"e2e: failed: cli"* ]] || fail "a failed suite is not told: exit $code, $err"
[[ $log == *"a_editors"* ]] || fail "a failed suite stops the others: $log"

# The scripts with servers.
cp "$repo/scripts/test-databases.sh" "$repo/scripts/test-services.sh" "$checkout/scripts/"
for servers in databases services; do
  : > "$FAKE_LOG"
  err=$(FAKE_NO_SERVICE=1 PATH=$work/bin "$checkout/scripts/test-$servers.sh" 2>&1 >/dev/null)
  code=$?
  log=$(<"$FAKE_LOG")
  [[ $code -eq 2 && $err == *"a server did not start"* ]] || fail "a dead server of $servers: exit $code, $err"
  [[ $log == *" logs"*" down --volumes" && $log != *"linux "* ]] || fail "no log of a dead server: $log"
done

run --suite other
[[ $code -eq 2 && $err == *"unknown suite other"* ]] || fail "an unknown suite: exit $code, $err"
run --all
[[ $code -eq 2 && $err == *"unknown option --all"* ]] || fail "an unknown option: exit $code, $err"
run --suite
[[ $code -eq 2 && $err == *"no value"* ]] || fail "an option without a value: exit $code, $err"
printf '[package]\nname = "rt-e2e"\n' > "$checkout/e2e/Cargo.toml"
declare_test a_editors editors/a_editors.rs
run --suite cli
[[ $code -eq 2 && $err == *"has no tests in e2e/cli"* ]] || fail "an empty suite: exit $code, $err"
BIN=$work/none run --suite editors
[[ $code -eq 2 && $err == *"docker is not installed"* ]] || fail "missing docker: exit $code, $err"

if [[ $failures -gt 0 ]]; then
  exit 1
fi
echo "e2e_run_test: OK"
