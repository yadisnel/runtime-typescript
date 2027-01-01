# Contract: `rt:text`

Exports of `rt:text`. `Formattable` is any primitive, numeric type or object; the text of an object is what its
`toString` gives.

### `format`

```ts
function format(template: string, ...args: Formattable[]): string;
```

Placeholders `{}` (next argument), `{0}` (by index), `{name}` (field of the last argument when it is an object), with specifiers after `:` as in Rust's `format!`: fill and alignment `<^>`, sign `+`, width, precision `.N`, kinds `x`, `X`, `o`, `b`, `e`, `?` (debug). A literal template is parsed at compile time: a placeholder without an argument is `text::format-args`.

The specifiers go in this order: `[[fill]align][+][#][0][width][.precision][kind]`. `#` puts `0x`, `0o` or `0b` before a
number in another radix, and `0` fills the width of a number with zeros after its sign. `{{` and `}}` are a brace. The
width counts code points. Numbers go to the right and the rest to the left when there is no alignment. The precision is
the decimals of a number, rounded as `toFixed` does, and the most code points of another text. A negative number in
another radix has its sign before its digits, whatever its type.

When the template is a literal or a constant and no argument is spread, the code of the call writes its parts, and the
program does not read the template. Any other template is read when the call runs. One that is malformed, or that asks for an argument or a
field that is not given, throws `SyntaxError` `ERR_FORMAT`.

### `formatTo`

```ts
function formatTo(out: StringBuilder, template: string, ...args: Formattable[]): void;
```

Appends to `out` what `format` gives for `template` and `args`.

### `StringBuilder`

```ts
constructor(capacity?: i64);
```

An empty builder. `capacity`, how many units the program expects, does not change the text nor puts a limit to it.

### `StringBuilder.prototype.append`

```ts
append(s: string | Formattable): this;
```

Adds the text of `s` at the end and gives the builder back.

### `StringBuilder.prototype.appendLine`

```ts
appendLine(s?: string): this;
```

Adds `s`, or nothing, and a `\n`.

### `StringBuilder.prototype.appendChar`

```ts
appendChar(codePoint: i32): this;
```

Adds the character of a code point. A number that is not a code point is a `RangeError`.

### `StringBuilder.prototype.length`

```ts
readonly length: i64;
```

UTF-16 length of the content.

### `StringBuilder.prototype.byteLength`

```ts
readonly byteLength: i64;
```

How many bytes the text has in UTF-8. O(n).

### `StringBuilder.prototype.clear`

```ts
clear(): void;
```

Empties the builder.

### `StringBuilder.prototype.toString`

```ts
toString(): string;
```

O(n) once; the builder is reusable.

### `re`

```ts
function re<Groups>(strings: TemplateStringsArray, ...subs: never[]): Regex<Groups>;
```

Tagged template for a regular expression compiled at build time to a DFA when the pattern allows it (no backreferences or lookaround, and tables of 256 KiB or less) and to `regress` otherwise; named groups become the typed `Groups`. Flags go after a final `/` inside the template, for example ``re`\d+/gi` ``; any other `/` is a character of the pattern.

The compiler gives `Groups` from the pattern, as an object with a property for each name: a `string` when the group takes part in every match, or else a `string | undefined`, as with ``re`(?<year>\d{4})(?<month>\d{2})?` ``. A name that is in several alternatives is one property. A type argument that is written has to take that object. A pattern with a wrong syntax is an error of `rt check`, with the number of the official compiler for a literal.

### `Regex`

```ts
private constructor();
```

A pattern with the flags of ECMAScript. It is made with `re` or with `Regex.compile`. The flag `g` changes nothing, because each method says how many matches it takes, and the object keeps no place between two calls.

```ts
interface RegexMatch<Groups> {
  readonly text: string;
  readonly index: i64;
  readonly groups: Groups;
}
```

