"""Tests of the whole path of `bench/run.sh`, with a small server and load generators that write known numbers."""

import contextlib
import importlib.util
import io
import json
import os
import pathlib
import socket
import sys
import tempfile
import unittest
from unittest import mock

LIB = pathlib.Path(__file__).resolve().parents[1] / "lib"
sys.path.insert(0, str(LIB))

import loads  # noqa: E402
import machine  # noqa: E402
import options  # noqa: E402
import report  # noqa: E402
import scenarios  # noqa: E402
import servers  # noqa: E402
import slowdown  # noqa: E402
import special  # noqa: E402
import tools  # noqa: E402

SPEC = importlib.util.spec_from_file_location("bench_main", LIB / "__main__.py")
bench = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(bench)

SERVER = """
import http.server, os
class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        page = b"<!DOCTYPE html><html></html>"
        hello = b"Hello, World!"
        body = {
            "/_rt/fn": b'{"functions":["abc"]}',
            "/_rt/fn/abc?i=7": b"7",
            "/_rt/img?src=picture&w=640": b"\\x89PNG",
            "/": page,
            "/still": page,
            "/holes": page + b"<template>nobody</template>",
            "/read": b"5",
            "/logged": hello,
            "/plaintext": hello,
            "/json": b'{"message":"Hello, World!"}',
        }.get(self.path, b"")
        self.send_response(200)
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
    def log_message(self, *_): pass
http.server.HTTPServer(("127.0.0.1", int(os.environ["PORT"])), Handler).serve_forever()
"""
# Serves the number that the file of a route has, as `rt dev` does after each save.
DEVELOPMENT = """
import http.server, os, pathlib, re, sys
route = pathlib.Path(sys.argv[-1]) / "src/routes/bench.ts"
class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        text = route.read_text() if self.path == "/bench" else ""
        if "lib/m006" in text:
            text = (route.parents[1] / "lib/m006.ts").read_text().partition("value")[2]
        number = re.search("[0-9]+", text)
        body = number.group().encode() if number else b"another"
        self.send_response(200)
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
    def log_message(self, *_): pass
http.server.HTTPServer(("127.0.0.1", int(os.environ["PORT"])), Handler).serve_forever()
"""
SHARED = "export interface Item006 {\n  readonly id: number;\n}\n"
STUBS = {
    "taskset": '#!/bin/sh\nshift 2\nexec "$@"\n',
    "wrk": '#!/bin/sh\necho "$@" >> "$BENCH_CALLS"\necho "Requests/sec: ${BENCH_RATE:-1000.0}"\n',
    "oha": '#!/bin/sh\necho "$@" >> "$BENCH_CALLS"\ncat "$BENCH_OHA"\n',
    "h2load": '#!/bin/sh\necho "$@" >> "$BENCH_CALLS"\necho "finished in 1s, 900.0 req/s, 1MB/s"\n'
    'echo "requests: 9 total, 9 started, 9 done, 9 succeeded, 0 failed, 0 errored, 0 timeout"\n'
    'echo "status codes: 9 2xx, 0 3xx, 0 4xx, 0 5xx"\n',
}
OHA = {
    "summary": {"requestsPerSec": 500.0},
    "latencyPercentiles": {"p50": 0.001, "p99": 0.002, "p99.9": 0.003, "p99.99": 0.004},
    "statusCodeDistribution": {"200": 5},
    "errorDistribution": {},
}


def free_port() -> int:
    with socket.socket() as own:
        own.bind(("127.0.0.1", 0))
        return own.getsockname()[1]


