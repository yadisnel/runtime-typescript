"""Tests of the judge of the micro-benchmarks: what it takes from the rounds and which limits it applies."""

import importlib.util
import pathlib
import re
import tempfile
import unittest

MICRO = pathlib.Path(__file__).resolve().parents[1] / "micro"
ROUNDS = 7


def load():
    spec = importlib.util.spec_from_file_location("judge", MICRO / "judge.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


judge = load()


def rounds(value: float) -> list[float]:
    """The first round is slow: the caches are cold."""
    return [value * 100, *[value] * (ROUNDS - 1)]


def times(**changed: float) -> dict:
    """What a program that is at half of each limit gives."""
    own = {series: limit / 2 for series, limit in judge.CALLS.items()}
    own |= {"thrown": 1_000.0, "map": 10.0, "awaited": 50.0, "span": 150.0, "i32Sum": 1.0, "numberSum": 5.0}
    return {series: rounds(value) for series, value in (own | changed).items()}


def over(rt: dict, node: float = 40.0) -> list[str]:
    found = judge.measures("calls", rt, {"map": rounds(node)})
    return [what for what, value, limit in found if value > limit]


class Calls(unittest.TestCase):
    def test_a_program_under_its_limits_passes(self):
        self.assertEqual(over(times()), [])

    def test_each_series_has_its_limit(self):
        for series, limit in judge.CALLS.items():
            # A slower `throw` keeps its ratio with `tryParse`.
            found = over(times(**{series: limit * 1.1, "thrown": 10_000.0}))
            self.assertEqual(found, [f"nanoseconds of {series}"])

    def test_a_span_is_without_what_its_await_costs(self):
        self.assertEqual(over(times(awaited=1_000.0, span=1_199.0)), [])
        self.assertEqual(over(times(awaited=1_000.0, span=1_201.0)), ["nanoseconds of a span"])

    def test_the_ratios_are_those_of_a_throw_and_of_the_map_of_node(self):
        self.assertEqual(over(times(thrown=100.0)), ["tryParse / thrown"])
        self.assertEqual(over(times(), node=19.0), ["map of rt / of node"])

    def test_a_sum_of_i32_is_four_times_faster_than_one_of_numbers(self):
        self.assertEqual(over(times(numberSum=3.9)), ["sum of i32 / of number"])

    def test_the_program_measures_every_series_that_has_a_limit(self):
        text = (MICRO / "calls/src/main.ts").read_text(encoding="utf-8")
        measured = set(re.findall(r'^await measure\("(\w+)"', text, re.MULTILINE))
        self.assertEqual(set(times()) - measured, set())


class Machine(unittest.TestCase):
    def test_a_broadcast_is_measured_on_the_cores_of_its_limit(self):
        given = {"trip": rounds(1_999.0), "broadcast": rounds(10_001.0)}
        found = judge.measures("cores", {"cores": 16, **given}, None)
        self.assertEqual([value <= limit for _, value, limit in found], [True, False])
        with self.assertRaisesRegex(SystemExit, "for 16, and it ran on 4"):
            judge.measures("cores", {"cores": 4, **given}, None)

    def test_the_reads_are_judged_by_the_loop_of_rust_the_file_and_the_memory(self):
        given = {"u32le": rounds(1.1), "file": rounds(0.3), "grown": 33 * 1024 * 1024}
        found = judge.measures("reads", given, {"u32le": rounds(1.0)})
        self.assertEqual([value <= limit for _, value, limit in found], [True, False, False])

    def test_a_page_is_five_times_faster_than_the_same_one_with_react(self):
        given = {"render": rounds(1.0), "html": "<p>1 <img></p>"}
        react = {"render": rounds(5.1), "html": "<p>1<!-- --> <img/></p>"}
        self.assertTrue(all(value <= limit for _, value, limit in judge.measures("render", given, react)))
        react["render"] = rounds(4.9)
        self.assertTrue(all(value > limit for _, value, limit in judge.measures("render", given, react)))
        with self.assertRaisesRegex(SystemExit, "not the same"):
            judge.measures("render", given | {"html": "<p>2 <img></p>"}, react)

    def test_the_clients_of_the_services_are_judged_by_the_tools_of_each_one(self):
        rt = {"get": rounds(90.0), "upload": rounds(109.0), "mails": rounds(4_999.0), "broadcast": rounds(0.9)}
        found = judge.measures("services", rt, {"get": rounds(100.0), "upload": rounds(100.0)})
        self.assertTrue(all(value <= limit for _, value, limit in found))
        rt |= {"mails": rounds(5_001.0), "broadcast": rounds(1.1)}
        found = judge.measures("services", rt, {"get": rounds(101.0), "upload": rounds(99.0)})
        self.assertTrue(all(value > limit for _, value, limit in found))

    def test_the_ciphers_are_judged_by_rust_and_by_openssl(self):
        given = {series: rounds(1.0) for series in ("sha256", "gcm", "chacha")}
        other = given | {"openssl_sha256": rounds(0.81), "openssl_gcm": rounds(0.79)}
        found = judge.measures("crypto", given, other)
        self.assertEqual([value <= limit for _, value, limit in found], [True, True, True, True, False])
        slow = judge.measures("crypto", {series: rounds(1.06) for series in given}, other)
        self.assertFalse(any(value <= limit for _, value, limit in slow))

    def test_the_echo_is_judged_by_that_of_the_engine(self):
        engine = {"stream": rounds(90.0), "message": rounds(89.0)}
        found = judge.measures("echo", {"stream": rounds(99.0), "message": rounds(99.0)}, engine)
        self.assertEqual([value <= limit for _, value, limit in found], [True, False])

    def test_a_route_is_found_among_a_thousand(self):
        found = judge.measures("routes", {"routes": 1_000, "find": rounds(49.0)}, None)
        self.assertEqual([value <= limit for _, value, limit in found], [True])
        found = judge.measures("routes", {"routes": 1_000, "find": rounds(51.0)}, None)
        self.assertEqual([value <= limit for _, value, limit in found], [False])
        with self.assertRaisesRegex(SystemExit, "of 1,000 routes, and the program has 10"):
            judge.measures("routes", {"routes": 10, "find": rounds(1.0)}, None)

    def test_the_router_of_the_library_is_shown_once(self):
        spec = importlib.util.spec_from_file_location("expose", MICRO / "routes/expose.py")
        expose = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(expose)
        with tempfile.TemporaryDirectory() as folder:
            index = pathlib.Path(folder) / "mod.ts"
            index.write_text("// rt:http\n", encoding="utf-8")
            expose.expose(index)
            shown = index.read_text(encoding="utf-8")
            expose.expose(index)
            self.assertEqual(index.read_text(encoding="utf-8"), shown)
        self.assertTrue(shown.startswith("// rt:http\n") and "find" in shown and shown.count("export") == 1)


if __name__ == "__main__":
    unittest.main()
