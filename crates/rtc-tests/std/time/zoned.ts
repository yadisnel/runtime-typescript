import {
  Duration,
  PlainDate,
  PlainDateTime,
  PlainTime,
  Timestamp,
  TimeZone,
  ZonedDateTime,
} from "rt:time";

// Dates with a zone: the first lines are what Python's `zoneinfo` gives, and the rest is of Temporal.

const CASES: readonly (readonly [string, i64])[] = [
  ["America/New_York", 328406205],
  ["Asia/Kathmandu", 366950711],
  ["UTC", 1906717299],
  ["America/New_York", 968618710],
  ["UTC", 686143799],
  ["UTC", 1035849793],
  ["Pacific/Apia", 860938194],
  ["Pacific/Apia", 1820263140],
  ["America/New_York", 708428262],
  ["Asia/Kathmandu", 1695122972],
  ["UTC", 734484060],
  ["Europe/Dublin", 1236629269],
  ["UTC", 804927955],
  ["UTC", 190386947],
  ["Africa/Casablanca", 1912115233],
  ["America/New_York", 1383135136],
  ["Pacific/Apia", 624514137],
  ["Pacific/Apia", 1835403082],
  ["Asia/Tehran", 2057864884],
  ["Australia/Lord_Howe", 1579968147],
  ["America/New_York", 859680820],
  ["Asia/Kathmandu", 1940531479],
  ["Europe/Madrid", 285609367],
  ["America/Sao_Paulo", 1034273965],
  ["Asia/Kathmandu", 47086179],
  ["Australia/Lord_Howe", 1324087965],
  ["Europe/Dublin", 1022544221],
  ["Europe/Madrid", 996258349],
  ["Europe/Madrid", 519306083],
  ["America/New_York", 263676813],
  ["Pacific/Apia", 77922467],
  ["Europe/Madrid", 1547896110],
  ["America/Sao_Paulo", 1038427154],
  ["Africa/Casablanca", 700473475],
  ["Pacific/Apia", 763604339],
  ["Asia/Kathmandu", 1662421000],
  ["Europe/Madrid", 2078448624],
  ["Africa/Casablanca", 1481203453],
  ["Europe/Dublin", 1635316512],
  ["Asia/Kathmandu", 52509438],
  ["Africa/Casablanca", 1091369762],
  ["America/New_York", 256413579],
  ["Africa/Casablanca", 160874034],
  ["America/New_York", 1296079994],
  ["Asia/Kathmandu", 1221325310],
  ["Australia/Lord_Howe", 1171863363],
  ["America/Sao_Paulo", 1465757158],
  ["Asia/Tehran", 868077415],
  ["Asia/Tehran", 2029917431],
  ["UTC", 2030407713],
  ["Australia/Lord_Howe", 475577000],
  ["Africa/Casablanca", 833869005],
  ["Europe/Dublin", 540979210],
  ["Asia/Kathmandu", 833078668],
  ["Europe/Madrid", 588863641],
  ["Asia/Tehran", 1095429967],
  ["Asia/Kathmandu", 799214541],
  ["Africa/Casablanca", 1388498070],
  ["America/Sao_Paulo", 593732426],
  ["Europe/Dublin", 798162512],
];

function failure(run: () => ZonedDateTime | TimeZone): string {
  try {
    const made = run();
    return made instanceof TimeZone ? made.id : made.toString();
  } catch (error) {
    return error instanceof Error ? `${error.name} ${error.code ?? ""}: ${error.message}` : "";
  }
}

const WAYS = ["compatible", "earlier", "later", "reject"] as const;

