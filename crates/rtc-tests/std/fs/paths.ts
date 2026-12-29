import { path } from "rt:fs";

const PATHS = [
  "", "/", "//", "///", ".", "..", "./", "../", "/.", "/./", "a", "a/", "/a", "/a/", "//a", "///a//", "a/b", "a//b", "/a/b/",
  "/a//b//", "./a", "../a", "../../a/..", "/../a", "a/../..", "a/./b/../c.txt", ".a", "a.", "a..", "...", "..a", ".a.b",
  "a.b.c", "a.b/c", "a/.b", "a/b.c/", "/x/a.tar.gz", "ñ/ü.é", "a b/c d.e f", "\\a\\b.c", "a%2fb?c#d", "😀/😀.😀",
];
const PAIRS: [string, string][] = [
  ["/a/b", "/a/b"], ["/a/b", "/a/c"], ["/a/b", "/a"], ["/a", "/a/b/c"], ["/", "/a"], ["/a", "/"], ["/ab", "/a"], ["/a/", "/a/b/"],
  ["/a/b/../c", "/a/c/d"], ["a", "b"], ["a/b", ""], ["", "../x"], ["/ñ/a", "/ñ/b"],
];
const NAMES: [string, string][] = [
  ["a.txt", ".txt"], ["a.txt", "txt"], ["a.txt", "a.txt"], ["/b/a.txt/", ".txt"], ["a", "a"], ["a/b", "a/b"], ["b/", "ab"],
  ["/a", "/a"], ["aa", "a"], ["a.txt", ""], ["a.txt", "very long"], ["ñ.é", ".é"],
];

function shown(value: string): string {
  return JSON.stringify(value);
}

function code(run: () => string): string {
  try {
    return run();
  } catch (error) {
    return error instanceof TypeError ? `TypeError ${error.code ?? ""}` : "another error";
  }
}

export function run(): string {
  const lines: string[] = [path.sep];
  for (const p of PATHS) {
    const { root, dir, base, ext, name } = path.parse(p);
    const own = [path.normalize(p), path.dirname(p), path.basename(p), path.extname(p), root, dir, base, ext, name];
    lines.push(`${shown(p)} ${own.map(shown).join(" ")} ${path.isAbsolute(p)}`);
    lines.push(shown(path.format(path.parse(p))), shown(path.resolve("/w", p)), shown(path.join("/w", p, "..", "z")));
    lines.push(path.toFileUrl(path.join("/w/x", p)).href);
  }
  for (const [from, to] of PAIRS) {
    lines.push(`${shown(from)} ${shown(to)} ${shown(path.relative(from, to))}`);
  }
  for (const [p, ext] of NAMES) {
    lines.push(`${shown(p)} ${shown(ext)} ${shown(path.basename(p, ext))}`);
  }
  lines.push(path.join(), path.join("", ""), path.join("a", "", "/b"), path.resolve("/a", "/b", "c", "../d"));
  lines.push(`${path.resolve("a") === path.join(path.resolve(), "a")} ${path.resolve("", "") === path.resolve(".")}`);
  lines.push(path.format({ name: "a", ext: "b" }), path.format({ root: "/", base: "a" }), path.format({ dir: "/x", root: "/" }));
  lines.push(path.format({}), path.format({ dir: "/", base: "a", name: "no", ext: ".no" }));
  const urls = ["file:///a/b", "file:///a%20b/%C3%B1", "file:/a", "http://a/b", "file://host/a", "file:///a%2Fb", "no URL", "file:///%zz"];
  for (const url of urls) {
    lines.push(`${url} ${code(() => path.fromFileUrl(url))}`);
  }
  lines.push(path.fromFileUrl(new URL("file:///x/./y/../z?q#h")));
  for (const p of ["/a b", "/a?b#c", "/a%20", "/a\\b", "/a\tb\n\r", "/a/", "/ñ😀"]) {
    const url = path.toFileUrl(p);
    lines.push(`${url.href} ${shown(path.fromFileUrl(url))}`);
  }
  return lines.join("\n");
}
