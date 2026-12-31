// The values that nobody sees: the settings that `rt:config` reads as secrets. The log writes `***` in their place.

/** What takes the place of a secret. */
export const MASK = "***";

/** The letters of a secret that is looked for inside of a text. */
const SHORTEST = 4;
const secrets = new Set<string>();

/** Notes a value that no log has to show. */
export function remember(secret: string): void {
  if (secret !== "") {
    secrets.add(secret);
  }
}

/** A text with `***` in the place of each secret, the longest ones first. A short one is looked for only as the whole text: a
 * `1` is in many texts that have no secret. */
export function masked(text: string): string {
  if (secrets.size === 0) {
    return text;
  }
  if (secrets.has(text)) {
    return MASK;
  }
  const longest = [...secrets]
    .filter((secret) => secret.length >= SHORTEST)
    .sort((a, b) => b.length - a.length);
  return longest.reduce((shown, secret) => shown.replaceAll(secret, MASK), text);
}
