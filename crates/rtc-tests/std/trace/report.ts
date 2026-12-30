// Where the errors of a program go by the DSN of a project of Sentry (053 `reportTo`).
import { ofSentry } from "rt:trace/report";

export async function run(): Promise<string> {
  const lines: string[] = [];
  for (const dsn of [
    "https://abc@o1.ingest.example/42",
    "http://abc@tracker.example:8080/under/a/path/7",
    "https://abc@tracker.example/",
    "https://tracker.example/42",
  ]) {
    try {
      const { url, headers } = ofSentry(new URL(dsn));
      lines.push(`${url.href} ${headers.get("x-sentry-auth")}`);
    } catch (error) {
      lines.push(error instanceof Error ? `${error.code} ${error.message}` : "another value");
    }
  }
  return lines.join("\n");
}
