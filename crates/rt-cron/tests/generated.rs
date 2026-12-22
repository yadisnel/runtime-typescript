//! Generated schedules against the definition, minute by minute, on nights when the clock of a zone changes; and
//! damaged text, which is read or refused without a panic.

use rt_cron::Schedule;
use rt_tz::Zone;

const MINUTE: i64 = 60;
const DAY: i64 = 86_400;

/// A generator for repeatable tests (`SplitMix64`).
struct Random(u64);

impl Random {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % limit
    }
}

/// The values that a field takes: all of them, or a few.
fn field(random: &mut Random, min: u64, max: u64, all: bool) -> Vec<i64> {
    let picked = if all { max + 1 } else { 1 + random.below(3) };
    let values: Vec<u64> =
        if all { (min..=max).collect() } else { (0..picked).map(|_| min + random.below(max - min + 1)).collect() };
    values.into_iter().map(|v| i64::try_from(v).expect("small")).collect()
}

fn text(values: &[i64], all: bool) -> String {
    if all { "*".to_owned() } else { values.iter().map(ToString::to_string).collect::<Vec<_>>().join(",") }
}

/// Whether local time `local` is one of the hours and minutes.
fn matches(local: i64, minutes: &[i64], hours: &[i64]) -> bool {
    let minute_of_day = local.rem_euclid(DAY) / MINUTE;
    minutes.contains(&(minute_of_day % 60)) && hours.contains(&(minute_of_day / 60))
}

/// The first run after `after` in the next three days, by its definition.
fn expected(zone: &Zone, after: i64, minutes: &[i64], hours: &[i64], every_hour: bool) -> Option<i64> {
    let offset = |t: i64| i64::from(zone.at(t).offset);
    let first = after.div_euclid(MINUTE) * MINUTE + MINUTE;
    (0..3 * DAY / MINUTE).map(|i| first + i * MINUTE).find(|&t| {
        let local = t + offset(t);
        let repeated = || {
            (1..=26 * 60).any(|back| {
                let earlier = t - back * MINUTE;
                earlier + offset(earlier) == local
            })
        };
        let jumped = t - MINUTE + offset(t - MINUTE) + MINUTE;
        let in_jump = (0..(local - jumped).max(0) / MINUTE).any(|i| matches(jumped + i * MINUTE, minutes, hours));
        matches(local, minutes, hours) && (every_hour || !repeated()) || in_jump && !every_hour
    })
}

#[test]
fn the_next_run_is_the_one_of_the_definition() {
    // One hour, half an hour, a quarter and a whole day.
    let nights = [
        ("Europe/Madrid", 1_774_746_000),
        ("Europe/Madrid", 1_792_890_000),
        ("America/New_York", 1_793_512_800),
        ("Australia/Lord_Howe", 1_775_314_800),
        ("Australia/Lord_Howe", 1_791_041_400),
        ("Asia/Kathmandu", 504_901_800),
        ("Pacific/Apia", 1_325_239_200),
    ];
    let mut random = Random(44);
    for (name, change) in nights {
        let zone = Zone::named(name).expect("a zone");
        assert_ne!(zone.at(change - 1).offset, zone.at(change).offset, "{name}");
        for _ in 0..60 {
            let (all_minutes, every_hour) = (random.below(4) == 0, random.below(3) == 0);
            let minutes = field(&mut random, 0, 59, all_minutes);
            let hours = if every_hour || random.below(2) == 0 {
                field(&mut random, 0, 23, every_hour)
            } else {
                field(&mut random, 0, 4, false)
            };
            let expression = format!("{} {} * * *", text(&minutes, all_minutes), text(&hours, every_hour));
            let schedule = Schedule::parse(&expression).expect("a schedule");
            let mut after = change - 30 * 3600 + i64::try_from(random.below(30 * 3600)).expect("small");
            for _ in 0..4 {
                let wanted = expected(&zone, after, &minutes, &hours, every_hour);
                assert_eq!(schedule.next_after(&zone, after), wanted, "{expression} in {name} after {after}");
                after = wanted.expect("a run in three days");
            }
        }
    }
}

#[test]
fn damaged_text_is_read_or_refused() {
    let alphabet: Vec<char> = "0123456789*/,-+ @JANMONsun\tñ9".chars().collect();
    let zone = Zone::named("Europe/Madrid").expect("a zone");
    let mut random = Random(5);
    let mut read = 0;
    for _ in 0..20_000 {
        let mut text: Vec<char> = "*/5 1-20/3 1,15 JAN-DEC MON".chars().collect();
        for _ in 0..=random.below(2) {
            let at = usize::try_from(random.below(text.len() as u64)).expect("small");
            let new = alphabet[usize::try_from(random.below(alphabet.len() as u64)).expect("small")];
            match random.below(3) {
                0 => text[at] = new,
                1 => text.insert(at, new),
                _ => {
                    text.remove(at);
                }
            }
        }
        if let Ok(schedule) = Schedule::parse(&text.into_iter().collect::<String>()) {
            read += 1;
            assert!(schedule.next_after(&zone, 0).is_none_or(|next| next > 0));
        }
    }
    assert!(read > 1000, "{read}");
}
