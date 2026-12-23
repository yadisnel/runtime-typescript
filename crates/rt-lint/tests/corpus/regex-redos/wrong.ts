import { re, Regex } from "rt:text";
const WORDS = "^(\\w+\\s?)*$";
export const a = /^(a+)+$/; // finds lint::regex-redos
export const b = /^(?:K|k)+$/i; // finds lint::regex-redos
export const c = new RegExp(WORDS, "u"); // finds lint::regex-redos
export const d = RegExp("(x+x+)+y"); // finds lint::regex-redos
export const e = re`^(?=(a+)+$)`; // finds lint::regex-redos
export const f = Regex.compile("^(a|aa)+$(?!b)"); // finds lint::regex-redos
export const g = re`^(?:K|k)+(?!\\w)$/i`; // finds lint::regex-redos
export const h = re`(?:a|b)*a(?:a|b){20}(c+)+$`; // finds lint::regex-redos