export function run(): string {
  const lines: string[] = [];
  for (const [zone, second] of CASES) {
    const at = Timestamp.fromEpochSeconds(second).toZoned(zone);
    const again = ZonedDateTime.parse(at.toString());
    lines.push(`${at} ${at.offsetSeconds} ${again.timestamp.epochSeconds}`);
  }
  const start = ZonedDateTime.parse("2026-03-28T10:00[Europe/Madrid]");
  const next = start.add({ days: 1 });
  lines.push(`${next} ${start.timestamp.until(next.timestamp)} ${start.add({ hours: 24 })}`);
  lines.push(
    `${start.add({ months: 1, hours: 1 })} ${start.add({ years: -1, minutes: -30, seconds: 5 })}`,
  );
  // Some days later at the same time, which the clocks may jump over or show twice.
  const moves: [string, i32, i32][] = [
    ["2026-03-28T02:30[Europe/Madrid]", 1, 0],
    ["2026-10-24T02:30[Europe/Madrid]", 1, 0],
    ["2026-10-26T02:30[Europe/Madrid]", -1, 1],
    ["1969-12-31T23:59:59.5[UTC]", 1, 0],
    ["2026-01-01T00:00[UTC]", 200_000_000, 0],
  ];
  lines.push(
    ...moves.map(([text, days, hours]) =>
      failure(() => ZonedDateTime.parse(text).add({ days, hours }))),
  );
  for (const text of ["2026-03-29T02:30", "2026-10-25T02:30", "2026-06-01T12:00"]) {
    const local = PlainDateTime.parse(text);
    lines.push(...WAYS.map((way) => failure(() => local.toZoned("Europe/Madrid", way))));
  }
  // The clocks of Beirut and of Havana jump over midnight, and those of Apia over a whole day.
  lines.push(
    `${new PlainDate(2024, 3, 31).toZoned("Asia/Beirut")} ${new PlainDate(2024, 3, 10).toZoned("America/Havana")}`,
  );
  lines.push(`${new PlainDate(2011, 12, 30).toZoned("Pacific/Apia")} ${next.startOfDay()}`);
  lines.push(`${new PlainDate(2026, 3, 29).toZoned("Europe/Madrid", new PlainTime(2, 30))}`);
  const texts = [
    "2026-10-25T02:30+02:00[Europe/Madrid]",
    "2026-10-25T02:30+01:00[Europe/Madrid]",
    "2026-10-25T02:30Z[Europe/Madrid]",
    "2026-10-25T02:30+03:00[Europe/Madrid]",
    "1890-01-01T00:00-00:15[Europe/Madrid]",
    "1890-01-01T00:00-00:14:44[Europe/Madrid]",
    "1890-01-01T00:00-00:15:00[Europe/Madrid]",
    "2026-01-01T00:00:00.5[!Asia/Tokyo][u-ca=iso8601]",
    "2026-01-01T00:00[Asia/Tokyo][!u-ca=hebrew]",
    "2026-01-01T00:00",
    "2026-01-01T00:00[Asia/Tokyo",
    "2026-01-01[Asia/Tokyo]",
    "2026-01-01T00:00[Mars/Base]",
    "2026-01-01T00:00[Asia/Tokyo] ",
  ];
  lines.push(...texts.map((text) => failure(() => ZonedDateTime.parse(text))));
  lines.push(
    `${TimeZone.of("europe/MADRID").id} ${ZonedDateTime.parse("2026-01-01T00:00[asia/tokyo]").toString()}`,
    `${TimeZone.UTC.id} ${TimeZone.system().id}`,
  );
  const ids = TimeZone.ids();
  lines.push(`${ids.length > 500} ${ids[0]} ${ids.includes("Europe/Madrid")}`);
  const madrid = TimeZone.of("Europe/Madrid");
  const from = Timestamp.parse("2026-03-29T01:00:00Z");
  lines.push(madrid.transitions(from, Timestamp.parse("2027-03-28T01:00:00Z")).join(" "));
  lines.push(
    madrid
      .transitions(from.add(Duration.nanos(1)), Timestamp.parse("2027-03-28T01:00:00.5Z"))
      .join(" "),
  );
  lines.push(
    `${madrid.offsetAt(from)} ${madrid.offsetAt(from.sub(Duration.nanos(1)))} ${TimeZone.UTC.transitions(from, from).length}`,
  );
  const tokyo = start.withZone("Asia/Tokyo");
  lines.push(
    `${tokyo} ${tokyo.compare(start)} ${tokyo.compare(next)} ${tokyo.zone.id} ${tokyo.dateTime}`,
  );
  lines.push(
    start.format("yyyy-MM-dd HH:mm XXX VV"),
    Timestamp.fromEpochSeconds(0).toZoned("UTC").format("XXX"),
  );
  lines.push(start.toHttpDate(), JSON.stringify([start]));
  return lines.join("\n");
}
