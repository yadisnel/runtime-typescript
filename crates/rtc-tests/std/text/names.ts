import { camelCase, kebabCase, pascalCase, slugify, snakeCase, titleCase } from "rt:text";

export function run(): string {
  const names = [
    "parseHTTPRequest",
    "parse_http-request",
    "Parse HTTP request",
    "utf8Decode2Bytes",
    "ÁrbolGrande",
    "",
    "__a__B",
    "&\u{301}on\u{303}e",
  ];
  return [
    names.map(camelCase).join(" "),
    names.map(pascalCase).join(" "),
    names.map(snakeCase).join(" "),
    names.map(kebabCase).join(" "),
    `${titleCase("el SEÑOR de los anillos")} ${titleCase("istanbul", "tr")}`,
    slugify("¡Árbol  de Navidad, 2026!"),
    slugify("Straße Æther Łódź"),
    `${slugify("Größe über alles", { locale: "de-DE" })} ${slugify("Größe")}`,
    `${slugify("Ελληνική Δημοκρατία")} ${slugify("Съешь ещё этих мягких")} ${slugify("Її щастя")}`,
    `${slugify("Éa Щит Б", { lower: false, separator: "_" })} [${slugify("日本")}]`,
    `${slugify("one two three", { maxLength: 8 })} ${slugify("one two three", { maxLength: 7 })} [${slugify("a", { maxLength: 0 })}]`,
  ].join("\n");
}
