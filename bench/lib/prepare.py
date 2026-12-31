"""Builds the applications of a scenario, and says how each one starts and which version it is."""

import json
import os
import pathlib
import shutil
import struct
import subprocess
import tarfile
import zipfile
import zlib

import special
import tools

ONLINE = {"CARGO_NET_OFFLINE": "false"}
# The bytes of the file that `limits` reads.
LARGE = 100_000_000
# The points of its picture.
PICTURE = (1_200, 800)
# The languages of the program that grows with each one.
LOCALES = 'locales = ["en"]'
# The queries of a shop, each with its parameter. The number makes each one different.
SHOP = (
    ("price: i32", "select id, name, price from products where price > ${{price}} order by id limit {number}"),
    ("id: i64", "select name, price + {number} as price from products where id = ${{id}}"),
    ("email: string", "select id, name from customers where email = ${{email}} limit {number}"),
    ("id: i64", "select o.id, email from orders o join customers c on c.id = customer where c.id = ${{id}} limit {number}"),
    ("id: i64", "select product, sum(units) + {number} as units from lines where purchase = ${{id}} group by product"),
    ("id: i64", "update products set price = price + {number} where id = ${{id}} returning price"),
    ("id: i64", "insert into orders (id, customer) values (${{id}}, {number})"),
    ("id: i64", "delete from lines where units > {number} and purchase = ${{id}}"),
)
PROFILING = "\n[observability]\nprofiling = true\n"


class NotReady(Exception):
    """Something that a scenario needs and that cannot be made."""


def output(command: list, folder: pathlib.Path, extra: dict[str, str] | None = None) -> str:
    """What a command writes. Its errors go to the terminal."""
    ran = subprocess.run(
        [str(part) for part in command], cwd=folder, env=os.environ | (extra or {}), stdout=subprocess.PIPE, check=False
    )
    if ran.returncode != 0:
        raise NotReady(f"{' '.join(str(part) for part in command)} ended with {ran.returncode}")
    return ran.stdout.decode().strip()


def pinned(root: pathlib.Path, name: str) -> pathlib.Path:
    """A tool of `scripts/fetch-pinned.sh`, as it was downloaded."""
    return pathlib.Path(output([root / "scripts/fetch-pinned.sh", name, root / "target/pinned" / name], root))


def oha(root: pathlib.Path) -> dict:
    file = pinned(root, "oha")
    file.chmod(0o755)
    return {"command": [str(file)], "version": output([file, "--version"], root)}


def node(root: pathlib.Path) -> dict:
    archive = pinned(root, "node")
    folder = archive.parent / "bench"
    if not folder.is_dir():
        with tarfile.open(archive) as files:
            files.extractall(folder, filter="data")
    (home,) = folder.iterdir()
    project = root / "target/bench/node"
    shutil.copytree(root / "bench/apps/node", project, dirs_exist_ok=True)
    npm = home / "lib/node_modules/npm/bin/npm-cli.js"
    output([home / "bin/node", npm, "ci", "--ignore-scripts", "--no-audit", "--no-fund"], project)
    version = output([home / "bin/node", "--version"], root)
    return {"command": [str(home / "bin/node"), str(project / "server.mjs")], "version": f"Node {version}"}


def bun(root: pathlib.Path) -> dict:
    archive = pinned(root, "bun")
    with zipfile.ZipFile(archive) as files:
        (name,) = (name for name in files.namelist() if name.endswith("/bun"))
        file = pathlib.Path(files.extract(name, archive.parent))
    file.chmod(0o755)
    version = output([file, "--version"], root)
    return {"command": [str(file), str(root / "bench/apps/bun/server.ts")], "version": f"Bun {version}"}


def crate(root: pathlib.Path, folder: str) -> dict:
    """A comparison program in Rust, with its own lock file and out of the workspace."""
    target = root / "target/bench" / folder
    manifest = root / "bench/apps" / folder / "Cargo.toml"
    build = ["cargo", "build", "--release", "--locked", "--manifest-path", manifest, "--target-dir", target]
    output(build, root, ONLINE)
    listed = ["cargo", "tree", "--locked", "--depth", "1", "--prefix", "none", "--manifest-path", manifest]
    tree = output(listed, root, ONLINE)
    version = next(line for line in tree.splitlines() if line.startswith(f"{folder} "))
    return {"command": [str(target / "release" / f"bench-{folder}")], "version": version}


def installed(root: pathlib.Path) -> pathlib.Path:
    rt = root / "target/tmp/toolchain/bin/rt"
    if not rt.is_file():
        raise NotReady("run 'cargo test --release -p rt-e2e --test m0_hello' first, which installs the toolchain")
    return rt


def copied(root: pathlib.Path, folder: str, place: str = "") -> tuple[pathlib.Path, pathlib.Path]:
    """The toolchain of the end-to-end tests, and a new copy of a project."""
    rt = installed(root)
    source = root / folder
    if not source.is_dir():
        raise NotReady(f"there is no {folder}")
    copy = root / "target/bench" / place / source.name
    shutil.rmtree(copy, ignore_errors=True)
    shutil.copytree(source, copy)
    return rt, copy


def project(root: pathlib.Path, folder: str, settings: str = "") -> dict:
    """A project of rt, built for release with `settings` at the end of its `rt.toml`."""
    rt, copy = copied(root, folder)
    if settings:
        with (copy / "rt.toml").open("a", encoding="utf-8") as manifest:
            manifest.write(settings)
    return built(rt, copy, "--release")


def built(rt: pathlib.Path, copy: pathlib.Path, *way: str) -> dict:
    output([rt, "build", *way, "-C", copy], copy)
    return {"command": [str(copy / "dist" / copy.name)], "version": output([rt, "--version"], copy)}


