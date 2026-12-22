// milestone: M1
// Positions in UTF-16 units, lone surrogates, and case and normalization beyond ASCII.
const text = "a\u{1f600}ñ";
console.log(text.length, text.charCodeAt(1).toString(16), text.codePointAt(1)?.toString(16), Number.isNaN(text.charCodeAt(9)));
console.log(text.indexOf("ñ"), text.slice(3), text.at(-1), [...text].length, text.indexOf("", 9));
const lone = String.fromCharCode(0xd83d);
console.log(lone.length, lone.isWellFormed(), lone.toWellFormed().codePointAt(0)?.toString(16));
console.log((lone + String.fromCharCode(0xde00)).isWellFormed(), String.fromCodePoint(0x1f600) === lone + "\ude00");
console.log("ß".toUpperCase(), "İ".toLowerCase().length, "ΑΣ".toLowerCase(), "ABC xyz".toUpperCase());
console.log("\u00e9".normalize("NFD").length, "e\u0301".normalize().length, "ﬁ".normalize("NFKC"));
console.log(["z", "ä", "a", "Z"].sort((a, b) => a.localeCompare(b)).join(" "));
console.log("a-b-c".replace("-", "+"), "a-b-c".replaceAll("-", "$&$&"), "a1b22".replace(/\d+/g, (d) => `<${d.length}>`));
console.log("x".padStart(3, "ab"), "abc".substring(2, 0), "a,b,,c".split(",").length, "abc".split("").join("|"));
try {
  console.log("a".repeat(-1));
} catch (e) {
  console.log(e instanceof RangeError);
}
