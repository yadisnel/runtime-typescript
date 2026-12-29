// The questions to a person in a terminal (039 FR-006).
// @terminal: 80
// @env: TERM=dumb
// @input: Ana
// @input:
// @input: 1
// @input: 12
// @input: secret word
// @input: maybe
// @input: YES
// @input:
// @input: 9
// @input: 2
// @input: large
// @input:
// @exits: 0

import { exit, prompt } from "rt:cli";

export async function run(): Promise<string> {
  const said = [
    await prompt.text("Name"),
    await prompt.text("Country", { default: "ES" }),
    await prompt.text("Age", { validate: (s) => (s.length < 2 ? "Too short." : null) }),
    await prompt.password("Password"),
    String(await prompt.confirm("Sure?")),
    String(await prompt.confirm("Again?", { default: false })),
    await prompt.select("Size", ["small", "medium", "large"]),
    await prompt.select("Size", ["small", "medium", "large"]),
    await prompt.select("Size", ["small", "medium", "large"], { default: "medium" }),
  ];
  console.log(said.join(","));
  try {
    await prompt.text("More");
  } catch (error) {
    console.log(error instanceof Error ? `${String(error.code)}: ${error.message}` : "");
  }
  return exit();
}
