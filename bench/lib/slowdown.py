"""A server made slower on purpose, by a known part. The gate of the hot path has to find it."""

import contextlib
import os
import signal
import threading

# How long one turn lasts: the server stands still for a part of each one.
TURN_SECONDS = 0.02


def turns(process: int, part: float, is_over: threading.Event) -> None:
    """Stops the process for `part` of each turn until `is_over`, and leaves it running."""
    try:
        while not is_over.wait(TURN_SECONDS * (1 - part)):
            os.kill(process, signal.SIGSTOP)
            is_over.wait(TURN_SECONDS * part)
            os.kill(process, signal.SIGCONT)
    except ProcessLookupError:
        # The server has ended, and what measures it says why.
        return


@contextlib.contextmanager
def slowed(process: int, percent: int):
    """The process, still for `percent` of the time while the block runs. With 0 nothing touches it."""
    if percent == 0:
        yield
        return
    is_over = threading.Event()
    worker = threading.Thread(target=turns, args=(process, percent / 100, is_over))
    worker.start()
    try:
        yield
    finally:
        is_over.set()
        worker.join()
