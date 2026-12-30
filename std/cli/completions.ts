// The scripts that complete a command in a shell (039 FR-001).

import type { AnyCommand } from "./spec.ts";

/** What can come after a command, given the names of the commands before it. */
interface Place {
  readonly path: readonly string[];
  readonly words: readonly { readonly word: string; readonly description: string }[];
}

function placesOf(command: AnyCommand, before: readonly string[], root: AnyCommand): Place[] {
  const path = [...before, command.name];
  const words = [
    ...command.subcommands.map((sub) => ({ word: sub.name, description: sub.description })),
    ...command.options.map(({ name, field }) => ({
      word: `--${name}`,
      description: field.description ?? "",
    })),
    { word: "--help", description: "Show this help." },
    ...(
      root.version === undefined ? [] : [{ word: "--version", description: "Show the version." }]
    ),
  ];
  const known = words.filter(({ word }, at) =>
    words.findIndex((other) => other.word === word) === at);
  return [
    { path, words: known },
    ...command.subcommands.flatMap((sub) => placesOf(sub, path, root)),
  ];
}

/** A text between single quotes for a shell. */
function quoted(text: string): string {
  return `'${text.replaceAll("'", "'\\''")}'`;
}

/** The name of a function of a shell for a command. */
function functionOf(name: string): string {
  return `_${name.replaceAll(/[^A-Za-z0-9_]/g, "_")}`;
}

/** The lines of a `case` that follows the commands written: `at` is the names of those found. */
function steps(places: readonly Place[]): string[] {
  return places.filter((place) => place.path.length > 1).map((place) => {
      const [before, last] = [place.path.slice(0, -1).join(" "), place.path.at(-1) ?? ""];
      return `      ${quoted(`${before} ${last}`)}) at="$at $word" ;;`;
    });
}

function bash(name: string, places: readonly Place[]): string {
  const known = places.map((place) => {
    const words = place.words.map(({ word }) => word).join(" ");
    return `    ${quoted(place.path.join(" "))}) words=${quoted(words)} ;;`;
  });
  return `${functionOf(name)}() {
  local at=${quoted(name)} word words=''
  for word in "\${COMP_WORDS[@]:1:COMP_CWORD-1}"; do
    case "$at $word" in
${steps(places).join("\n")}
      *) ;;
    esac
  done
  case "$at" in
${known.join("\n")}
  esac
  COMPREPLY=($(compgen -W "$words" -- "\${COMP_WORDS[COMP_CWORD]}"))
}
complete -o default -F ${functionOf(name)} ${quoted(name)}
`;
}

function zsh(name: string, places: readonly Place[]): string {
  const known = places.map((place) => {
    const words = place.words.map(({ word, description }) => {
      return quoted(`${word.replaceAll(":", "\\:")}:${description.replaceAll("\n", " ")}`);
    });
    return `    ${quoted(place.path.join(" "))}) known=(${words.join(" ")}) ;;`;
  });
  return `#compdef ${name}
${functionOf(name)}() {
  local at=${quoted(name)} word
  local -a known
  for word in "\${(@)words[2,CURRENT-1]}"; do
    case "$at $word" in
${steps(places).join("\n")}
      *) ;;
    esac
  done
  case "$at" in
${known.join("\n")}
  esac
  _describe 'command' known || _files
}
compdef ${functionOf(name)} ${quoted(name)}
`;
}

function fish(name: string, places: readonly Place[]): string {
  const at = `__fish${functionOf(name)}_at`;
  const moves = places.filter((place) => place.path.length > 1).map((place) => {
      return `      case ${quoted(place.path.join(" "))}\n        set at "$at $word"`;
    });
  const lines = places.flatMap((place) => place.words.map(({ word, description }) => {
        const what = word.startsWith("--")
          ? `-l ${quoted(word.slice(2))}`
          : `-f -a ${quoted(word)}`;
        const condition = quoted(`test (${at}) = "${place.path.join(" ")}"`);
        return `complete -c ${quoted(name)} -n ${condition} ${what} -d ${quoted(description.replaceAll("\n", " "))}`;
      }));
  const body = moves.length === 0
    ? ""
    : `  for word in (commandline -opc)[2..-1]\n    switch "$at $word"\n${moves.join("\n")}\n    end\n  end\n`;
  return `function ${at}
  set -l at ${quoted(name)}
${body}  echo $at
end
${lines.join("\n")}
`;
}

/**
 * The script that completes `root` in a shell.
 * @example
 * ```ts
 * const greet = cli.command({ name: "greet", description: "Says hello.", run: () => {} });
 * console.log(cli.completions(greet, "bash").includes("greet")); // true
 * ```
 */
export function completions(root: AnyCommand, shell: "bash" | "zsh" | "fish"): string {
  const places = placesOf(root, [], root);
  switch (shell) {
    case "bash":
      return bash(root.name, places);
    case "zsh":
      return zsh(root.name, places);
    case "fish":
      return fish(root.name, places);
  }
}
