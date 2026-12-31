"""What each address answers, the same in every application: a server that answers something else is not measured."""

import json
import urllib.parse
import urllib.request

ROWS = 10_000
SECONDS = 10
HELLO = "Hello, World!"
FORTUNES_BEGIN = (
    "<!DOCTYPE html><html><head><title>Fortunes</title></head><body>"
    "<table><tr><th>id</th><th>message</th></tr>"
)
FORTUNES = 13
ESCAPED = (
    "<td>&lt;script&gt;alert(&quot;This should not be displayed in a browser alert box.&quot;);"
    "&lt;/script&gt;</td>"
)
ADDED = "<tr><td>0</td><td>Additional fortune added at request time.</td></tr>"
JAPANESE = "<tr><td>12</td><td>フレームワークのベンチマーク</td></tr></table></body></html>"


class WrongAnswer(Exception):
    """An application that does not do the work that is measured."""


def is_row(value: object) -> bool:
    return (
        isinstance(value, dict)
        and list(value) == ["id", "randomNumber"]
        and all(isinstance(number, int) and 1 <= number <= ROWS for number in value.values())
    )


def is_right(address: str, body: str) -> bool:
    """Whether `body` is what `address`, a path with its query, gives."""
    parts = urllib.parse.urlsplit(address)
    if parts.path in ("/plaintext", "/logged"):
        return body == HELLO
    if parts.path == "/fortunes":
        has_all = all(text in body for text in (ESCAPED, ADDED)) and body.count("<tr><td>") == FORTUNES
        return has_all and body.startswith(FORTUNES_BEGIN) and body.endswith(JAPANESE)
    if parts.path == "/holes":
        # The hole comes after the end of the shell.
        return body.startswith("<!DOCTYPE html>") and "nobody" in body
    if parts.path in ("/still", "/"):
        return body.startswith("<!DOCTYPE html>") and body.endswith("</html>")
    if parts.path == "/_rt/img":
        return body[1:4] == "PNG"
    value = json.loads(body)
    if parts.path.startswith("/_rt/fn/"):
        return value == int(urllib.parse.parse_qs(parts.query)["i"][0])
    if parts.path == "/json":
        return value == {"message": HELLO}
    if parts.path == "/db":
        return is_row(value)
    count = int(urllib.parse.parse_qs(parts.query)["queries"][0])
    return isinstance(value, list) and len(value) == count and all(is_row(row) for row in value)


def check(port: int, address: str) -> None:
    try:
        with urllib.request.urlopen(f"http://127.0.0.1:{port}{address}", timeout=SECONDS) as answer:
            # A picture is no text, and its first letters are.
            body = answer.read().decode(errors="replace")
        right = is_right(address, body)
    except (OSError, ValueError) as error:
        raise WrongAnswer(f"{address}: {error}") from error
    if not right:
        raise WrongAnswer(f"{address} answers {body[:200]!r}")
