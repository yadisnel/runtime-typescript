// `rt:text` (025): Unicode, names, slugs, the layout of a text and its distance to another.

export { type Formattable, StringBuilder } from "./builder.ts";
export { camelCase, kebabCase, pascalCase, snakeCase, titleCase } from "./case.ts";
export { levenshtein, similarity } from "./distance.ts";
export { format, formatTo } from "./format.ts";
export { escapeHtml, unescapeHtml } from "./html.ts";
export { dedent, indent, shorten, wrap, type WrapOptions } from "./layout.ts";
export { re, Regex, type RegexMatch } from "./regex.ts";
export { type SlugOptions, slugify } from "./slug.ts";
export { Template } from "./template.ts";
export {
  caseFold,
  codePoints,
  displayWidth,
  equalsIgnoreCase,
  graphemeCount,
  graphemes,
  isNormalized,
  normalize,
  words,
} from "./unicode.ts";
