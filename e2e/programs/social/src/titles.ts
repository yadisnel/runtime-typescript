/** The titles of the pages by their name. */
const TITLES = new Map([
  ["latin", "The quick fox, 2027"],
  ["arabic", "مرحبا بالعالم"],
  ["chinese", "你好你好"],
]);

/** The title of a page. One without its own has the three scripts. */
export function titleOf(name: string): string {
  return TITLES.get(name) ?? "Hello مرحبا 你好";
}
