// A key that is a text where only numbers have an index signature.
declare const places: ArrayLike<string>;
declare const list: ArrayLike<number>;
declare const name: string;

export const byText = places[name];
export const byName = list["first"];
export const length: number = list["length"];
export const negative: string | undefined = places["-1"];
export const both: string | undefined = places[name.length > 1 ? "0" : "1"];
