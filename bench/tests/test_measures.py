"""Tests of what the harness does with its numbers: the means, the outputs of the load generators and the reference."""

import json
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "lib"))

import loads  # noqa: E402
import proof  # noqa: E402
import reference  # noqa: E402
import stats  # noqa: E402

WRK = """Running 10s test @ http://127.0.0.1:8080/json
  8 threads and 256 connections
  Thread Stats   Avg      Stdev     Max   +/- Stdev
    Latency   512.30us  100.00us   9.00ms   90.00%
  1000000 requests in 10.00s, 150.00MB read
{errors}Requests/sec: 100000.50
Transfer/sec:     15.00MB
"""

H2LOAD = """Main benchmark duration is over for thread #0. Stopping all clients.

finished in 10.00s, 90000.50 req/s, 12.00MB/s
requests: 900005 total, 900100 started, 900005 done, 900005 succeeded, {failed} failed, 0 errored, 0 timeout
status codes: 900005 2xx, 0 3xx, 0 4xx, {wrong} 5xx
"""


def oha(statuses: dict, errors: dict) -> str:
    latencies = {"p50": 0.001, "p99": 0.002, "p99.9": 0.004, "p99.99": 0.008}
    return json.dumps(
        {
            "summary": {"requestsPerSec": 5000.0},
            "latencyPercentiles": latencies,
            "firstBytePercentiles": {name: seconds / 2 for name, seconds in latencies.items()},
            "statusCodeDistribution": statuses,
            "errorDistribution": errors,
        }
    )


class Stats(unittest.TestCase):
    def test_the_spread_is_a_part_of_the_mean(self):
        rounds = [90.0, 100.0, 110.0]
        self.assertEqual(stats.summary(rounds), {"mean": 100.0, "spread": 0.2, "rounds": rounds})

    def test_a_series_that_is_always_zero_has_no_spread(self):
        self.assertEqual(stats.summary([0.0, 0.0])["spread"], 0.0)

    def test_no_rounds_have_no_summary(self):
        with self.assertRaises(ValueError):
            stats.summary([])


class Loads(unittest.TestCase):
    def test_wrk_gives_the_requests_per_second(self):
        self.assertEqual(loads.of_wrk(WRK.format(errors="")), {"requests_per_second": 100000.5})

    def test_a_load_with_errors_is_no_measure(self):
        for line in ["  Non-2xx or 3xx responses: 7\n", "  Socket errors: connect 0, read 3, write 0, timeout 0\n"]:
            with self.assertRaisesRegex(loads.FailedLoad, line.strip()[:10]):
                loads.of_wrk(WRK.format(errors=line))
        with self.assertRaisesRegex(loads.FailedLoad, "no result"):
            loads.of_wrk("unable to connect")

    def test_h2load_gives_the_requests_per_second(self):
        self.assertEqual(loads.of_h2load(H2LOAD.format(failed=0, wrong=0)), {"requests_per_second": 90000.5})
        for failed, wrong in ((3, 0), (0, 2)):
            with self.assertRaisesRegex(loads.FailedLoad, "failed"):
                loads.of_h2load(H2LOAD.format(failed=failed, wrong=wrong))
        with self.assertRaisesRegex(loads.FailedLoad, "no result"):
            loads.of_h2load("client could not connect to host")

    def test_oha_gives_the_latencies_in_milliseconds(self):
        late = {"aborted due to deadline": 12}
        expected = {"requests_per_second": 5000.0, "p50_ms": 1.0, "p99_ms": 2.0, "p99.9_ms": 4.0, "p99.99_ms": 8.0}
        self.assertEqual(loads.of_oha(oha({"200": 50000}, late)), expected)

    def test_oha_gives_the_times_until_the_first_byte(self):
        expected = {"p50_ms": 0.5, "p99_ms": 1.0, "p99.9_ms": 2.0, "p99.99_ms": 4.0}
        self.assertEqual(loads.first_bytes(oha({"200": 50000}, {})), expected)
        with self.assertRaisesRegex(loads.FailedLoad, "503"):
            loads.first_bytes(oha({"200": 10, "503": 1}, {}))

    def test_an_answer_that_is_not_a_200_fails_the_load_of_oha(self):
        with self.assertRaisesRegex(loads.FailedLoad, "503"):
            loads.of_oha(oha({"200": 10, "503": 1}, {}))
        with self.assertRaisesRegex(loads.FailedLoad, "reset"):
            loads.of_oha(oha({"200": 10}, {"connection reset": 2}))
        with self.assertRaisesRegex(loads.FailedLoad, "no answer"):
            loads.of_oha(oha({}, {}))


def measured(**series: list[float]) -> dict:
    return {name: stats.summary(rounds) for name, rounds in series.items()}


class Reference(unittest.TestCase):
    def test_an_unchanged_build_passes(self):
        before = measured(requests_per_second=[100.0, 101.0, 99.0], p50_ms=[1.0, 1.01, 0.99])
        after = measured(requests_per_second=[97.0, 98.0, 96.0], p50_ms=[1.03, 1.04, 1.02])
        self.assertEqual(reference.problems(before, after), [])

    def test_fifteen_per_cent_less_is_found_in_both_directions(self):
        before = measured(requests_per_second=[100.0, 101.0, 99.0], p50_ms=[1.0, 1.01, 0.99])
        after = measured(requests_per_second=[85.0, 86.0, 84.0], p50_ms=[1.15, 1.16, 1.14])
        found = reference.problems(before, after)
        self.assertEqual(len(found), 2)
        self.assertIn("requests_per_second", found[0])
        self.assertIn("15.0 % worse", found[0])
        self.assertIn("p50_ms", found[1])

    def test_a_better_build_passes(self):
        before = measured(requests_per_second=[100.0, 100.0], startup_ms=[40.0, 40.0])
        after = measured(requests_per_second=[150.0, 150.0], startup_ms=[20.0, 20.0])
        self.assertEqual(reference.problems(before, after), [])

    def test_a_difference_inside_the_spread_says_nothing_of_the_build(self):
        before = measured(requests_per_second=[100.0, 100.0])
        after = measured(requests_per_second=[70.0, 105.0])
        self.assertIn("vary", reference.problems(before, after)[0])

    def test_a_metric_that_is_missing_is_a_problem(self):
        self.assertIn("not measured", reference.problems(measured(p50_ms=[1.0]), {})[0])


class Proof(unittest.TestCase):
    def test_a_gate_that_fails_the_same_build_is_wrong(self):
        found = proof.problems(lambda slowed: slowed, lambda _, slowed: ["json: 12.0 % worse"])
        self.assertEqual(found, [f"run {run} of the same build: json: 12.0 % worse" for run in (1, 2, 3)])

    def test_rounds_that_vary_do_not_find_a_slower_server(self):
        def compare(_: int, slowed: int) -> list[str]:
            return ["json: the rounds vary 20.0 %: repeat it on an idle machine"] if slowed else []

        (problem,) = proof.problems(lambda slowed: slowed, compare)
        self.assertIn("does not find", problem)


if __name__ == "__main__":
    unittest.main()
