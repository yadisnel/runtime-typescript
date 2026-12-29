// The halves of a character that the concatenation of literals leaves apart stay as they are.
export function run(): string {
  const alone = "\ud83d" + "-" + "\ude00";
  const first = "a" + "\ud83d";
  const units = Array.from({ length: alone.length }, (_, at) => alone.charCodeAt(at).toString(16));
  return [units.join(" "), first.length, (first + "\ude00").codePointAt(1), ("\ud83d" + "\ude00").length, alone.isWellFormed()].join("|");
}
