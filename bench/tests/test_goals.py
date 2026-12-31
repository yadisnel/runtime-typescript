"""Tests of the numbers that each scenario has to reach."""

import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "lib"))

import goals  # noqa: E402
import report  # noqa: E402
import scenarios  # noqa: E402
import stats  # noqa: E402


def result(scenario: str, **targets: dict[str, float]) -> dict:
    found = {
        name.replace("_", " "): {"metrics": {metric: stats.summary([mean]) for metric, mean in own.items()}}
        for name, own in targets.items()
    }
    return {"scenario": scenario, "targets": found}


class Goals(unittest.TestCase):
    def test_every_scenario_but_the_gate_has_one(self):
        self.assertEqual(set(goals.GOALS), set(scenarios.ALL) - {"reference"})

    def test_a_limit_is_met_under_it(self):
        self.assertEqual(goals.lines(result("startup", rt={"startup_ms": 49.0})), ["- startup_ms of rt: under 50, met"])
        self.assertIn("not met", goals.lines(result("startup", rt={"startup_ms": 50.0}))[0])

    def test_a_part_of_another_program_is_compared_metric_by_metric(self):
        name = "json requests_per_second"
        met = goals.lines(result("json", rt={name: 10.0}, axum={name: 100.0}))
        self.assertEqual(met, [f"- {name} of rt: at least 0.1 of axum, met"])
        self.assertIn("not met", goals.lines(result("json", rt={name: 9.0}, axum={name: 100.0}))[0])
        self.assertIn("not compared", goals.lines(result("json", rt={name: 9.0}))[0])
        client = result("client", rt_client={"requests_per_second": 89.0}, reqwest={"requests_per_second": 100.0})
        self.assertEqual(goals.lines(client), ["- requests_per_second of rt client: at least 0.9 of reqwest, not met"])

    def test_the_tail_is_compared_with_the_middle_at_the_same_rate(self):
        times = {"json at 50 % p50_ms": 1.0, "json at 50 % p99.9_ms": 1.9, "json at 80 % p50_ms": 1.0}
        found = goals.lines(result("latency", rt=times | {"json at 80 % p99.9_ms": 2.5}))
        self.assertEqual(
            found,
            [
                "- json at 50 % p99.9_ms of rt: under 2 times p50_ms, met",
                "- json at 80 % p99.9_ms of rt: under 2 times p50_ms, not met",
            ],
        )

    def test_a_profile_takes_less_than_two_per_cent(self):
        def found(rate: float) -> list[str]:
            rates = {"idle requests_per_second": 100.0, "profiled requests_per_second": rate}
            return goals.lines(result("profile", rt_profiled=rates))

        what = "- profiled requests_per_second of rt profiled: at least 0.98 times idle requests_per_second"
        self.assertEqual([found(98.5), found(97.5)], [[f"{what}, met"], [f"{what}, not met"]])

    def test_a_scenario_with_two_limits_has_both(self):
        found = goals.lines(result("sockets", limits={"bytes for each socket": 4000.0, "publish_ms": 5.5}))
        wanted = ["- bytes for each socket of limits: under 4294.97, met", "- publish_ms of limits: under 5, not met"]
        self.assertEqual(found, wanted)

    def test_each_language_has_the_limit(self):
        found = goals.lines(result("locales", locales={"es KiB": 399.0, "ja KiB": 401.0}))
        wanted = ["- es KiB of locales: under 400, met", "- ja KiB of locales: under 400, not met"]
        self.assertEqual(found, wanted)

    def test_each_command_of_rt_has_its_limit(self):
        found = goals.lines(result("tools", **{"rt tools": {"lint_ms": 299.0, "suite_ms": 2001.0}}))
        wanted = ["- lint_ms of rt tools: under 300, met", "- suite_ms of rt tools: under 2000, not met"]
        self.assertEqual(found, wanted)

    def test_a_result_without_the_program_has_no_goals(self):
        self.assertEqual(goals.lines(result("json", node={"json requests_per_second": 1.0})), [])
        self.assertEqual(goals.lines(result("reference", rt={"startup_ms": 1.0})), [])

    def test_the_page_has_them_under_the_table(self):
        machine = {"arch": "x86_64", "cpu": "Known CPU", "cores": 4, "kernel": "6.1"}
        run = {"day": "2026-12-31", "commit": "f" * 40, "machine": machine}
        given = result("startup", rt={"startup_ms": 40.0}) | run
        self.assertIn("| startup_ms | 40 ± 0.0 % |\n\n- startup_ms of rt: under 50, met\n", report.table([given]))


if __name__ == "__main__":
    unittest.main()
