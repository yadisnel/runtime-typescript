// `Intl.Segmenter` (019 FR-014): where a text breaks, and what each segment says of itself.
export function run(): string {
  const out: string[] = [];
  const show = (data: Intl.SegmentData | undefined): string =>
    data === undefined ? "none" : `${data.index}:${data.segment}:${data.isWordLike}`;

  const graphemes = new Intl.Segmenter("es");
  const text = "ae\u0301👨‍👩‍👧🇪🇸!";
  const segments = graphemes.segment(text);
  out.push([...segments].map(show).join(" "));
  for (const at of [0, 1, 2, 3, 10, 11, 15, 16, 99, -1, 1.9, Number.NaN]) {
    out.push(`${at} ${show(segments.containing(at))}`);
  }
  out.push(show(segments.containing()), `${segments.containing(2)?.input === text}`);
  const first = segments.containing(0);
  out.push(`${first !== undefined && "isWordLike" in first}`);

  const words = new Intl.Segmenter(["qq", "en-US"], { granularity: "word" });
  const said = "Can't pay 3.5 €, a_b — 50% _ __ ok";
  out.push([...words.segment(said)].map(show).join("|"));
  let count = 0;
  for (const { isWordLike } of words.segment(said)) {
    count += isWordLike === true ? 1 : 0;
  }
  out.push(`${count}`);

  const sentences = new Intl.Segmenter("es", { granularity: "sentence" });
  out.push([...sentences.segment("Hola. ¿Qué tal? Sr. Pérez vino a las 3.5. Fin")].map(show).join("|"));

  const walk = words.segment("a b")[Symbol.iterator]();
  const one = walk.next();
  out.push(one.done === true ? "done" : one.value.segment);
  out.push([...walk].map((data) => data.segment).join("|"), `${walk.next().done}`);
  out.push(`${[...graphemes.segment("")].length} ${show(graphemes.segment("").containing(0))}`);

  const resolved = words.resolvedOptions();
  out.push(`${resolved.locale} ${resolved.granularity} ${graphemes.resolvedOptions().granularity}`);
  out.push(Intl.Segmenter.supportedLocalesOf(["es", "qq"]).join());
  try {
    new Intl.Segmenter("es_ES");
  } catch (error) {
    out.push(error instanceof RangeError ? "RangeError" : "other");
  }
  return out.join("\n");
}