`text` is what the pattern matched, `index` is the UTF-16 unit where it starts and `groups` has a property for each name, in the order of the pattern. A property is `undefined` when its group took no part.

A search that takes more steps than the limit throws `RangeError` `ERR_REGEX_STEPS` in any of the methods. The limit of a
search is `limits.regex_max_steps` and 16 more for each unit of the text. The searches of a method that looks for every
match have together the steps of 8 searches, and one with an automaton takes a step for each 8 characters that it reads.
The members of `RegExp` and of `String` have the same limits.

### `Regex.compile`

```ts
static compile(pattern: string, flags?: string): Regex<Record<never, never>>;
```

The pattern of a text that is known when the program runs. A pattern or a flag that is not valid throws `SyntaxError` `ERR_REGEX_SYNTAX`. The matches have no groups in `groups`, and `replace` and `split` do take them.

### `Regex.prototype.test`

```ts
test(s: string): boolean;
```

Whether the pattern matches somewhere in `s`.

### `Regex.prototype.find`

```ts
find(s: string, from?: i64): RegexMatch<Groups> | null;
```

The first match from the UTF-16 unit `from` on, 0 by default, or `null`. A negative `from` is 0.

### `Regex.prototype.findAll`

```ts
findAll(s: string): IteratorObject<RegexMatch<Groups>>;
```

Every match in order. After an empty match the search goes on at the next unit, or at the next code point with the flag `u` or `v`.

### `Regex.prototype.captures`

```ts
captures(s: string): Groups | null;
```

The groups of the first match, or `null` when there is none.

### `Regex.prototype.replace`

```ts
replace(s: string, by: string | ((m: RegexMatch<Groups>) => string)): string;
```

`s` with `by` in place of its first match. A text may have `$1`, `$<name>`, `$&`, `` $` ``, `$'` and `$$`, as in `String.prototype.replace`. A function receives the match.

### `Regex.prototype.replaceAll`

```ts
replaceAll(s: string, by: string | ((m: RegexMatch<Groups>) => string)): string;
```

The same for every match.

### `Regex.prototype.split`

```ts
split(s: string, limit?: i64): string[];
```

The texts between the matches, and after each one the groups of its match, as `String.prototype.split` gives them. A group that took no part gives an empty text. With `limit` the list has at most that many texts; a negative one is no limit.

### `Regex.prototype.source`

```ts
readonly source: string;
```

The pattern, without the flags that follow the last `/` of a template.

### `Regex.prototype.flags`

```ts
readonly flags: string;
```

The flags as they were written.

### `graphemes`

```ts
function graphemes(s: string): IteratorObject<string>;
```

UAX #29 extended grapheme clusters.

### `graphemeCount`

```ts
function graphemeCount(s: string): i64;
```

How many extended grapheme clusters `s` has: `graphemes(s)` without their texts.

### `codePoints`

```ts
function codePoints(s: string): IteratorObject<i32>;
```

The code points of `s` in order. A surrogate without its pair is one of them.

### `words`

```ts
function words(s: string, locale?: string): IteratorObject<string>;
```

UAX #29 word boundaries with the data of `rt-cldr`.

### `displayWidth`

```ts
function displayWidth(s: string): i64;
```

UAX #11 East Asian width, emoji as 2.

### `normalize`

```ts
function normalize(s: string, form: "NFC" | "NFD" | "NFKC" | "NFKD"): string;
```

