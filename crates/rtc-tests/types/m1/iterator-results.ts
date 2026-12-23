// The truth of `done` tells what the result of an iterator holds, as its comparison with `true` does.
declare const words: Iterator<{ text: string }>;
const first = words.next();
if (!first.done) { const wrong: boolean = first.value; console.log(wrong); }
if (first.done !== true) { const wrong: boolean = first.value; console.log(wrong); }
const wrongChoice: boolean = first.done ? true : first.value;
for (let step = words.next(); !step.done; step = words.next()) { const wrong: number = step.value.text; console.log(wrong); }
declare const counted: Iterator<string, number>;
const last = counted.next();
if (last.done) { const wrong: string = last.value; console.log(wrong); } else { const wrong: number = last.value; console.log(wrong); }
console.log(wrongChoice);
export {};
