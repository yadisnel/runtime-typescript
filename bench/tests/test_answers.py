"""Tests of the answers that an application of the comparison must give."""

import json
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "lib"))

import answers  # noqa: E402

ROW = {"id": 1, "randomNumber": 10_000}


def fortunes(*, script: str = answers.ESCAPED) -> str:
    others = "".join(f"<tr><td>{number}</td><td>a</td></tr>" for number in range(10))
    return f"{answers.FORTUNES_BEGIN}{answers.ADDED}<tr><td>11</td>{script}</tr>{others}{answers.JAPANESE}"


class Answers(unittest.TestCase):
    def test_the_right_answers_pass(self):
        right = {
            "/plaintext": "Hello, World!",
            "/json": '{"message":"Hello, World!"}',
            "/db": json.dumps(ROW),
            "/queries?queries=2": json.dumps([ROW, ROW]),
            "/updates?queries=1": json.dumps([ROW]),
            "/fortunes": fortunes(),
            "/_rt/img?src=picture&w=640": "\ufffdPNG\r\n",
            "/_rt/fn/abc?i=7": "7",
            "/holes": "<!DOCTYPE html><html></html><template>nobody</template>",
        }
        for address, body in right.items():
            self.assertTrue(answers.is_right(address, body), address)

    def test_the_wrong_ones_do_not(self):
        wrong = [
            ("/plaintext", "hello"),
            ("/_rt/img?src=picture&w=640", "no picture"),
            ("/_rt/fn/abc?i=7", "8"),
            ("/holes", "<!DOCTYPE html><html></html>"),
            ("/json", '{"message":"hello"}'),
            ("/db", '{"id":1,"randomnumber":2}'),
            ("/db", '{"id":0,"randomNumber":2}'),
            ("/db", '{"id":1,"randomNumber":"2"}'),
            ("/db", "[]"),
            ("/queries?queries=2", json.dumps([ROW])),
            ("/updates?queries=1", json.dumps(ROW)),
            ("/fortunes", fortunes(script="<td><script></script></td>")),
        ]
        for address, body in wrong:
            self.assertFalse(answers.is_right(address, body), (address, body))

    def test_an_address_without_a_server_says_so(self):
        with self.assertRaisesRegex(answers.WrongAnswer, "/json"):
            answers.check(1, "/json")


if __name__ == "__main__":
    unittest.main()
