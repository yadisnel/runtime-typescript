import { Buffer as Bytes } from "node:buffer";

export const greeting: string = Bytes.from("hello").toString("base64");
export const other: string = Buffer.from("hello").toString("hex");