The text of `s` in the normal form `form` (UAX #15).

### `isNormalized`

```ts
function isNormalized(s: string, form: "NFC" | "NFD" | "NFKC" | "NFKD"): boolean;
```

Whether `normalize(s, form)` is `s`.

### `caseFold`

```ts
function caseFold(s: string): string;
```

Unicode full case folding for case-insensitive comparison.

### `equalsIgnoreCase`

```ts
function equalsIgnoreCase(a: string, b: string): boolean;
```

Whether both texts have the same `caseFold`: `Straße` and `STRASSE` are equal.

### `slugify`

```ts
function slugify(s: string, options?: { separator?: string; lower?: boolean; maxLength?: i64; locale?: string }): string;
```

Transliterates Latin, Greek and Cyrillic letters to ASCII (`Árbol` becomes `arbol`), drops other symbols, collapses separators.

### `camelCase`

```ts
function camelCase(s: string): string;
```

The words of `s` joined `likeThis`. A word ends at what is no letter, number or mark, and before a capital that follows a
small letter or a number. Of several capitals together the last one starts a word when a small letter follows it: `HTTPRequest`
has two words.

### `pascalCase`

```ts
function pascalCase(s: string): string;
```

The words of `s` joined `LikeThis`.

### `snakeCase`

```ts
function snakeCase(s: string): string;
```

The words of `s` joined `like_this`.

### `kebabCase`

```ts
function kebabCase(s: string): string;
```

The words of `s` joined `like-this`.

### `titleCase`

```ts
function titleCase(s: string, locale?: string): string;
```

Each word of `s` with a capital and the rest in lower case, by the rules of `locale`.

### `shorten`

```ts
function shorten(s: string, maxGraphemes: i64, ellipsis?: string): string;
```

The first graphemes of `s` and then `ellipsis`, `…` unless it is given, with `maxGraphemes` graphemes in all. A text that fits stays
as it is, and an ellipsis longer than `maxGraphemes` is cut to it. Never splits a grapheme.

### `wrap`

```ts
function wrap(s: string, width: i64, options?: { indent?: string; breakWords?: boolean }): string;
```

By display width.

### `dedent`

```ts
function dedent(s: string): string;
```

`s` without the spaces and tabs that all its lines start with. A line of spaces alone becomes empty and does not count.

### `indent`

```ts
function indent(s: string, prefix: string): string;
```

`s` with `prefix` before each line that is not blank.

### `escapeHtml`

```ts
function escapeHtml(s: string): string;
```

Escapes the five HTML-significant characters.

### `unescapeHtml`

```ts
function unescapeHtml(s: string): string;
```

Every named and numeric reference of HTML.

### `levenshtein`

```ts
function levenshtein(a: string, b: string): i64;
```

On code points.

### `similarity`

```ts
function similarity(a: string, b: string): f64;
```

Normalized Jaro-Winkler.

### `Template`

```ts
private constructor();
```

`Template.compile` makes it.

### `Template.compile`

```ts
static compile<Vars extends object>(source: string): Template<Vars>;
```

Compiles a text template with `{{ name }}`, `{{#each items}}…{{/each}}`, `{{#if cond}}…{{else}}…{{/if}}` and filters `{{ value | upper }}`; with a literal or `comptime` source the template is checked against `Vars` at build time (`text::template-var`). A template that is wrong throws a `SyntaxError` `ERR_TEMPLATE`.

- A variable is a name or several with dots, `customer.name`. The first name is a field of the element of the nearest `{{#each}}` that has it, or else of `Vars`; `this` is that element, or `Vars` outside every `{{#each}}`. The fields are those that the object itself has, so a getter of its class is not one.
- `{{ value }}` writes nothing for `null`, `undefined` and a field that the object does not have.
- `{{#if value}}` tests it as the `if` of the language does.
- `{{#each items}}` goes over an array. Both blocks can have an `{{else}}`: the one of `{{#each}}` is for an array without elements, and for a value that is not an array.
- The filters are `lower`, `title`, `trim` and `upper`, applied from left to right as in `{{ name | trim | upper }}`.
- A `{{` always starts a tag, and any other brace is text.

### `Template.prototype.render`

```ts
render(vars: Vars): string;
```

Values are inserted as text; no HTML escaping (use `rt:ui` for HTML).

### `Template.prototype.renderTo`

```ts
renderTo(out: StringBuilder, vars: Vars): void;
```

Appends to `out` what `render` gives for `vars`.
