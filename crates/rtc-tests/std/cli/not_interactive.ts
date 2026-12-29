// Without a terminal nobody answers, and styles and progress are plain text (039 FR-006).
// @input: Ana
// @exits: 0

import { exit, progress, prompt, style, supportsColor } from "rt:cli";

async function codeOf(ask: () => Promise<unknown>): Promise<string> {
  try {
    await ask();
    return "answered";
  } catch (error) {
    return error instanceof Error ? String(error.code) : "";
  }
}

export async function run(): Promise<string> {
  console.log(await codeOf(() => prompt.text("Name", { default: "x" })));
  console.log(await codeOf(() => prompt.password("Password")));
  console.log(await codeOf(() => prompt.confirm("Sure?", { default: true })));
  console.log(await codeOf(() => prompt.select("Size", ["a"])));
  console.log(`${supportsColor()} ${supportsColor("stderr")} ${style.red(style.bold("plain"))}`);
  const bar = progress.bar({ total: 40, label: "Copy" });
  for (let done: i32 = 1; done <= 40; done += 1) {
    bar.update(done);
  }
  bar.finish();
  bar.finish("twice");
  const spinner = progress.spinner("Wait");
  spinner.stop("Ready");
  return exit();
}
