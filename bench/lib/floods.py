"""A client that abuses HTTP/2 in each known way, one after another, until its time is over.

Usage: floods.py <port> <seconds>. It writes how many connections the server has ended for it, and fails when the server
leaves one open.
"""

import socket
import struct
import sys
import time

PREFACE = b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n"
HEADERS, RST_STREAM, SETTINGS, PING, WINDOW_UPDATE, CONTINUATION, PRIORITY_UPDATE = 0x1, 0x3, 0x4, 0x6, 0x8, 0x9, 0x10
END_STREAM, END_HEADERS = 0x1, 0x4
CANCEL = struct.pack(">I", 0x8)
ONE = struct.pack(">I", 1)
# `GET /plaintext` of `localhost`, by the static table (RFC 7541, appendix A).
METHOD = b"\x82"
GET = METHOD + b"\x86\x04\x0a/plaintext\x01\x09localhost"
# A table of 65,536 bytes, which is more than the server gives.
LARGE_TABLE = b"\x3f\xe1\xff\x03"
# A field of 4,001 bytes that fills the table, and its place there: twenty of them are past the limit of the fields.
ENTRY = b"\x40\x01x\x7f\xa1\x1e" + b"y" * 4_000
PLACE = b"\xbe"
PATIENCE = 10.0
PIECE = 1 << 16


def frame(kind: int, flags: int, stream: int, payload: bytes) -> bytes:
    return struct.pack(">I", len(payload))[1:] + struct.pack(">BBI", kind, flags, stream) + payload


def request(stream: int, fields: bytes) -> bytes:
    return frame(HEADERS, END_HEADERS | END_STREAM, stream, fields)


def patterns() -> dict[str, bytes]:
    """What a client sends in each one: at least twice what it may in a second."""
    streams = range(1, 401, 2)
    start = frame(HEADERS, 0, 1, METHOD)
    return {
        "resets": b"".join(request(stream, GET) + frame(RST_STREAM, 0, stream, CANCEL) for stream in streams),
        # Requests without a path, which make the server reset their streams.
        "resets of the server": b"".join(request(stream, METHOD) for stream in streams),
        "continuations": start + frame(CONTINUATION, 0, 1, bytes(1_000)) * 260,
        "empty continuations": start + frame(CONTINUATION, 0, 1, b"") * 30_000,
        "pings": frame(PING, 0, 0, bytes(8)) * 30,
        "settings": frame(SETTINGS, 0, 0, b"") * 30,
        "window updates": frame(WINDOW_UPDATE, 0, 0, ONE) * 2_500,
        "priority updates": frame(PRIORITY_UPDATE, 0, 0, ONE) * 250,
        "fields": request(1, LARGE_TABLE),
        "a bomb": request(1, GET + ENTRY + PLACE * 1_000),
        "large lists": request(1, GET + ENTRY + PLACE * 20)
        + b"".join(request(stream, GET + PLACE * 20) for stream in streams[1:]),
    }


def flood(port: int, sent: bytes) -> None:
    """Sends a pattern in a connection of its own, and waits until the server ends it."""
    with socket.create_connection(("127.0.0.1", port), PATIENCE) as client:
        client.sendall(PREFACE + frame(SETTINGS, 0, 0, b"") + sent)
        while client.recv(PIECE):
            pass


def main() -> None:
    port, end = int(sys.argv[1]), time.monotonic() + float(sys.argv[2])
    count = 0
    while time.monotonic() < end:
        for name, sent in patterns().items():
            try:
                flood(port, sent)
            except OSError as error:
                sys.exit(f"{name}: {error}")
            count += 1
    print(count)


if __name__ == "__main__":
    main()
