import { Bytes } from "rt:bytes";

export const greeting: string = Bytes.from("hello").toBase64();
export const other: string = Bytes.from("hello").toHex();
