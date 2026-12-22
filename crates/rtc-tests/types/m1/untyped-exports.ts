// A variable another module or the program around may assign needs a type: nothing follows its assignments.
export let width;
width = 1;
export let height; height = 2;
export const area = () => height;
export const label: string = height;
export let depth = 3;
declare let shade;
declare const tint;
declare let tone: string, hue;
export const all = [width, depth, shade, tint, tone, hue];
let inner; inner = 1; export { inner };
export const read = () => inner;
