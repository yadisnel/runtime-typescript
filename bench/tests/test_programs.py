"""Tests of the slow clients, against a real server, and of how the programs are built, with tools that do nothing."""

import json
import os
import pathlib
import re
import socket
import sys
import tarfile
import tempfile
import threading
import unittest
import zipfile
from unittest import mock

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "lib"))

import loads  # noqa: E402
import prepare  # noqa: E402
import special  # noqa: E402
import tools  # noqa: E402

TOOL = '#!/bin/sh\necho "$0 $*" >> "$BENCH_CALLS"\necho "{answer}"\n'


def write(file: pathlib.Path, text: str, *, mode: int = 0o755) -> pathlib.Path:
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_text(text, encoding="utf-8")
    file.chmod(mode)
    return file


class SlowClients(unittest.TestCase):
    def setUp(self):
        self.listener = socket.create_server(("127.0.0.1", 0), backlog=64)
        self.addCleanup(self.listener.close)
        self.port = self.listener.getsockname()[1]
        self.taken: list[socket.socket] = []

    def accept(self, count: int, *, drops: int) -> None:
        for place in range(count):
            client, _ = self.listener.accept()
            if place < drops:
                client.close()
            else:
                self.taken.append(client)

    def measure(self, *, drops: int) -> dict[str, float]:
        server = threading.Thread(target=self.accept, args=(8,), kwargs={"drops": drops})
        server.start()
        try:
            with mock.patch.object(special, "resident", side_effect=[1000, 9000]):
                return special.slow_clients(1, self.port, count=8, seconds=1)
        finally:
            server.join()
            for client in self.taken:
                client.close()

    def test_the_memory_is_shared_out_among_the_requests(self):
        self.assertEqual(self.measure(drops=0), {"bytes for each request": 1000.0})

    def test_a_server_that_drops_them_is_not_measured(self):
        with self.assertRaisesRegex(loads.FailedLoad, "the server drops"):
            self.measure(drops=2)

    def test_a_process_that_may_not_open_so_many_files_says_so(self):
        with mock.patch.object(special.resource, "getrlimit", return_value=(10, 50)):
            with self.assertRaisesRegex(loads.FailedLoad, "50 files"):
                special.slow_clients(1, self.port, count=8)

    def test_the_memory_is_the_one_of_the_whole_family(self):
        with tempfile.TemporaryDirectory() as name:
            folder = pathlib.Path(name)
            for pid, children in ((1, "2 3 "), (2, ""), (3, "4 "), (4, "")):
                write(folder / f"{pid}/task/{pid}/children", children)
                write(folder / f"{pid}/status", f"Name: a\nVmRSS:\t {pid} kB\n")
            self.assertEqual(special.family(1, folder), [1, 2, 3, 4])
            self.assertEqual(special.resident(1, folder), 10 * 1024)


