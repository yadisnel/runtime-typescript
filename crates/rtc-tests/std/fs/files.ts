// Files, folders, links and temporaries of `rt:fs` (031 FR-001, FR-003, FR-004, FR-006), in a temporary folder.
import {
  appendFile,
  chmod,
  copy,
  exists,
  FsError,
  mkdir,
  open,
  path,
  readDir,
  readFile,
  readJson,
  readLink,
  readText,
  realPath,
  remove,
  rename,
  symlink,
  tempDir,
  tempFile,
  writeFile,
  writeText,
} from "rt:fs";

const lines: string[] = [];

/** What an operation gives or why it fails, with `root` as `$`. */
async function tried<T>(name: string, root: string, action: () => Promise<T>): Promise<void> {
  let result = "";
  try {
    result = `${await action()}`;
  } catch (error) {
    if (error instanceof FsError) {
      result = `${error.name} ${error.code} ${error.syscall} ${error.path} ${error.errno > 0}`;
    } else {
      result = error instanceof TypeError ? `TypeError ${error.code}` : "another error";
    }
  }
  lines.push(`${name}: ${result.replaceAll(root, "$")}`);
}

/** The names below a folder, in order. */
async function tree(folder: string): Promise<string> {
  const names: string[] = [];
  for await (const entry of readDir(folder, { recursive: true })) {
    names.push(`${path.relative(folder, entry.path)}:${entry.kind}`);
  }
  return names.sort().join(" ");
}

async function wholeFiles(root: string): Promise<void> {
  const file = path.join(root, "a.txt");
  await writeText(file, "\ufeffñandú\n");
  await appendFile(file, new Uint8Array([33, 10]));
  await tried("text", root, async () => JSON.stringify(await readText(file)));
  await tried("bytes", root, async () => (await readFile(path.toFileUrl(file))).toHex());
  await writeText(file, "new", { atomic: true });
  await tried("atomic", root, () => readText(file));
  await writeFile(file, new Uint8Array(0), { sync: true });
  await tried("empty", root, async () => (await readFile(file)).length);
  await tried("missing", root, () => readText(path.join(root, "none")));
  await tried("folder", root, () => readFile(root));
  await tried("no path", root, () => readFile(""));
  await tried("NUL", root, () => writeText("a\0b", ""));
  await tried("no file", root, () => readFile("http://a/b"));
  await tried("a URL", root, () => readFile(new URL("http://a/b")));
  const { signal } = new AbortController();
  await tried("a signal", root, async () => (await readFile(file, { signal })).length);
  const reason = new FsError("not now", "ECANCELED", file, "read", 1);
  await tried("aborted", root, () => readFile(file, { signal: AbortSignal.abort(reason) }));
}

async function names(root: string): Promise<void> {
  const at = (name: string): string => path.join(root, name);
  await mkdir(at("d/e/f"), { recursive: true });
  await tried("mkdir", root, () => mkdir(at("d")));
  await writeText(at("d/e/one"), "1");
  await symlink("e/one", at("d/link"));
  await tried("tree", root, () => tree(at("d")));
  await tried("link", root, () => readLink(at("d/link")));
  const real = await realPath(root);
  await tried("real", real, () => realPath(at("d/link")));
  await copy(at("d"), at("c"), { recursive: true });
  await tried("copy", root, () => tree(at("c")));
  await tried("copy again", root, () => copy(at("d/e/one"), at("c/e/one")));
  await rename(at("c/e"), at("c/g"));
  await tried("rename", root, () => tree(at("c")));
  await tried("exists", root, async () => `${await exists(at("c/g/one"))} ${await exists(at("c/e/one"))}`);
  await tried("remove", root, () => remove(at("c")));
  await remove(at("c"), { recursive: true });
  await tried("removed", root, () => remove(at("c")));
  await tried("forced", root, () => remove(at("c"), { force: true }));
  await tried("the root", root, () => remove("/"));
  await chmod(at("d/e/one"), 0o400);
  await tried("a file as a folder", root, () => tree(at("d/e/one")));
}

