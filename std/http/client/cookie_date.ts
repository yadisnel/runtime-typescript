// The dates of the cookies (RFC 6265, section 5.1.1), which servers write in many forms.

const MONTHS = "janfebmaraprmayjunjulaugsepoctnovdec";
const FIRST_YEAR = 1601;

function isDigit(sign: string): boolean {
  return sign >= "0" && sign <= "9";
}

/** Whether `sign` is between two parts of a date: any sign but a letter, a digit, `:` or one that is not ASCII. */
function isBetween(sign: string): boolean {
  const isLetter = (sign >= "a" && sign <= "z") || (sign >= "A" && sign <= "Z");
  return !(isLetter || isDigit(sign) || sign === ":" || sign === "\0" || sign > "~");
}

function partsOf(text: string): string[] {
  const parts: string[] = [];
  let part = "";
  for (let at: i32 = 0; at < text.length; at += 1) {
    const sign = text.charAt(at);
    if (!isBetween(sign)) {
      part += sign;
    } else if (part !== "") {
      parts.push(part);
      part = "";
    }
  }
  return part === "" ? parts : [...parts, part];
}

/** The number that starts `part`, of `least` to `most` digits, or nothing. */
function numberOf(part: string, least: i32, most: i32): number | undefined {
  let digits: i32 = 0;
  while (digits < part.length && isDigit(part.charAt(digits))) {
    digits += 1;
  }
  return digits >= least && digits <= most ? Number(part.slice(0, digits)) : undefined;
}

/** The hours, the minutes and the seconds of `1:02:03`, which may have something behind. */
function timeOf(part: string): number[] | undefined {
  const fields = part.split(":");
  if (fields.length < 3) {
    return undefined;
  }
  const found: number[] = [];
  for (const [at, field] of fields.slice(0, 3).entries()) {
    const value = numberOf(field, 1, 2);
    // Only the last one may have something behind it.
    if (
      value === undefined || (at < 2 && field.length > 2) || (at < 2 && !isDigit(field.slice(-1)))
    ) {
      return undefined;
    }
    found.push(value);
  }
  return found;
}

function monthOf(part: string): number | undefined {
  const at = part.length < 3 ? -1 : MONTHS.indexOf(part.slice(0, 3).toLowerCase());
  return at >= 0 && at % 3 === 0 ? at / 3 : undefined;
}

function fullYear(year: number): number {
  if (year >= 70 && year <= 99) {
    return year + 1900;
  }
  return year <= 69 ? year + 2000 : year;
}

/** The milliseconds of a date, or nothing when the text has none. */
export function cookieDate(text: string): number | undefined {
  let time: number[] | undefined;
  let day: number | undefined;
  let month: number | undefined;
  let year: number | undefined;
  for (const part of partsOf(text)) {
    if (time === undefined) {
      time = timeOf(part);
      if (time !== undefined) {
        continue;
      }
    }
    if (day === undefined) {
      day = numberOf(part, 1, 2);
      if (day !== undefined) {
        continue;
      }
    }
    if (month === undefined) {
      month = monthOf(part);
      if (month !== undefined) {
        continue;
      }
    }
    year ??= numberOf(part, 2, 4);
  }
  if (time === undefined || day === undefined || month === undefined || year === undefined) {
    return undefined;
  }
  const [hours = 0, minutes = 0, seconds = 0] = time;
  const whole = fullYear(year);
  if (whole < FIRST_YEAR || hours > 23 || minutes > 59 || seconds > 59) {
    return undefined;
  }
  const date = new Date(Date.UTC(whole, month, day, hours, minutes, seconds));
  // The 31st of a month of 30 days is no date.
  return date.getUTCDate() === day ? date.getTime() : undefined;
}
