// An array literal in a branch of `c ? a : b` is a tuple under an array pattern.
declare const isLong: boolean;
declare function filled(): [string, number];

let text = "";
let used = 0;
[text, used] = isLong ? ["a", 1] : filled();
[text, used] = (isLong ? filled() : (used > 1 ? ["b", 2] : ["c", 3]));
[text, used] = isLong ? [1, "a"] : filled();
const [name, count] = isLong ? ["a", 1] : ["b", 2];
const text2: string = name;
const used2: number = count;
const wrong: string = count;
export { text, text2, used, used2, wrong };