async function handles(root: string): Promise<void> {
  const file = path.join(root, "h");
  await tried("open", root, () => open(file));
  {
    await using handle = await open(file, "w+");
    await tried("write", root, async () => `${await handle.write("hello world")} ${await handle.write("H", 0)}`);
    const buffer = new Uint8Array(8);
    await tried("read at", root, async () => `${await handle.read(buffer.subarray(1, 6), 6)} [${buffer}]`);
    await tried("read at the end", root, () => handle.read(buffer));
    await tried("read past the end", root, () => handle.read(buffer, 100));
    await handle.truncate(5);
    await handle.sync();
  }
  const again = await open(file, "r");
  const start = new Uint8Array(2);
  await again.read(start);
  await tried("rest", root, async () => `[${start}] ${(await again.readAll()).toText()}`);
  await tried("not to write", root, () => again.write("x"));
  await again.close();
  await tried("closed", root, () => again.readAll());
  await tried("new", root, () => open(file, "wx"));
  await tried("mode", root, async () => {
    await using own = await open(path.join(root, "own"), "wx", { mode: 0o600 });
    return (await own.stat()).mode & 0o777;
  });
  // A device has no direct I/O in any system.
  await tried("direct", root, () => open("/dev/null", "r", { direct: true }));
}

async function streams(root: string): Promise<void> {
  const file = path.join(root, "streams");
  await using made = await open(file, "w+");
  const writer = made.writable().getWriter();
  await writer.write(new TextEncoder().encode("one two "));
  await writer.write(new TextEncoder().encode("three"));
  await writer.close();
  await tried("a part", root, () => new Response(made.readable({ start: 4, end: 7 })).text());
  await tried("from a place", root, () => new Response(made.readable({ start: 8 })).text());
  await tried("past the end", root, () => new Response(made.readable({ start: 9, end: 99 })).text());
  await tried("nothing", root, () => new Response(made.readable({ start: 5, end: 5 })).text());
  await tried("still open", root, async () => (await made.stat()).size);
  await using again = await open(file, "r");
  await again.read(new Uint8Array(4));
  await tried("what is left", root, () => new Response(again.readable()).text());
  await writeFile(file, new Uint8Array(70_000));
  const sizes: number[] = [];
  for await (const part of made.readable({ start: 0 })) {
    sizes.push(part.length);
  }
  lines.push(`sizes: ${sizes}`);
  await using closed = await open(file, "r");
  await closed.close();
  await tried("a stream of a closed file", root, () => new Response(closed.readable()).text());
}

function partsOf(...parts: string[]): ReadableStream<Uint8Array> {
  return ReadableStream.from(parts.map((part) => new TextEncoder().encode(part)));
}

async function streamed(root: string): Promise<void> {
  const file = path.join(root, "streamed");
  await writeText(file, "what there was before");
  await tried("from a stream", root, async () => {
    await writeFile(file, partsOf("one ", "two"), { sync: true });
    return await readText(file);
  });
  await tried("added from a stream", root, async () => {
    await writeFile(file, partsOf(" three", " four"), { append: true });
    return await readText(file);
  });
  await tried("at once", root, async () => {
    await writeFile(file, partsOf("a", "b"), { atomic: true });
    return await readText(file);
  });
  await tried("no parts", root, async () => {
    await writeFile(file, partsOf());
    return (await readFile(file)).length;
  });
  const broken = new ReadableStream<Uint8Array>({ pull: (controller) => controller.error(new TypeError("broken")) });
  await writeText(file, "kept");
  await tried("a stream that fails", root, () => writeFile(file, broken, { atomic: true }));
  await tried("what is there", root, () => readText(file));
}

interface Settings {
  port: i32;
  names: string[];
}

async function values(root: string): Promise<void> {
  const file = path.join(root, "settings.json");
  await writeText(file, '\ufeff{"port":8080,"names":["a","b"]}');
  await tried("json", root, async () => {
    const { port, names } = await readJson<Settings>(file);
    return `${port + 1} ${names}`;
  });
  await writeText(file, '{"port":"8080","names":[]}');
  await tried("another type", root, () => readJson<Settings>(file));
  await writeText(file, "{");
  await tried("no json", root, () => readJson<Settings>(file));
  await tried("no file", root, () => readJson<Settings>(path.join(root, "none")));
}

async function temporaries(root: string): Promise<void> {
  let folder = "";
  let file = "";
  {
    await using made = await tempDir("rt-");
    await using other = await tempFile("rt-", ".txt");
    folder = made.path;
    file = other.path;
    await writeText(path.join(folder, "x"), "x");
    const name = path.basename(file);
    lines.push(`temporary: ${await exists(folder)} ${name.startsWith("rt-")} ${path.extname(name)} ${name.length}`);
  }
  await tried("after", root, async () => `${await exists(folder)} ${await exists(file)}`);
  await tried("a prefix", root, () => tempDir("a/b"));
}

export async function run(): Promise<string> {
  await using folder = await tempDir("rt-files-");
  await wholeFiles(folder.path);
  await names(folder.path);
  await handles(folder.path);
  await streams(folder.path);
  await streamed(folder.path);
  await values(folder.path);
  await temporaries(folder.path);
  return lines.join("\n");
}