class Programs(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = pathlib.Path(folder.name)
        self.calls = self.root / "calls"
        variables = {"BENCH_CALLS": str(self.calls), "PATH": f"{self.root / 'path'}:{os.environ['PATH']}"}
        patch = mock.patch.dict(os.environ, variables)
        patch.start()
        self.addCleanup(patch.stop)

    def pin(self, file: pathlib.Path) -> None:
        write(self.root / "scripts/fetch-pinned.sh", f'#!/bin/sh\necho "{file}"\n')

    def test_oha_is_a_file(self):
        self.pin(write(self.root / "oha", TOOL.format(answer="oha 1.17.0"), mode=0o644))
        made = prepare.make(self.root, ["oha"])
        self.assertEqual(made, {"oha": {"command": [str(self.root / "oha")], "version": "oha 1.17.0"}})
        self.assertEqual(json.loads((self.root / "target/bench/targets.json").read_text(encoding="utf-8")), made)

    def test_node_installs_what_its_lock_file_says(self):
        write(self.root / "node-v24/bin/node", TOOL.format(answer="v24"))
        archive = self.root / "pinned/node.tar.xz"
        archive.parent.mkdir()
        with tarfile.open(archive, "w:xz") as files:
            files.add(self.root / "node-v24", "node-v24")
        self.pin(archive)
        write(self.root / "bench/apps/node/server.mjs", "")
        made = prepare.make(self.root, ["node"])["node"]
        self.assertEqual(made["version"], "Node v24")
        self.assertEqual(made["command"][1], str(self.root / "target/bench/node/server.mjs"))
        self.assertIn("npm-cli.js ci --ignore-scripts", self.calls.read_text(encoding="utf-8"))
        self.assertEqual(prepare.make(self.root, ["node"])["node"], made)

    def test_bun_comes_in_a_zip(self):
        archive = self.root / "pinned/bun.zip"
        archive.parent.mkdir()
        with zipfile.ZipFile(archive, "w") as files:
            files.writestr("bun-linux/", "")
            files.writestr("bun-linux/bun", TOOL.format(answer="1.5.0"))
        self.pin(archive)
        made = prepare.make(self.root, ["bun"])["bun"]
        self.assertEqual((made["command"][0], made["version"]), (str(archive.parent / "bun-linux/bun"), "Bun 1.5.0"))

    def test_a_crate_is_built_with_its_lock_file(self):
        write(self.root / "path/cargo", TOOL.format(answer="bench-axum v0.1.0\naxum v0.8.9\ntokio v1"))
        made = prepare.make(self.root, ["axum"])["axum"]
        self.assertEqual(made["version"], "axum v0.8.9")
        self.assertEqual(made["command"], [str(self.root / "target/bench/axum/release/bench-axum")])
        self.assertIn("build --release --locked", self.calls.read_text(encoding="utf-8"))

    def test_a_project_is_built_in_a_copy(self):
        write(self.root / "target/tmp/toolchain/bin/rt", TOOL.format(answer="rt 0.1.0"))
        write(self.root / "examples/techempower/rt.toml", "")
        write(self.root / "target/bench/techempower/old", "")
        made = prepare.make(self.root, ["rt"])["rt"]
        copy = self.root / "target/bench/techempower"
        self.assertEqual(made, {"command": [str(copy / "dist/techempower")], "version": "rt 0.1.0"})
        self.assertEqual([file.name for file in copy.iterdir()], ["rt.toml"])

    def test_the_program_of_the_profiles_lets_them_be_taken(self):
        write(self.root / "target/tmp/toolchain/bin/rt", TOOL.format(answer="rt 0.1.0"))
        own = write(self.root / "examples/techempower/rt.toml", "[server]\nport = 8080\n")
        prepare.make(self.root, ["rt profiled"])
        built = (self.root / "target/bench/techempower/rt.toml").read_text(encoding="utf-8")
        self.assertEqual(built, "[server]\nport = 8080\n\n[observability]\nprofiling = true\n")
        self.assertEqual(own.read_text(encoding="utf-8"), "[server]\nport = 8080\n")

    def test_the_servers_with_a_limit_get_the_files_that_they_need(self):
        write(self.root / "target/tmp/toolchain/bin/rt", TOOL.format(answer="rt 0.1.0"))
        write(self.root / "bench/apps/limits/rt.toml", "")
        write(self.root / "examples/fullstack/rt.toml", "")
        with mock.patch.object(prepare, "LARGE", 10):
            made = prepare.make(self.root, ["limits", "fullstack server"])
        built = self.root / "target/bench"
        self.assertEqual((built / "large").read_bytes(), bytes(10))
        self.assertEqual(
            made["limits"]["command"],
            ["env", f"PICTURES={built / 'pictures'}", "env", f"LARGE={built / 'large'}", f"{built}/limits/dist/limits"],
        )
        drawn = (built / "pictures/picture").read_bytes()
        self.assertTrue(drawn.startswith(b"\x89PNG") and drawn.endswith(b"IEND\xaeB`\x82"))
        database = f"DATABASE={built / 'fullstack/bench.db'}"
        self.assertEqual(made["fullstack server"]["command"], ["env", database, f"{built}/fullstack/dist/fullstack"])

    def test_a_program_is_built_for_release_and_as_in_its_development(self):
        rt = write(self.root / "target/tmp/toolchain/bin/rt", TOOL.format(answer="rt 0.1.0"))
        write(self.root / "examples/techempower/rt.toml", "")
        made = prepare.make(self.root, ["rt", "rt development", "rt command"])
        built = self.root / "target/bench"
        self.assertEqual(made["rt development"]["command"], [f"{built}/development/techempower/dist/techempower"])
        self.assertEqual(made["rt command"]["command"], [str(rt), "--version"])
        calls = self.calls.read_text(encoding="utf-8")
        self.assertIn(f"{rt} build --release -C {built}/techempower\n", calls)
        self.assertIn(f"{rt} build -C {built}/development/techempower\n", calls)

    def test_the_program_of_the_languages_is_built_with_one_more_each_time(self):
        build = 'mkdir -p dist; grep "^locales =" rt.toml > dist/locales'
        builds = f'#!/bin/sh\nif [ "$1" = build ]; then {build}; fi\necho "rt 0.1.0"\n'
        write(self.root / "target/tmp/toolchain/bin/rt", builds)
        write(self.root / "bench/apps/locales/rt.toml", '[package]\nname = "locales"\n\n[i18n]\nlocales = ["en"]\n')
        made = prepare.make(self.root, ["locales"])["locales"]
        folder = self.root / "target/bench/locales/built"
        self.assertEqual(made, {"command": [str(folder)], "version": "rt 0.1.0"})
        self.assertEqual({file.name for file in folder.iterdir()}, {special.ALONE, *special.LANGUAGES})
        self.assertEqual((folder / special.ALONE).read_text(encoding="utf-8"), 'locales = ["en"]\n')
        self.assertEqual((folder / "es").read_text(encoding="utf-8"), 'locales = ["en", "es"]\n')

    def test_the_project_of_the_queries_has_two_hundred_that_are_different(self):
        rt = write(self.root / "target/tmp/toolchain/bin/rt", TOOL.format(answer="rt 0.1.0"))
        write(self.root / "bench/apps/queries/src/main.ts", "")
        made = prepare.make(self.root, ["rt sql"])["rt sql"]
        project = self.root / "target/bench/queries"
        self.assertEqual(made["command"], [str(rt), "sql", "prepare", "-C", str(project)])
        text = (project / "src/queries.ts").read_text(encoding="utf-8")
        queries = re.findall(r"`([^`]+)`", text)
        self.assertEqual((len(queries), len(set(queries))), (special.QUERIES, special.QUERIES))
        self.assertEqual(text.count("export async function"), special.QUERIES)

    def test_the_projects_of_the_commands_are_made_again(self):
        rt = write(self.root / "target/tmp/toolchain/bin/rt", TOOL.format(answer="rt 0.1.0"))
        write(self.root / "target/tmp/toolchain/std/rt.toml", "")
        write(self.root / "examples/modules-200/rt.toml", "")
        write(self.root / "examples/modules-200/.rt/old", "")
        folder = self.root / "target/bench/tools"
        write(folder / "old", "")
        made = prepare.make(self.root, ["rt tools"])["rt tools"]
        self.assertEqual(made, {"command": [str(rt), str(folder)], "version": "rt 0.1.0"})
        self.assertFalse((folder / "old").exists() or (folder / "modules-200/.rt").exists())
        self.assertTrue((folder / "std/rt.toml").is_file())
        self.assertEqual(len(list((folder / "workspace/members").iterdir())), tools.MEMBERS)
        self.assertEqual(len(list((folder / "pages/src/routes/pages").iterdir())), tools.PAGES)
        tests = "".join(file.read_text(encoding="utf-8") for file in (folder / "suite/tests").iterdir())
        self.assertEqual(tests.count("\ntest("), 1_000)

    def test_a_project_in_development_has_the_route_that_is_saved(self):
        rt = write(self.root / "target/tmp/toolchain/bin/rt", TOOL.format(answer="rt 0.1.0"))
        write(self.root / "examples/modules-200/src/routes/index.tsx", "")
        made = prepare.make(self.root, ["modules-200"])["modules-200"]
        copy = self.root / "target/bench/modules-200"
        self.assertEqual(made, {"command": [str(rt), "dev", "-C", str(copy)], "version": "rt 0.1.0"})
        self.assertIn("new Response(\"0\")", (copy / special.ROUTE_FILE).read_text(encoding="utf-8"))

    def test_what_is_missing_has_its_reason(self):
        with self.assertRaisesRegex(prepare.NotReady, "m0_hello"):
            prepare.make(self.root, ["rt"])
        write(self.root / "target/tmp/toolchain/bin/rt", TOOL.format(answer=""))
        with self.assertRaisesRegex(prepare.NotReady, "no examples/fullstack"):
            prepare.make(self.root, ["fullstack"])
        write(self.root / "path/cargo", "#!/bin/sh\nexit 3\n")
        with self.assertRaisesRegex(prepare.NotReady, "ended with 3"):
            prepare.make(self.root, ["reqwest"])


if __name__ == "__main__":
    unittest.main()
