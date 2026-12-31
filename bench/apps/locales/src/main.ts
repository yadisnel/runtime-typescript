// A program that asks for all the data of its languages: the numbers, the dates, the names and the order of the texts.
import { env } from "rt:config";

const language = env.get("LOCALE") ?? "en";
const day = new Date(0).toLocaleDateString(language, { dateStyle: "full", timeZone: "UTC" });
const price = (1234.5).toLocaleString(language, { style: "currency", currency: "EUR" });
console.log(day, price, "a".localeCompare("b", language));
