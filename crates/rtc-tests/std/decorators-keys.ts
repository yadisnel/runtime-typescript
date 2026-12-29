// @environment
// Decorated members whose names are texts, numbers, computed, private or reserved words.
const lines: string[] = [];
function say(...parts: unknown[]): void { lines.push(parts.map((part) => String(part)).join(" ")); }
function seen(_value: unknown, context: DecoratorContext): void { say("seen", context.kind, String(context.name)); }
class Keys {
  @seen "two words"(): number { return 1; }
  @seen 3(): number { return 3; }
  @seen ["computed"](): number { return 4; }
  @seen static #count = 5;
  @seen static accessor total = 6;
  @seen static get count(): number { return Keys.#count; }
  @seen delete(): string { return "deleted"; }
}
const keys = new Keys();
say(keys["two words"](), keys[3](), keys.computed(), Keys.total, Keys.count, keys.delete());
Keys.total += 4; say(Keys.total);
class Child extends Keys { @seen override delete(): string { return super.delete() + "!"; } }
say(new Child().delete(), new Child()[3]());
export function run(): string { return lines.join("\n"); }