def unoptimized(root: pathlib.Path, folder: str) -> dict:
    """A project of rt, built as during its development."""
    return built(*copied(root, folder, "development"))


def given(program: dict, name: str, value: pathlib.Path) -> dict:
    """The same program with a variable of the environment."""
    return program | {"command": ["env", f"{name}={value}", *program["command"]]}


def chunk(kind: bytes, data: bytes) -> bytes:
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


def picture(width: int, height: int) -> bytes:
    """A PNG with another colour in each point."""
    rows = (bytes(b for x in range(width) for b in (x & 255, y & 255, (x * y) >> 8 & 255)) for y in range(height))
    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    body = zlib.compress(b"".join(b"\0" + row for row in rows))
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", body) + chunk(b"IEND", b"")


def limits(root: pathlib.Path) -> dict:
    """The server of the scenarios with a limit of their own, the file that it reads and the folder of its picture."""
    program = project(root, "bench/apps/limits")
    file, folder = root / "target/bench/large", root / "target/bench/pictures"
    file.write_bytes(bytes(LARGE))
    folder.mkdir(exist_ok=True)
    (folder / "picture").write_bytes(picture(*PICTURE))
    return given(given(program, "LARGE", file), "PICTURES", folder)


def fullstack_server(root: pathlib.Path) -> dict:
    """`examples/fullstack` with an empty database."""
    program = project(root, "examples/fullstack")
    return given(program, "DATABASE", root / "target/bench/fullstack/bench.db")


def command(root: pathlib.Path) -> dict:
    rt = installed(root)
    return {"command": [str(rt), "--version"], "version": output([rt, "--version"], root)}


def locales(root: pathlib.Path) -> dict:
    """The folder with a program built for one language and for that one with each of the others."""
    rt, copy = copied(root, "bench/apps/locales")
    manifest, folder = copy / "rt.toml", copy / "built"
    text = manifest.read_text(encoding="utf-8")
    folder.mkdir()
    for name in (special.ALONE, *special.LANGUAGES):
        added = LOCALES if name == special.ALONE else f'locales = ["en", "{name}"]'
        manifest.write_text(text.replace(LOCALES, added), encoding="utf-8")
        made = built(rt, copy, "--release")
        pathlib.Path(made["command"][0]).rename(folder / name)
    return {"command": [str(folder)], "version": made["version"]}


def queries(root: pathlib.Path) -> dict:
    """`rt sql prepare` in a project with many queries."""
    rt, copy = copied(root, "bench/apps/queries")
    text = 'import { sql } from "rt:sql";\n'
    for number in range(1, special.QUERIES + 1):
        parameter, query = SHOP[number % len(SHOP)]
        body = f"  await sql`{query.format(number=number)}`;\n"
        text += f"\nexport async function query{number}({parameter}): Promise<void> {{\n{body}}}\n"
    (copy / "src/queries.ts").write_text(text, encoding="utf-8")
    return {"command": [str(rt), "sql", "prepare", "-C", str(copy)], "version": output([rt, "--version"], root)}


def projects(root: pathlib.Path) -> dict:
    """rt, and the projects that its commands are measured with."""
    rt, folder = installed(root), root / "target/bench/tools"
    tools.make(root, rt, folder)
    return {"command": [str(rt), str(folder)], "version": output([rt, "--version"], root)}


def lighthouse(root: pathlib.Path) -> dict:
    """The check of `scripts/search` that says how fast a page is."""
    folder = root / "scripts/search"
    packages = json.loads((folder / "package.json").read_text(encoding="utf-8"))["dependencies"]
    return {"command": ["bash", str(folder / "run.sh"), "--speed"], "version": f"Lighthouse {packages['lighthouse']}"}


def resolver(root: pathlib.Path) -> dict:
    """The choice of the versions of a graph of packages."""
    output(["cargo", "build", "--release", "--locked", "-p", "rt-pkg", "--example", "resolve_bench"], root)
    rustc = output(["rustc", "--version"], root)
    return {"command": [str(root / "target/release/examples/resolve_bench")], "version": rustc}


def development(root: pathlib.Path, folder: str) -> dict:
    """A project of rt under `rt dev`, with the route that `dev-cycle` saves."""
    rt, copy = copied(root, folder)
    special.save_route(copy, 0)
    return {"command": [str(rt), "dev", "-C", str(copy)], "version": output([rt, "--version"], root)}


MAKERS = {
    "oha": oha,
    "rt": lambda root: project(root, "examples/techempower"),
    "rt profiled": lambda root: project(root, "examples/techempower", PROFILING),
    "node": node,
    "bun": bun,
    "axum": lambda root: crate(root, "axum"),
    "reqwest": lambda root: crate(root, "reqwest"),
    "rt client": lambda root: project(root, "bench/apps/client"),
    "modules-200": lambda root: development(root, "examples/modules-200"),
    "fullstack": lambda root: project(root, "examples/fullstack"),
    "fullstack server": fullstack_server,
    "rt development": lambda root: unoptimized(root, "examples/techempower"),
    "rt command": command,
    "rt sql": queries,
    "locales": locales,
    "rt tools": projects,
    "resolver": resolver,
    "lighthouse": lighthouse,
    "limits": limits,
    "sockets": lambda root: project(root, "bench/apps/sockets"),
}


def make(root: pathlib.Path, names: list[str]) -> dict[str, dict]:
    """The programs called `names`, each one with its command and its version."""
    made = {name: MAKERS[name](root) for name in names}
    file = root / "target/bench/targets.json"
    file.parent.mkdir(parents=True, exist_ok=True)
    file.write_text(json.dumps(made, indent=2) + "\n", encoding="utf-8")
    return made
