// 031 FR-001: what `stat`, `lstat` and a handle say of a file, and the times that `utimes` gives.
import { lstat, mkdir, open, path, remove, stat, symlink, tempDir, utimes, writeFile } from "rt:fs";
import { Timestamp } from "rt:time";

const lines: string[] = [];

export async function run(): Promise<string> {
  const folder = await tempDir("rt-stat-");
  const file = path.join(folder.path, "a.txt");
  await writeFile(file, "seven..", { mode: 0o640 });

  const info = await stat(file);
  lines.push(`${info.size} ${info.kind} ${(info.mode & 0o777).toString(8)} ${info.nlink}`);
  lines.push(`${info.uid >= 0} ${info.gid >= 0} ${info.ino > 0} ${info.dev > 0}`);
  lines.push(`${info.mtime.epochSeconds > 1_700_000_000} ${info.ctime.epochSeconds > 1_700_000_000}`);

  await utimes(file, Timestamp.fromEpochSeconds(1_000_000_000), Timestamp.fromEpochMillis(-1500));
  const moved = await stat(file);
  lines.push(`${moved.atime.epochNanos} ${moved.mtime.epochNanos}`);

  const link = path.join(folder.path, "link");
  await symlink("a.txt", link);
  lines.push(`${(await stat(link)).kind} ${(await lstat(link)).kind} ${(await lstat(link)).size}`);
  await mkdir(path.join(folder.path, "d"));
  lines.push(`${(await stat(path.join(folder.path, "d"))).kind}`);

  {
    await using handle = await open(file, "r+");
    await handle.truncate(3);
    const seen = await handle.stat();
    lines.push(`${seen.size} ${seen.ino === info.ino}`);
  }

  await remove(file);
  try {
    await stat(link);
  } catch (error) {
    lines.push(`${error instanceof Error ? error.name : "no error"}`);
  }
  lines.push(`${(await lstat(link)).kind}`);
  await folder[Symbol.asyncDispose]();
  return lines.join("\n");
}
