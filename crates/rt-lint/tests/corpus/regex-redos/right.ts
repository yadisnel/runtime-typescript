import { re, Regex } from "rt:text";
export const a = /^a+$/;
export const b = /^(?:K|k)+$/;
export const c = /(a+)+/;
export const d = re`^(a+)+$`;
export const e = Regex.compile("^(a|aa)+$");
export const f = /^(?:\d{4}-?)+$/;
export const g = (pattern: string) => new RegExp(pattern);
