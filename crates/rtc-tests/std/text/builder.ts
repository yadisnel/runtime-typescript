import { StringBuilder } from "rt:text";

export function run(): string {
  const out = new StringBuilder(16);
  const lines = [`[${out.toString()}] ${out.length} ${out.byteLength}`];
  out.append("año ").append(3.5).append(" ").append(true).append(12n).appendLine().appendLine("日本").appendChar(128512);
  lines.push(out.toString(), `${out.length} ${out.byteLength}`);
  out.append("!");
  lines.push(`${out.toString() === out.toString()} ${out.toString().endsWith("!")} ${out.length}`);
  out.clear();
  lines.push(`[${out.append("again").toString()}] ${out.length}`);
  return lines.join("\n");
}
