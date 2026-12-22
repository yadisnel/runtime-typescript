export function run(): string {
  const lines: string[] = [];
  lines.push(`${parseInt("42px")} ${parseInt("ff", 16)} ${parseFloat(" 1.5e3x")} ${parseInt("")}`);
  lines.push([0, NaN, Infinity, -1.5].map((x) => `${isNaN(x)} ${isFinite(x)}`).join(", "));
  lines.push(`${encodeURIComponent("a b&c=ñ€😀")} ${encodeURI("https://x.es/a b?q=ñ&r=1#z")}`);
  lines.push(`${decodeURIComponent("a%20b%26c%3D%C3%B1%E2%82%AC%F0%9F%98%80")} ${decodeURI("%C3%B1%26%23%41")}`);
  lines.push(`${encodeURIComponent(1.5)} ${encodeURIComponent(true)} [${encodeURIComponent("")}]`);
  lines.push(["1.5", "2x"].map(parseFloat).join(" ") + " " + [1, NaN].filter(isFinite).length);
  const reader = { parseFloat };
  lines.push(`${reader.parseFloat("7.5kg")}`);
  return lines.join("\n");
}
