// What a native function makes holds others made with it: one of them that is kept keeps them all.
declare function textSegments(text: string, words: boolean): string[];
let kept: string[] = [];
export default {
  fetch(): number {
    const read = textSegments("a b", true);
    const words = textSegments("c d", true);
    kept = [words[0]!];
    const text = read[0]!;
    return text.length;
  },
};
