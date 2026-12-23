// A literal that lacks a property of the one beside it fits where the property is optional; one that has it as
// `undefined` does not, with `exactOptionalPropertyTypes`.
const mixed = [{ n: 1 }, {}];
const fits: { n?: number }[] = mixed;
const needed: { n: number }[] = mixed;
const written: { n?: undefined }[] = [{}];
const refused: { n?: number }[] = written;
const text: { n?: string }[] = mixed;
const cast = [{ n: 1 }, {}] as { n?: number }[];
const wrong = [{ n: "a" }] as { n?: number }[];
const first: number | undefined = mixed[0]!.n;