class Harness(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = pathlib.Path(folder.name)
        for name, text in STUBS.items():
            file = self.folder / name
            file.write_text(text, encoding="utf-8")
            file.chmod(0o755)
        (self.folder / "server.py").write_text(SERVER, encoding="utf-8")
        (self.folder / "oha.json").write_text(json.dumps(OHA), encoding="utf-8")
        (self.folder / "cpuinfo").write_text("processor : 0\nmodel name : Known CPU\n", encoding="utf-8")
        self.calls = self.folder / "calls"
        self.baselines = self.folder / "baselines"
        self.made = {}
        self.prepare([sys.executable, str(self.folder / "server.py")])
        variables = {
            "PATH": f"{self.folder}:{os.environ['PATH']}",
            "BENCH_CALLS": str(self.calls),
            "BENCH_OHA": str(self.folder / "oha.json"),
        }
        patches = [
            mock.patch.dict(os.environ, variables),
            mock.patch.object(os, "sched_getaffinity", lambda _: {0, 1, 2, 3}, create=True),
            mock.patch.object(servers, "PORT", free_port()),
            mock.patch.object(machine, "INFO", self.folder / "cpuinfo"),
            mock.patch.object(bench, "LOG", self.folder / "servers.log"),
            mock.patch.object(bench.prepare, "make", lambda _, names: {name: self.made[name] for name in names}),
            mock.patch.object(bench, "BASELINES", self.baselines),
            mock.patch.object(bench, "ROOT", self.folder),
        ]
        for patch in patches:
            patch.start()
            self.addCleanup(patch.stop)

    def prepare(self, command: list[str]) -> None:
        self.made = {name: {"command": command, "version": "1"} for name in options.TARGETS}
        self.made["oha"] = {"command": [str(self.folder / "oha")], "version": "1.17.0"}

    def run_bench(self, *given: str) -> tuple[int, str]:
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            code = bench.run([*given, "--out", str(self.folder / "results")])
        return code, out.getvalue()

    def result(self) -> dict:
        (file,) = (self.folder / "results").glob("*.json")
        return json.loads(file.read_text(encoding="utf-8"))

    def test_a_run_writes_its_numbers_and_the_machine(self):
        code, out = self.run_bench("json", "--rounds", "2", "--targets", "rt,node", "--cores", "1")
        self.assertEqual(code, 0, out)
        result = self.result()
        self.assertEqual(result["targets"]["node"]["metrics"]["json requests_per_second"]["rounds"], [1000.0, 1000.0])
        self.assertEqual((result["machine"]["cpu"], result["machine"]["cores"]), ("Known CPU", 4))
        self.assertEqual((result["machine"]["server_cores"], result["machine"]["client_cores"]), (1, 3))
        self.assertIn("| json requests_per_second | 1,000 ± 0.0 % | 1,000 ± 0.0 % |", out)
        # A warm-up and a measure for each round of each application.
        self.assertEqual(len(self.calls.read_text(encoding="utf-8").splitlines()), 8)

    def test_the_plaintext_goes_in_groups_of_sixteen(self):
        self.assertEqual(self.run_bench("plaintext", "--rounds", "1", "--targets", "rt")[0], 0)
        calls = self.calls.read_text(encoding="utf-8").splitlines()
        self.assertTrue(all("pipeline.lua" in call and call.endswith("-- 16") for call in calls), calls)
        self.assertIn("-c 16384", calls[-1])

    def test_the_latency_is_at_two_parts_of_the_maximum(self):
        self.assertEqual(self.run_bench("latency", "--rounds", "1", "--targets", "rt")[0], 0)
        metrics = self.result()["targets"]["rt"]["metrics"]
        self.assertEqual(metrics["json at 80 % p99.9_ms"]["mean"], 3.0)
        calls = self.calls.read_text(encoding="utf-8")
        self.assertIn("-q 500 --latency-correction", calls)
        self.assertIn("-q 800 --latency-correction", calls)

    def test_an_application_that_does_not_start_says_why_and_the_others_go_on(self):
        self.made["bun"] = {"command": ["false"], "version": "1"}
        code, out = self.run_bench("startup", "--targets", "bun,rt")
        self.assertEqual(code, 0, out)
        targets = self.result()["targets"]
        self.assertIn("before its first answer", targets["bun"]["reason"])
        self.assertEqual(len(targets["rt"]["metrics"]["startup_ms"]["rounds"]), 3)

    def test_an_application_with_another_answer_is_not_measured(self):
        server = self.folder / "server.py"
        server.write_text(SERVER.replace("Hello, World!", "Hello"), encoding="utf-8")
        code, out = self.run_bench("json", "--targets", "rt")
        self.assertEqual(code, 0, out)
        self.assertIn("/json answers", self.result()["targets"]["rt"]["reason"])
        self.assertFalse(self.calls.exists())

    def test_the_database_scenario_asks_for_its_address(self):
        with mock.patch.dict(os.environ):
            os.environ.pop("DATABASE_URL", None)
            code, out = self.run_bench("db")
        self.assertEqual(code, 2)
        self.assertIn("DATABASE_URL", out)

    def test_the_reference_compares_with_the_baseline_of_its_machine(self):
        self.starts_alike()
        code, out = self.run_bench("reference")
        self.assertEqual(code, 1)
        self.assertIn("no baseline", out)
        baseline = self.result()
        self.baselines.mkdir()
        file = self.baselines / f"{baseline['machine']['arch']}.json"
        metrics = baseline["targets"]["rt"]["metrics"]
        file.write_text(json.dumps(baseline), encoding="utf-8")
        self.assertEqual(self.run_bench("reference")[0], 0)
        metrics["json requests_per_second"]["mean"] = 1200.0
        file.write_text(json.dumps(baseline), encoding="utf-8")
        code, out = self.run_bench("reference")
        self.assertEqual(code, 1)
        self.assertIn("16.7 % worse", out)
        baseline["machine"]["cpu"] = "Another CPU"
        file.write_text(json.dumps(baseline), encoding="utf-8")
        self.assertIn("another machine", self.run_bench("reference")[1])

    def test_the_baseline_is_of_as_many_cores(self):
        self.with_baseline()
        code, out = self.run_bench("reference", "--cores", "1")
        self.assertEqual(code, 1)
        self.assertIn("another machine: its server cores is 2", out)

    def test_the_reference_needs_three_rounds(self):
        with self.assertRaises(SystemExit) as ended, contextlib.redirect_stderr(io.StringIO()) as out:
            bench.run(["reference", "--keep", "--rounds", "2"])
        self.assertEqual(ended.exception.code, 2)
        self.assertIn("at least 3 rounds", out.getvalue())

    def test_a_quick_look_does_not_go_to_the_table(self):
        self.assertEqual(self.run_bench("json", "--rounds", "2", "--targets", "rt")[0], 0)
        self.assertEqual(report.newest(self.folder / "results"), [])
        self.assertEqual(self.run_bench("json", "--targets", "rt")[0], 0)
        self.assertEqual([result["scenario"] for result in report.newest(self.folder / "results")], ["json"])

    def test_a_machine_that_is_too_hot_says_so(self):
        with mock.patch.object(machine, "throttles", side_effect=range(100)):
            with contextlib.redirect_stderr(io.StringIO()) as out:
                self.assertEqual(bench.ran(["json", "--targets", "rt"]), 2)
        self.assertIn("heat slows the cores down", out.getvalue())

    def with_baseline(self) -> None:
        """Makes the numbers of the load generators the baseline, with one time to start for every round."""
        self.starts_alike()
        self.assertEqual(self.run_bench("reference")[0], 1)
        baseline = self.result()
        self.baselines.mkdir()
        file = self.baselines / f"{baseline['machine']['arch']}.json"
        file.write_text(json.dumps(baseline), encoding="utf-8")

    def starts_alike(self) -> None:
        """Gives every start the same time, which that of a small server in Python does not have."""
        measure = scenarios.round_of
        start = mock.patch.object(scenarios, "round_of", lambda scenario, client, _: measure(scenario, client, 40.0))
        start.start()
        self.addCleanup(start.stop)

    def test_a_result_becomes_the_baseline(self):
        self.starts_alike()
        code, out = self.run_bench("reference", "--keep")
        self.assertEqual(code, 0, out)
        self.assertEqual([file.stem for file in self.baselines.iterdir()], [self.result()["machine"]["arch"]])
        self.assertEqual(self.run_bench("reference")[0], 0)

    def test_a_program_that_fails_is_no_baseline(self):
        self.prepare(["false"])
        code, out = self.run_bench("reference", "--keep")
        self.assertEqual(code, 1)
        self.assertIn("before its first answer", out)
        self.assertFalse(self.baselines.exists())

    def test_the_proof_of_the_gate_needs_the_slower_server_to_be_found(self):
        self.starts_alike()

        @contextlib.contextmanager
        def slowed(_: int, percent: int):
            with mock.patch.dict(os.environ, {"BENCH_RATE": str(1000.0 - 10 * percent)}):
                yield

        with mock.patch.object(slowdown, "slowed", slowed):
            code, out = self.run_bench("reference", "--prove")
        self.assertEqual(code, 0, out)
        with mock.patch.object(slowdown, "turns"):
            code, out = self.run_bench("reference", "--prove")
        self.assertEqual(code, 1)
        self.assertIn("the gate does not find a server that stands still 15 % of the time", out)
        self.assertFalse(self.baselines.exists() or (self.folder / "results").exists())

    def test_a_smoke_run_gives_each_load_a_second_and_writes_no_result(self):
        for scenario in ("plaintext", "json", "latency", "startup", "reference"):
            code, out = self.run_bench(scenario, "--smoke", "--targets", "rt,node")
            self.assertEqual((code, out), (0, f"bench: {scenario} works\n"))
        for call in self.calls.read_text(encoding="utf-8").splitlines():
            self.assertTrue("-d 1s" in call or "-z 1s" in call, call)
        self.assertFalse((self.folder / "results").exists())

    def test_a_smoke_run_fails_with_a_program_that_does(self):
        self.made["bun"] = {"command": ["false"], "version": "1"}
        code, out = self.run_bench("json", "--smoke")
        self.assertEqual(code, 1)
        self.assertIn("bench: bun: it ended with 1 before its first answer", out)

    def test_a_program_of_rt_has_started_when_it_says_so(self):
        for scenario, wanted in (("startup", ["/_rt/health", "/plaintext"]), ("json", ["/plaintext", "/plaintext"])):
            with mock.patch.object(servers, "wait", side_effect=servers.wait) as wait:
                self.assertEqual(self.run_bench(scenario, "--rounds", "1", "--targets", "rt,node")[0], 0)
            self.assertEqual([call.args[1] for call in wait.call_args_list], wanted)

    def test_the_gate_passes_the_same_build_three_times_and_finds_one_that_is_slower(self):
        self.with_baseline()
        for rate in ("1000.0", "985.0", "1015.0"):
            with mock.patch.dict(os.environ, {"BENCH_RATE": rate}):
                code, out = self.run_bench("reference")
            self.assertEqual(code, 0, out)
        with mock.patch.dict(os.environ, {"BENCH_RATE": "850.0"}):
            code, out = self.run_bench("reference")
        self.assertEqual(code, 1)
        for load in ("plaintext", "json"):
            self.assertIn(f"bench: {load} requests_per_second: 850.000 against 1000.000, 15.0 % worse", out)

    def test_the_gate_finds_a_latency_that_is_worse(self):
        self.with_baseline()
        slower = OHA | {"latencyPercentiles": OHA["latencyPercentiles"] | {"p99": 0.0023}}
        (self.folder / "oha.json").write_text(json.dumps(slower), encoding="utf-8")
        code, out = self.run_bench("reference")
        self.assertEqual(code, 1)
        self.assertIn("bench: json at 50 % p99_ms: 2.300 against 2.000, 15.0 % worse", out)

    def test_the_server_that_is_slowed_is_the_one_measured(self):
        with mock.patch.object(slowdown, "turns") as turns:
            self.assertEqual(self.run_bench("reference", "--slowed", "15")[0], 1)
        self.assertEqual([call.args[1] for call in turns.call_args_list], [0.15] * 3)
        (file,) = (self.folder / "results").glob("*-reference-slowed-*.json")
        self.assertEqual(json.loads(file.read_text(encoding="utf-8"))["slowed"], 15)
        self.assertEqual(report.newest(self.folder / "results"), [])

    def test_the_reference_takes_less_than_ten_minutes(self):
        scenario = scenarios.ALL["reference"]
        loaded = sum(scenarios.WARM_UP_SECONDS + load.seconds for load in scenario.loads.values())
        rounds = options.read(["reference"]).rounds
        self.assertLess(rounds * (loaded + len(scenario.rates) * scenario.rate_seconds), 600)

    def test_the_gate_fails_when_the_program_does_not_answer(self):
        self.assertEqual(self.run_bench("reference")[0], 1)
        baseline = self.result()
        self.baselines.mkdir()
        (self.baselines / f"{baseline['machine']['arch']}.json").write_text(json.dumps(baseline), encoding="utf-8")
        self.prepare(["false"])
        code, out = self.run_bench("reference")
        self.assertEqual(code, 1)
        self.assertIn("before its first answer", out)

    def test_the_clients_ask_the_same_upstream(self):
        code = "import os; print(float(os.environ['SECONDS']) if '/json' in os.environ['UPSTREAM'] else 0)"
        self.made["rt client"] = {"command": [sys.executable, "-c", code], "version": "1"}
        self.made["reqwest"] = {"command": ["sh", "-c", "echo broken >&2; exit 3"], "version": "1"}
        self.assertEqual(self.run_bench("client", "--rounds", "1")[0], 0)
        targets = self.result()["targets"]
        self.assertEqual(targets["rt client"]["metrics"]["requests_per_second"]["mean"], 15.0)
        self.assertEqual(targets["reqwest"]["reason"], "the client ended with 3: broken")

    def metrics_of(self, scenario: str, program: str, command: list[str] | None = None) -> dict[str, float]:
        """The numbers of a round of `scenario`, whose program is `command` or the small server."""
        own = command or [sys.executable, str(self.folder / "server.py")]
        self.made[program] = {"command": own, "version": "1"}
        code, out = self.run_bench(scenario, "--rounds", "1")
        self.assertEqual(code, 0, out)
        found = self.result()["targets"][program]
        self.assertNotIn("reason", found)
        return {name: numbers["mean"] for name, numbers in found["metrics"].items()}

    def test_a_line_of_the_log_is_measured_next_to_the_same_answer_without_it(self):
        metrics = self.metrics_of("log", "limits")
        self.assertEqual(set(metrics), {"plaintext requests_per_second", "logged requests_per_second"})
        self.assertFalse((self.folder / "servers.log").exists(), "the lines of the server are kept")

    def test_a_page_has_its_latency_at_half_of_its_own_maximum(self):
        pages = ("still", "limits", "still"), ("image", "limits", "image"), ("shell", "fullstack server", "home")
        for scenario, program, load in pages:
            self.assertEqual(self.metrics_of(scenario, program)[f"{load} at 50 % p99_ms"], 2.0)
            (self.folder / "results" / next(iter(os.listdir(self.folder / "results")))).unlink()
        self.assertIn("-q 500 --latency-correction", self.calls.read_text(encoding="utf-8"))

    def test_a_query_is_measured_next_to_a_route(self):
        metrics = self.metrics_of("query", "limits")
        self.assertEqual(metrics, {"route p50_ms": 1.0, "query p50_ms": 1.0, "added_ms": 0.0})
        self.assertIn("/_rt/fn/abc?i=7", self.calls.read_text(encoding="utf-8"))

    def test_a_server_without_functions_measures_no_query(self):
        text = SERVER.replace("send_response(200)", "send_response(403 if self.path == '/_rt/fn' else 200)")
        (self.folder / "server.py").write_text(text, encoding="utf-8")
        self.made["limits"] = {"command": [sys.executable, str(self.folder / "server.py")], "version": "1"}
        self.assertEqual(self.run_bench("query", "--rounds", "1")[0], 0)
        self.assertIn("which function it has: HTTP Error 403", self.result()["targets"]["limits"]["reason"])

    def test_a_page_with_holes_is_measured_until_its_first_byte(self):
        waits = OHA | {"latencyPercentiles": {name: 0.101 for name in OHA["latencyPercentiles"]}}
        waits["firstBytePercentiles"] = OHA["latencyPercentiles"]
        (self.folder / "oha.json").write_text(json.dumps(waits), encoding="utf-8")
        metrics = self.metrics_of("holes", "limits")
        self.assertEqual((metrics["first byte p99_ms"], metrics["whole p50_ms"]), (2.0, 101.0))

    def test_a_page_that_does_not_wait_for_its_holes_is_not_measured(self):
        self.made["limits"] = {"command": [sys.executable, str(self.folder / "server.py")], "version": "1"}
        self.assertEqual(self.run_bench("holes", "--rounds", "1")[0], 0)
        self.assertIn("before its holes", self.result()["targets"]["limits"]["reason"])

    def test_the_requests_of_http2_come_with_a_client_that_abuses_it_and_without_one(self):
        with mock.patch.object(scenarios.Client, "flood", return_value=7) as flood:
            metrics = self.metrics_of("floods", "limits")
        self.assertEqual(metrics, {"alone requests_per_second": 900.0, "flooded requests_per_second": 900.0})
        self.assertEqual(flood.call_count, 2)
        self.assertIn("-c 256 -m 16 -D 15", self.calls.read_text(encoding="utf-8"))

    def test_a_server_that_ends_no_abuse_is_not_measured(self):
        self.made["limits"] = {"command": [sys.executable, str(self.folder / "server.py")], "version": "1"}
        with mock.patch.object(scenarios.Client, "flood", return_value=0):
            self.assertEqual(self.run_bench("floods", "--rounds", "1")[0], 0)
        self.assertIn("ended no connection", self.result()["targets"]["limits"]["reason"])

    def test_the_second_visit_gives_the_score_of_a_page(self):
        visit = self.folder / "visit"
        visit.write_text('#!/bin/sh\necho "$@" >> "$BENCH_CALLS"\necho \'{"score":99}\'\n', encoding="utf-8")
        visit.chmod(0o755)
        self.made["lighthouse"] = {"command": [str(visit), "--speed"], "version": "1"}
        self.assertEqual(self.metrics_of("grade", "fullstack server"), {"score": 99.0})
        self.assertEqual(self.calls.read_text(encoding="utf-8").count("--speed http://127.0.0.1:"), 2)

    def test_the_short_requests_go_while_the_server_reads(self):
        slow = f"#!/bin/sh\nsleep 0.5\ncat {self.folder / 'oha.json'}\n"
        (self.folder / "oha").write_text(slow, encoding="utf-8")
        metrics = self.metrics_of("reads", "limits")
        self.assertEqual(metrics["p99_ms"], 2.0)
        self.assertGreater(metrics["reads"], 0)

    def test_a_server_that_does_not_read_is_not_measured(self):
        text = SERVER.replace("send_response(200)", "send_response(500 if self.path == '/read' else 200)")
        (self.folder / "server.py").write_text(text, encoding="utf-8")
        self.made["limits"] = {"command": [sys.executable, str(self.folder / "server.py")], "version": "1"}
        self.assertEqual(self.run_bench("reads", "--rounds", "1")[0], 0)
        self.assertIn("does not read its file: HTTP Error 500", self.result()["targets"]["limits"]["reason"])

    def test_the_clients_of_the_sockets_say_how_long_a_message_takes(self):
        clients = "import os; print('ready'); print(4.5 if os.environ['SERVER'].endswith('/socket') else 0)"
        self.made["sockets"] = {"command": [sys.executable, "-c", clients], "version": "1"}
        with mock.patch.object(special, "resident", side_effect=[1_000, 20_001_000]):
            metrics = self.metrics_of("sockets", "limits")
        self.assertEqual(metrics, {"bytes for each socket": 2000.0, "publish_ms": 4.5})

    def test_clients_that_fail_measure_no_socket(self):
        with mock.patch.object(special, "resident", return_value=0):
            for code, reason in (("print(1)", "do not open"), ("print('ready'); raise SystemExit(3)", "ended with 3")):
                with self.assertRaisesRegex(loads.FailedLoad, reason):
                    special.sockets(1, [sys.executable, "-c", code], [0], 1)

    def test_a_command_is_measured_from_its_start_to_its_end(self):
        self.assertGreaterEqual(self.metrics_of("command", "rt command", ["sleep", "0.01"])["command_ms"], 10.0)
        with self.assertRaisesRegex(loads.FailedLoad, "ended with 1"):
            special.command_ms(["false"], [0])

    def test_the_size_is_the_one_of_the_file(self):
        file = self.folder / "fullstack"
        file.write_bytes(b"a" * 2_500_000)
        self.made["fullstack"] = {"command": [str(file)], "version": "1"}
        self.assertEqual(self.run_bench("size", "--rounds", "1")[0], 0)
        self.assertEqual(self.result()["targets"]["fullstack"]["metrics"]["executable MB"]["mean"], 2.5)

    def test_a_language_takes_what_the_executable_grows(self):
        for name, size in ((special.ALONE, 1_000_000), *((language, 1_002_048) for language in special.LANGUAGES)):
            (self.folder / name).write_bytes(bytes(size))
        metrics = self.metrics_of("locales", "locales", [str(self.folder)])
        self.assertEqual(metrics, {f"{language} KiB": 2.0 for language in special.LANGUAGES})

    def test_the_resolver_says_its_own_time(self):
        self.assertEqual(self.metrics_of("resolver", "resolver", ["echo", "12.5"]), {"resolve_ms": 12.5})
        with self.assertRaisesRegex(loads.FailedLoad, "ended with 1"):
            special.resolve_ms(["false"], [0])

    def test_a_client_has_the_answers_of_all_its_cores(self):
        with mock.patch.object(special.machine, "text_of", return_value="0"), mock.patch.object(
            special.subprocess, "run", return_value=mock.Mock(returncode=0, stdout="1500.5\n499.5\n")
        ):
            self.assertEqual(special.client_rate(["client"], [0, 1], "address"), {"requests_per_second": 2000.0})

    def commands(self, answers: str) -> list[str]:
        """A false rt that answers as `answers`, a `case` of the shell on its command, and the projects."""
        rt = self.folder / "rt"
        rt.write_text(f'#!/bin/sh\necho "$3 $(ls -A "$2")" >> {self.folder}/asked\ncase "$3" in {answers} esac\n')
        rt.chmod(0o755)
        for _, project, *_ in tools.COMMANDS:
            (self.folder / project / tools.KEPT).mkdir(parents=True)
        return [str(rt), str(self.folder)]

    ANSWERS = (
        "lint) echo nothing found;; check) echo no errors;; test) echo 1000 passed, 0 failed in 1.25 s;; "
        "build) sleep 0.01;; doc) echo documentation of 3 modules;;"
    )

    def test_each_command_of_rt_is_measured_in_its_project(self):
        metrics = self.metrics_of("tools", "rt tools", self.commands(self.ANSWERS))
        self.assertEqual(list(metrics), [metric for metric, *_ in tools.COMMANDS])
        self.assertEqual(metrics["suite_ms"], 1250.0)
        self.assertGreaterEqual(metrics["pages_ms"], 10.0)
        asked = (self.folder / "asked").read_text(encoding="utf-8").splitlines()
        # What rt keeps is there for the commands that use it, and not for those that start from nothing.
        self.assertIn("lint .rt", asked)
        self.assertEqual([line for line in asked if line.startswith("doc")], ["doc "] * 3)

    def test_a_command_of_rt_that_fails_is_not_measured(self):
        for answers, reason in (("*) echo wrong; exit 3;;", "ended with 3: wrong"), ("*) echo else;;", "does not say")):
            with self.subTest(reason), self.assertRaisesRegex(loads.FailedLoad, reason):
                tools.times(*self.commands(answers)[:1], self.folder, [0], 1)
            for _, project, *_ in tools.COMMANDS:
                (self.folder / project / tools.KEPT).rmdir()

    def prepares(self, said: str) -> dict[str, float]:
        """The numbers of the scenario of the queries, with a command that says `said`."""
        project = self.folder / "queries"
        old = project / special.RECORDS / "old"
        old.parent.mkdir(parents=True, exist_ok=True)
        old.write_text("", encoding="utf-8")
        found = f"os.path.exists({str(old)!r}) and sys.exit(9)"
        text = f"import os, sys; {found}; print({said!r}, sys.argv[-1], file=sys.stderr)"
        with mock.patch.dict(os.environ, {"DATABASE_URL": "postgres://a:secret@b/c"}):
            return self.metrics_of("prepare", "rt sql", [sys.executable, "-c", text, str(project)])

    def test_the_queries_are_prepared_without_the_records_of_before(self):
        self.assertGreater(self.prepares("prepared 200 queries: 200 files changed")["prepare_ms"], 0)

    def test_the_address_of_the_database_is_in_no_result(self):
        self.prepares("prepared 200 queries: 200 files changed")
        self.assertNotIn("secret", json.dumps(self.result()))

    def test_a_project_with_fewer_queries_is_not_measured(self):
        project = self.folder / "queries"
        command = [sys.executable, "-c", "import sys; print('prepared 1 query', file=sys.stderr)", str(project)]
        with self.assertRaisesRegex(loads.FailedLoad, "did not prepare 200 queries"):
            special.prepare_ms(command, [0], "postgres://a:secret@b/c")
        command = ["sh", "-c", "echo postgres://a:secret@b/c >&2; exit 3", str(project)]
        with self.assertRaisesRegex(loads.FailedLoad, "ended with 3") as failure:
            special.prepare_ms(command, [0], "postgres://a:secret@b/c")
        self.assertNotIn("secret", str(failure.exception))

    def test_the_scenario_of_the_queries_asks_for_its_database(self):
        with mock.patch.dict(os.environ):
            os.environ.pop("DATABASE_URL", None)
            code, out = self.run_bench("prepare")
        self.assertEqual(code, 2)
        self.assertIn("DATABASE_URL", out)

    def profiles(self, status: int) -> dict:
        """The result of a round with a server that answers `status` to who asks for a profile."""
        text = SERVER.replace("send_response(200)", f"send_response({status} if 'profile' in self.path else 200)")
        said = "print(self.path, file=open(os.environ['BENCH_CALLS'], 'a')); body = b''"
        head = "        self.send_header"
        text = text.replace(head, f"        if 'profile' in self.path: {said}\n{head}", 1)
        (self.folder / "server.py").write_text(text, encoding="utf-8")
        self.made["rt profiled"] = {"command": [sys.executable, str(self.folder / "server.py")], "version": "1"}
        code, out = self.run_bench("profile", "--rounds", "1")
        self.assertEqual(code, 0, out)
        return self.result()["targets"]["rt profiled"]

    def test_the_same_load_comes_with_a_profile_and_without_one(self):
        metrics = self.profiles(200)["metrics"]
        self.assertEqual(
            {name: found["mean"] for name, found in metrics.items()},
            {"idle requests_per_second": 1000.0, "profiled requests_per_second": 1000.0},
        )
        calls = self.calls.read_text(encoding="utf-8").splitlines()
        self.assertEqual(calls.count("/_rt/debug/profile?seconds=16"), 2)
        # The warm-up and four turns.
        self.assertEqual(sum(call.endswith("/json") for call in calls), 5)

    def test_a_server_that_gives_no_profile_is_not_measured(self):
        self.assertIn("the server gives no profile: HTTP Error 501", self.profiles(501)["reason"])

    def test_the_slow_clients_are_of_the_server_that_runs(self):
        with mock.patch.object(bench.special, "slow_clients", return_value={"bytes for each request": 4096.0}) as slow:
            self.assertEqual(self.run_bench("slow-clients", "--rounds", "1", "--targets", "rt")[0], 0)
        self.assertEqual(slow.call_args.args[1], servers.PORT)

    def develops(self) -> pathlib.Path:
        project = self.folder / "modules-200"
        (project / "src/routes").mkdir(parents=True)
        special.save_route(project, 0)
        (project / "src/lib").mkdir()
        (project / special.SHARED_FILE).write_text(SHARED, encoding="utf-8")
        (self.folder / "development.py").write_text(DEVELOPMENT, encoding="utf-8")
        command = [sys.executable, str(self.folder / "development.py"), str(project)]
        self.made["modules-200"] = {"command": command, "version": "1"}
        return project

    def test_each_round_saves_the_route_and_waits_for_its_answer(self):
        project = self.develops()
        self.assertEqual(self.run_bench("dev-cycle", "--rounds", "2")[0], 0)
        metrics = self.result()["targets"]["modules-200"]["metrics"]
        self.assertEqual(set(metrics), {"save_to_answer_ms", "exported type save_to_answer_ms"})
        for found in metrics.values():
            self.assertTrue(len(found["rounds"]) == 2 and min(found["rounds"]) > 0, found)
        # Eleven saves of each file in each round, and no number twice.
        self.assertIn("value44: 44", (project / special.SHARED_FILE).read_text(encoding="utf-8"))

    def test_a_save_of_the_shared_module_changes_the_type_that_others_import(self):
        project = self.develops()
        special.save_shared(project, 7)
        special.save_shared(project, 8)
        text = (project / special.SHARED_FILE).read_text(encoding="utf-8")
        self.assertIn("export interface Item006 {\n  added8?: string;\n  readonly id: number;\n}", text)
        self.assertEqual((text.count("added"), text.count("export function shown")), (1, 1))
        self.assertIn("lib/m006", (project / special.ROUTE_FILE).read_text(encoding="utf-8"))

    def test_a_save_that_is_not_served_is_no_measure(self):
        self.develops()
        with mock.patch.object(special, "SAVE_SECONDS", 0.2), mock.patch.object(special, "save_route"):
            self.assertEqual(self.run_bench("dev-cycle", "--rounds", "1")[0], 0)
        self.assertEqual(self.result()["targets"]["modules-200"]["reason"], "the save 1 is not served in 0 s")

    def test_no_program_has_no_answer(self):
        self.assertEqual(special.answer(servers.PORT), "")

    def test_what_cannot_be_made_ends_the_run(self):
        with mock.patch.object(bench.prepare, "make", side_effect=bench.prepare.NotReady("no toolchain")):
            code, out = self.run_bench("json")
        self.assertEqual((code, out), (2, "bench: no toolchain\n"))
        self.assertIn("leaves none", self.run_bench("json", "--cores", "4")[1])

    def test_another_server_at_the_port_is_an_error(self):
        target = servers.Target("rt", (sys.executable, str(self.folder / "server.py")), "/")
        log = self.folder / "log"
        with servers.running(target, [0], log), mock.patch.object(servers, "STOP_SECONDS", 0.2):
            with self.assertRaisesRegex(servers.NoServer, "something else"), servers.running(target, [0], log):
                self.fail("a second server at the same port")

    def test_a_server_waits_for_the_one_before_to_leave_the_port(self):
        target = servers.Target("rt", (sys.executable, str(self.folder / "server.py")), "/")
        with mock.patch.object(servers, "is_taken", side_effect=[True, True, False]) as taken:
            with servers.running(target, [0], self.folder / "log"):
                self.assertEqual(taken.call_count, 3)

    def test_a_server_that_does_not_start_shows_its_last_lines(self):
        log = self.folder / "log"
        log.write_text("of another\n")
        target = servers.Target("rt", ("sh", "-c", "for n in 1 2 3 4 5 6; do echo line $n; done; exit 3"), "/")
        with self.assertRaises(servers.NoServer) as caught, servers.running(target, [0], log):
            self.fail("it has ended")
        lines = "".join(f"\n    line {number}" for number in range(2, 7))
        self.assertEqual(str(caught.exception), f"it ended with 3 before its first answer{lines}")

    def test_a_server_that_never_answers_is_stopped(self):
        target = servers.Target("rt", ("sh", "-c", "trap '' TERM; while :; do sleep 0.05; done"), "/")
        with mock.patch.object(servers, "READY_SECONDS", 0.3), mock.patch.object(servers, "STOP_SECONDS", 0.2):
            with self.assertRaisesRegex(servers.NoServer, "no answer"):
                with servers.running(target, [0], self.folder / "log"):
                    self.fail("it never answers")

    def test_a_generator_that_fails_is_no_measure(self):
        client = scenarios.Client([1], "false")
        with self.assertRaisesRegex(loads.FailedLoad, "false ended with 1"):
            client.steady(scenarios.JSON, 10, 1)

    def test_a_round_with_heat_is_measured_again(self):
        with mock.patch.object(machine, "throttles", side_effect=[0, 1, 1, 1]):
            self.assertEqual(bench.cool_round(iter([{"a": 1.0}, {"a": 2.0}]).__next__), {"a": 2.0})
        with mock.patch.object(machine, "throttles", side_effect=range(6)), self.assertRaises(bench.TooHot):
            bench.cool_round(dict)


class Slowdown(unittest.TestCase):
    def test_the_process_stands_still_its_part_of_each_turn_and_ends_running(self):
        waits, signals = [], []

        class Over:
            def wait(self, seconds: float) -> bool:
                waits.append(seconds)
                return len(waits) == 5

        with mock.patch.object(os, "kill", lambda process, given: signals.append((process, given.name))):
            slowdown.turns(7, 0.25, Over())
        self.assertEqual(signals, [(7, "SIGSTOP"), (7, "SIGCONT")] * 2)
        running, still = waits[0], waits[1]
        self.assertAlmostEqual(still / (running + still), 0.25)

    def test_a_process_that_has_ended_ends_the_turns(self):
        with mock.patch.object(os, "kill", side_effect=ProcessLookupError):
            with slowdown.slowed(7, 15):
                pass

    def test_nothing_touches_a_server_that_is_not_slowed(self):
        with mock.patch.object(slowdown, "turns") as turns, slowdown.slowed(7, 0):
            pass
        turns.assert_not_called()


class Machine(unittest.TestCase):
    def test_the_cores_are_apart(self):
        self.assertEqual(machine.split([0, 1, 2, 3], None), ([0, 1], [2, 3]))
        self.assertEqual(machine.split([0, 1, 2, 3], 3), ([0, 1, 2], [3]))
        for cpus, wanted in [([0], None), ([0, 1], 2)]:
            with self.assertRaises(machine.TooSmall):
                machine.split(cpus, wanted)

    def test_the_two_threads_of_a_core_go_together(self):
        with tempfile.TemporaryDirectory() as name:
            folder = pathlib.Path(name)
            for cpu, siblings in enumerate(("0,3", "1,4", "2,5") * 2):
                (folder / f"cpu{cpu}" / "topology").mkdir(parents=True)
                (folder / f"cpu{cpu}" / "topology" / "thread_siblings_list").write_text(f"{siblings}\n", encoding="ascii")
            every = list(range(6))
            self.assertEqual(machine.split(every, None, folder), ([0, 3], [1, 4, 2, 5]))
            self.assertEqual(machine.split(every, 4, folder), ([0, 3, 1, 4], [2, 5]))
            self.assertEqual(machine.split([0, 1, 2], 1, folder), ([0], [1, 2]), "the process has one thread of each")
            for wanted in (1, 3, 5):
                with self.assertRaises(machine.TooSmall):
                    machine.split(every, wanted, folder)
            with self.assertRaises(machine.TooSmall):
                machine.split([0, 3], None, folder)

    def test_the_model_is_of_the_first_core(self):
        self.assertEqual(machine.model("model name\t: One\nflags: a\n\nmodel name\t: Two\n"), "One")
        self.assertEqual(machine.model("CPU part\t: 0xd40\n"), "0xd40")
        self.assertEqual(machine.model(""), "unknown")

    def test_the_heat_is_counted_over_all_the_cores(self):
        with tempfile.TemporaryDirectory() as name:
            folder = pathlib.Path(name)
            self.assertIsNone(machine.throttles(folder))
            for cpu in (0, 1):
                (folder / f"cpu{cpu}" / "thermal_throttle").mkdir(parents=True)
                (folder / f"cpu{cpu}" / "thermal_throttle" / "core_throttle_count").write_text("2\n", encoding="ascii")
            self.assertEqual(machine.throttles(folder), 4)

    def test_without_git_the_image_says_the_commit(self):
        with tempfile.TemporaryDirectory() as name, mock.patch.dict(os.environ, {"RT_BENCH_COMMIT": "abc"}):
            self.assertEqual(machine.commit(pathlib.Path(name)), "abc")

    def test_the_memory_is_the_resident_one(self):
        self.assertEqual(servers.resident_bytes("VmPeak:\t 9 kB\nVmRSS:\t  2048 kB\n"), 2 << 20)


class Options(unittest.TestCase):
    def test_the_usual_run_has_every_application_and_three_rounds(self):
        asked = options.read(["json"])
        self.assertEqual((asked.targets, asked.rounds, asked.cores), (options.TARGETS, 3, None))

    def test_wrong_arguments_are_refused(self):
        wrong = ["nothing", "json --targets deno", "json --targets rt,rt", "json --rounds 0"]
        ways = ["json --slowed 15", "json --keep", "json --prove", "reference --keep --smoke"]
        for given in [*wrong, *ways, "reference --slowed 100"]:
            with contextlib.redirect_stderr(io.StringIO()), self.assertRaises(SystemExit):
                options.read(given.split())


class Page(unittest.TestCase):
    def result(self, day: str, mean: float) -> dict:
        metric = {"mean": mean, "spread": 0.02, "rounds": [mean] * 3}
        bun = {"reason": "no driver", "metrics": {}}
        targets = {"rt": {"metrics": {"json": metric}}, "bun": bun, "node": {"metrics": {}}}
        where = {"arch": "x86_64", "cpu": "Known CPU", "cores": 4, "kernel": "6.1"}
        return {"scenario": "json", "day": day, "commit": "f" * 40, "machine": where, "targets": targets}

    def test_the_page_has_the_last_result_of_each_scenario(self):
        with tempfile.TemporaryDirectory() as name:
            folder = pathlib.Path(name)
            for day, mean in (("2026-12-30", 2000.0), ("2026-12-29", 1.5)):
                report.write(folder, day, self.result(day, mean))
            (folder / "2026-12-30-micro-json.json").write_text("{}", encoding="utf-8")
            readme = folder / "README.md"
            readme.write_text(f"before\n{report.BEGIN}\nold\n{report.END}\nafter\n", encoding="utf-8")
            report.update(readme, folder)
            text = readme.read_text(encoding="utf-8")
            report.update(readme, folder)
            self.assertEqual(readme.read_text(encoding="utf-8"), text)
        self.assertIn("| json | 2,000 ± 1.0 % | no driver | not run |", text)
        self.assertNotIn("old", text)
        self.assertNotIn("1.5", text)
        self.assertTrue(text.startswith("before\n") and text.endswith("\nafter\n"))

    def test_a_page_without_marks_is_an_error(self):
        with tempfile.TemporaryDirectory() as name:
            readme = pathlib.Path(name) / "README.md"
            readme.write_text("nothing", encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "no marks"):
                report.update(readme, readme.parent)


if __name__ == "__main__":
    unittest.main()
