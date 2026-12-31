// What a native function makes holds others made with it: one of them that is kept keeps them all.
declare function textSegments(text: string, granularity: number): string[];
let kept: string[] = [];
// The server calls it for each request.
export function fetch(): number {
  const read = textSegments("a b", 1);
  const words = textSegments("c d", 1);
  kept = [words[0]!];
  const text = read[0]!;
  return text.length + kept.length;
}
