import { formatHttpDate, parseHttpDate, parseRfc2822, Timestamp } from "rt:time";

// The dates of HTTP and of mail, with the examples of RFC 9110 and of the appendix A of RFC 5322.

function failure(run: () => Timestamp): string {
  try {
    return run().toString();
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code ?? ""}` : "";
  }
}

export function run(): string {
  const lines: string[] = [];
  const t = Timestamp.parse("1994-11-06T08:49:37.9Z");
  lines.push(formatHttpDate(t), formatHttpDate(t), formatHttpDate(Timestamp.fromEpochSeconds(0)));
  lines.push(formatHttpDate(Timestamp.fromEpochSeconds(-1)));
  const web = [
    "Sun, 06 Nov 1994 08:49:37 GMT",
    "Sunday, 06-Nov-94 08:49:37 GMT",
    "Sun Nov  6 08:49:37 1994",
    "Sun Nov 16 08:49:37 1994",
    "Friday, 01-Jan-76 00:00:00 GMT",
    "Friday, 01-Jan-77 00:00:00 GMT",
    "Sat, 31 Dec 2016 23:59:60 GMT",
    "Sun, 06 Nov 1994 08:49:37 UTC",
    "Sun, 6 Nov 1994 08:49:37 GMT",
    "Sun, 31 Feb 1994 08:49:37 GMT",
    "Sun,06 Nov 1994 08:49:37 GMT",
    "Sunday 06-Nov-94 08:49:37 GMT",
    "Foo, 06 Nov 1994 08:49:37 GMT",
    "Sun Foo  6 08:49:37 1994",
    "Sun Nov  6 08:49 1994",
    "Sun, 06 Nov 1994 08:49:37 GMT ",
    "",
  ];
  lines.push(...web.map((text) => failure(() => parseHttpDate(text))));
  const mail = [
    "Fri, 21 Nov 1997 09:55:06 -0600",
    "Tue, 1 Jul 2003 10:52:37 +0200",
    "Thu,\r\n  13\r\n    Feb\r\n 1969\r\n 23:32\r\n -0330 (Newfoundland Time)",
    "21 Nov 97 09:55:06 GMT",
    "21 Nov 03 09:55 EST",
    "21 Nov 103 09:55 PDT",
    "21 Nov 1997 09:55 Z",
    "(a (b) \\) c) 21 Nov 1997 09:55 UT",
    "21 Nov 1997 09:55:06",
    "21 Nov 1997 25:55:06 GMT",
    "Fri 21 Nov 1997 09:55:06 GMT",
    "21 Nov 1997 09:55 (open",
    "21 Nov 1997 09:55 J",
    "21 Nov 1997 09:55 +01",
    "31 Feb 1997 09:55 GMT",
    "21 Nov 0097 09:55 GMT",
    "Fri, 21 Nov 1997 09(comment):   55  :  06 -0600",
    "21 Nov 1997 09::55 GMT",
  ];
  lines.push(...mail.map((text) => failure(() => parseRfc2822(text))));
  return lines.join("\n");
}
