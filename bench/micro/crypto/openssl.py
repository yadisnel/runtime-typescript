"""The work of `main.ts` with `openssl speed`: prints the nanoseconds of a byte in each round."""

import json
import subprocess

ROUNDS = 7
SIZE = 1024 * 1024
NANOSECONDS = 1_000_000_000
SERIES = {"openssl_sha256": "sha256", "openssl_gcm": "aes-256-gcm"}


def speed(algorithm: str) -> float:
    """The bytes of a second, which `openssl speed -mr` gives at the end of its line `+F`."""
    command = ["openssl", "speed", "-elapsed", "-mr", "-seconds", "1", "-bytes", str(SIZE), "-evp", algorithm]
    lines = subprocess.run(command, check=True, capture_output=True, text=True).stdout.splitlines()
    return next(float(line.split(":")[-1]) for line in lines if line.startswith("+F:"))


def main() -> None:
    times = {name: [NANOSECONDS / speed(algorithm) for _ in range(ROUNDS)] for name, algorithm in SERIES.items()}
    print(json.dumps(times))


if __name__ == "__main__":
    main()
