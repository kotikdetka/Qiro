//! Qiro's inline answers in the composer (mokaGram `inline.*`): a draft
//! like `2+2*3`, `5 km to mi` or `18:00 msk to berlin` gets its answer
//! shown after the caret, and Tab puts it in the field.
#![deny(clippy::indexing_slicing)]

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU8, Ordering};

/// Longest draft looked at (mokaGram `kMaxLength`).
const MAX_LENGTH: usize = 256;
/// Parser limits, so a hostile draft cannot spin or recurse deep.
const MAX_OPERATIONS: u32 = 128;
const MAX_DEPTH: u32 = 32;

/// The inline switches, in `chat_prefs.json` (`chats.inline`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct InlinePrefs {
    pub enabled: bool,
    pub math: bool,
    pub units: bool,
    pub time_zones: bool,
    /// sin/cos/tan take degrees instead of radians.
    pub degrees: bool,
}

impl Default for InlinePrefs {
    fn default() -> Self {
        Self {
            enabled: true,
            math: true,
            units: true,
            time_zones: true,
            degrees: false,
        }
    }
}

static FLAGS: AtomicU8 = AtomicU8::new(0b1_1111 & !0b1_0000);

/// Make `prefs` the inline switches in force.
pub fn apply(prefs: InlinePrefs) {
    let bits = u8::from(prefs.enabled)
        | u8::from(prefs.math) << 1
        | u8::from(prefs.units) << 2
        | u8::from(prefs.time_zones) << 3
        | u8::from(prefs.degrees) << 4;
    FLAGS.store(bits, Ordering::Relaxed);
}

/// The switches in force.
pub fn current() -> InlinePrefs {
    let bits = FLAGS.load(Ordering::Relaxed);
    InlinePrefs {
        enabled: bits & 1 != 0,
        math: bits & 2 != 0,
        units: bits & 4 != 0,
        time_zones: bits & 8 != 0,
        degrees: bits & 16 != 0,
    }
}

/// The answer for a one-line draft, or `None` when it is not a sum, a
/// conversion or a time question.
pub fn evaluate(text: &str, prefs: InlinePrefs, now_unix: i64) -> Option<String> {
    if !prefs.enabled || text.len() > MAX_LENGTH || text.contains('\n') {
        return None;
    }
    let forced = text.trim().ends_with('=');
    let input = text.trim().trim_end_matches('=').trim();
    if input.is_empty() {
        return None;
    }
    if prefs.time_zones
        && let Some(answer) = time_answer(input, now_unix)
    {
        return Some(answer);
    }
    if prefs.units
        && let Some(answer) = unit_answer(input)
    {
        return Some(answer);
    }
    if !prefs.math || !(forced || looks_like_math(input)) {
        return None;
    }
    let value = Parser::new(input, prefs.degrees).parse()?;
    let shown = number(value);
    // "5" alone is not worth an answer.
    (shown != input.replace(' ', "")).then_some(shown)
}

/// An operator, or a function name: plain words and numbers are left alone.
fn looks_like_math(input: &str) -> bool {
    const FUNCTIONS: [&str; 12] = [
        "pi", "sqrt", "sin", "cos", "tan", "log", "ln", "abs", "exp", "floor", "ceil", "round",
    ];
    let lower = input.to_lowercase();
    let has_digit = lower.chars().any(|c| c.is_ascii_digit());
    let operator = lower
        .chars()
        .any(|c| matches!(c, '+' | '*' | '/' | '^' | '%' | '(' | ')' | '×' | '÷' | 'π'))
        || lower.char_indices().skip(1).any(|(at, c)| {
            c == '-'
                && lower
                    .get(..at)
                    .unwrap_or_default()
                    .trim_end()
                    .ends_with(|p: char| p.is_ascii_digit() || p == ')' || p == '.')
        });
    has_digit && (operator || FUNCTIONS.iter().any(|f| lower.contains(f)))
}

/// 12 significant digits, no trailing zeros (mokaGram's `'g', 12`).
pub fn number(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    let rounded: f64 = format!("{value:.11e}").parse().unwrap_or(value);
    let text = format!("{rounded}");
    if text.len() > 18 {
        format!("{rounded:e}")
    } else {
        text
    }
}

struct Parser {
    chars: Vec<char>,
    at: usize,
    degrees: bool,
    operations: u32,
    depth: u32,
    valid: bool,
}

impl Parser {
    fn new(text: &str, degrees: bool) -> Self {
        let text = text
            .replace('×', "*")
            .replace('÷', "/")
            .replace('−', "-")
            .replace('π', "pi")
            .replace(',', ".");
        Self {
            chars: text.to_lowercase().chars().collect(),
            at: 0,
            degrees,
            operations: 0,
            depth: 0,
            valid: true,
        }
    }

    fn parse(mut self) -> Option<f64> {
        let value = self.expression();
        self.space();
        (self.valid && self.at == self.chars.len() && value.is_finite()).then_some(value)
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn space(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.at += 1;
        }
    }

    fn eat(&mut self, c: char) -> bool {
        self.space();
        if self.peek() == Some(c) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn step(&mut self) {
        self.operations += 1;
        if self.operations > MAX_OPERATIONS {
            self.valid = false;
        }
    }

    fn expression(&mut self) -> f64 {
        let mut value = self.term();
        while self.valid {
            if self.eat('+') {
                self.step();
                value += self.term();
            } else if self.eat('-') {
                self.step();
                value -= self.term();
            } else {
                break;
            }
        }
        value
    }

    fn term(&mut self) -> f64 {
        let mut value = self.power();
        while self.valid {
            if self.eat('*') {
                self.step();
                value *= self.power();
            } else if self.eat('/') {
                self.step();
                value /= self.power();
            } else if self.eat('%') {
                self.step();
                value %= self.power();
            } else {
                break;
            }
        }
        value
    }

    fn power(&mut self) -> f64 {
        let base = self.unary();
        if self.valid && self.eat('^') {
            self.step();
            self.depth += 1;
            if self.depth > MAX_DEPTH {
                self.valid = false;
                return 0.0;
            }
            let exponent = self.power();
            self.depth -= 1;
            return base.powf(exponent);
        }
        base
    }

    fn unary(&mut self) -> f64 {
        if self.eat('-') {
            return -self.unary();
        }
        if self.eat('+') {
            return self.unary();
        }
        self.primary()
    }

    fn primary(&mut self) -> f64 {
        self.space();
        if self.eat('(') {
            self.depth += 1;
            if self.depth > MAX_DEPTH {
                self.valid = false;
                return 0.0;
            }
            let value = self.expression();
            self.depth -= 1;
            if !self.eat(')') {
                self.valid = false;
            }
            return value;
        }
        let start = self.at;
        if self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.') {
            while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.') {
                self.at += 1;
            }
            let text: String = self
                .chars
                .get(start..self.at)
                .unwrap_or_default()
                .iter()
                .collect();
            return text.parse().unwrap_or_else(|_| {
                self.valid = false;
                0.0
            });
        }
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.at += 1;
        }
        let name: String = self
            .chars
            .get(start..self.at)
            .unwrap_or_default()
            .iter()
            .collect();
        match name.as_str() {
            "pi" => std::f64::consts::PI,
            "e" => std::f64::consts::E,
            "" => {
                self.valid = false;
                0.0
            }
            _ => {
                self.step();
                let argument = self.unary();
                let angle = if self.degrees {
                    argument.to_radians()
                } else {
                    argument
                };
                match name.as_str() {
                    "sqrt" => argument.sqrt(),
                    "sin" => angle.sin(),
                    "cos" => angle.cos(),
                    "tan" => angle.tan(),
                    "log" => argument.log10(),
                    "ln" => argument.ln(),
                    "abs" => argument.abs(),
                    "exp" => argument.exp(),
                    "floor" => argument.floor(),
                    "ceil" => argument.ceil(),
                    "round" => argument.round(),
                    _ => {
                        self.valid = false;
                        0.0
                    }
                }
            }
        }
    }
}

/// `amount unit (to|in|в|->|→) unit`, split into its three parts.
fn conversion(input: &str) -> Option<(f64, &str, &str)> {
    let words: Vec<&str> = input.split_whitespace().collect();
    let (amount, from, to) = match words.as_slice() {
        [amount_unit, joiner, to] if is_joiner(joiner) => {
            let split = amount_unit
                .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+')))?;
            (amount_unit.get(..split)?, amount_unit.get(split..)?, *to)
        }
        [amount, from, joiner, to] if is_joiner(joiner) => (*amount, *from, *to),
        _ => return None,
    };
    let amount: f64 = amount.replace(',', ".").parse().ok()?;
    amount.is_finite().then_some((amount, from, to))
}

fn is_joiner(word: &str) -> bool {
    matches!(word.to_lowercase().as_str(), "to" | "in" | "в" | "->" | "→")
}

/// One unit: its names, what it measures, its size in base units and,
/// for temperature, the offset to kelvin (mokaGram's table).
struct Unit {
    names: &'static [&'static str],
    dimension: u8,
    scale: f64,
    offset: f64,
}

const fn unit(names: &'static [&'static str], dimension: u8, scale: f64) -> Unit {
    Unit {
        names,
        dimension,
        scale,
        offset: 0.0,
    }
}

const UNITS: &[Unit] = &[
    unit(&["m", "meter", "meters", "м"], 1, 1.0),
    unit(&["km", "км"], 1, 1000.0),
    unit(&["cm", "см"], 1, 0.01),
    unit(&["mm", "мм"], 1, 0.001),
    unit(&["in", "inch", "inches", "дюйм"], 1, 0.0254),
    unit(&["ft", "foot", "feet"], 1, 0.3048),
    unit(&["yd", "yard"], 1, 0.9144),
    unit(&["mi", "mile", "miles"], 1, 1609.344),
    unit(&["kg", "кг"], 2, 1.0),
    unit(&["g", "г"], 2, 0.001),
    unit(&["mg", "мг"], 2, 0.000_001),
    unit(&["t", "tonne", "т"], 2, 1000.0),
    unit(&["lb", "lbs", "pound"], 2, 0.453_592_37),
    unit(&["oz", "ounce"], 2, 0.028_349_523_125),
    unit(&["s", "sec", "с", "сек"], 3, 1.0),
    unit(&["ms", "мс"], 3, 0.001),
    unit(&["min", "мин"], 3, 60.0),
    unit(&["h", "hr", "hour", "ч"], 3, 3600.0),
    unit(&["d", "day", "д"], 3, 86400.0),
    Unit {
        names: &["c", "°c", "celsius"],
        dimension: 4,
        scale: 1.0,
        offset: 273.15,
    },
    Unit {
        names: &["f", "°f", "fahrenheit"],
        dimension: 4,
        scale: 5.0 / 9.0,
        offset: 255.372_222_222_222_2,
    },
    unit(&["k", "kelvin"], 4, 1.0),
    unit(&["m/s", "м/с"], 5, 1.0),
    unit(&["km/h", "км/ч", "kph"], 5, 1.0 / 3.6),
    unit(&["mph"], 5, 0.447_04),
    unit(&["knot", "knots", "kn"], 5, 1852.0 / 3600.0),
    unit(&["m2", "m²", "м2", "м²"], 6, 1.0),
    unit(&["km2", "km²", "км²"], 6, 1_000_000.0),
    unit(&["ha", "га"], 6, 10_000.0),
    unit(&["acre", "acres"], 6, 4_046.856_422_4),
    unit(&["ft2", "ft²"], 6, 0.092_903_04),
    unit(&["l", "liter", "litre", "л"], 7, 1.0),
    unit(&["ml", "мл"], 7, 0.001),
    unit(&["m3", "m³", "м³"], 7, 1000.0),
    unit(&["gal", "usgal"], 7, 3.785_411_784),
    unit(&["b", "byte", "bytes", "байт"], 8, 1.0),
    unit(&["bit", "bits", "бит"], 8, 0.125),
    unit(&["kb", "кб"], 8, 1e3),
    unit(&["mb", "мб"], 8, 1e6),
    unit(&["gb", "гб"], 8, 1e9),
    unit(&["tb", "тб"], 8, 1e12),
    unit(&["kib"], 8, 1024.0),
    unit(&["mib"], 8, 1_048_576.0),
    unit(&["gib"], 8, 1_073_741_824.0),
    unit(&["rad", "radian"], 9, 1.0),
    unit(&["deg", "degree", "°"], 9, std::f64::consts::PI / 180.0),
];

fn find_unit(name: &str) -> Option<&'static Unit> {
    let name = name.to_lowercase();
    UNITS
        .iter()
        .find(|unit| unit.names.contains(&name.as_str()))
}

fn unit_answer(input: &str) -> Option<String> {
    let (amount, from, to) = conversion(input)?;
    let (source, target) = (find_unit(from)?, find_unit(to)?);
    if source.dimension != target.dimension {
        return None;
    }
    let base = amount * source.scale + source.offset;
    if source.dimension == 4 && base < -1e-10 {
        return None;
    }
    let value = (base - target.offset) / target.scale;
    value.is_finite().then(|| format!("{} {to}", number(value)))
}

/// Daylight saving: none, the EU's (last Sunday of March to the last of
/// October, 01:00 UTC) or the US's (second Sunday of March to the first
/// of November, 02:00 local).
#[derive(Clone, Copy)]
enum Dst {
    None,
    Eu,
    Us,
}

/// A place: its name to show, standard offset and daylight rule.
#[derive(Clone, Copy)]
struct Zone {
    names: &'static [&'static str],
    label: &'static str,
    offset_minutes: i32,
    dst: Dst,
}

const fn zone(names: &'static [&'static str], label: &'static str, hours: i32, dst: Dst) -> Zone {
    Zone {
        names,
        label,
        offset_minutes: hours * 60,
        dst,
    }
}

const ZONES: &[Zone] = &[
    zone(&["utc", "gmt"], "UTC", 0, Dst::None),
    zone(
        &["msk", "мск", "moscow", "москва", "minsk", "минск"],
        "MSK",
        3,
        Dst::None,
    ),
    zone(&["london", "лондон"], "London", 0, Dst::Eu),
    zone(
        &["berlin", "берлин", "paris", "париж", "cet"],
        "Berlin",
        1,
        Dst::Eu,
    ),
    zone(&["kyiv", "kiev", "киев", "київ"], "Kyiv", 2, Dst::Eu),
    zone(&["new york", "nyc", "нью-йорк"], "New York", -5, Dst::Us),
    zone(
        &["los angeles", "la", "лос-анджелес"],
        "Los Angeles",
        -8,
        Dst::Us,
    ),
    zone(&["dubai", "дубай"], "Dubai", 4, Dst::None),
    zone(
        &["yekaterinburg", "екатеринбург", "екб"],
        "Yekaterinburg",
        5,
        Dst::None,
    ),
    zone(
        &["tashkent", "ташкент", "almaty", "алматы"],
        "Tashkent",
        5,
        Dst::None,
    ),
    zone(
        &["novosibirsk", "новосибирск", "нск"],
        "Novosibirsk",
        7,
        Dst::None,
    ),
    zone(&["beijing", "пекин"], "Beijing", 8, Dst::None),
    zone(&["tokyo", "токио"], "Tokyo", 9, Dst::None),
    zone(
        &["vladivostok", "владивосток"],
        "Vladivostok",
        10,
        Dst::None,
    ),
];

/// Day number (days since 1970-01-01) of a civil date.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The `nth` (1-based; 0 = last) Sunday of a month, as a day number.
fn sunday(year: i64, month: i64, nth: i64) -> i64 {
    // 1970-01-01 was a Thursday: day 3 is a Sunday.
    let weekday = |day: i64| (day + 4).rem_euclid(7);
    if nth == 0 {
        let last = days_from_civil(year, month + 1, 1) - 1;
        last - weekday(last)
    } else {
        let first = days_from_civil(year, month, 1);
        first + (7 - weekday(first)) % 7 + (nth - 1) * 7
    }
}

/// The zone's offset in minutes at `unix`.
fn offset_at(zone: &Zone, unix: i64) -> i32 {
    let year = crate::local_time::civil_at(unix, zone.offset_minutes * 60).year;
    let summer = match zone.dst {
        Dst::None => false,
        Dst::Eu => {
            let start = sunday(year, 3, 0) * 86_400 + 3600;
            let end = sunday(year, 10, 0) * 86_400 + 3600;
            (start..end).contains(&unix)
        }
        Dst::Us => {
            let standard = i64::from(zone.offset_minutes) * 60;
            let start = sunday(year, 3, 2) * 86_400 + 7200 - standard;
            let end = sunday(year, 11, 1) * 86_400 + 7200 - standard - 3600;
            (start..end).contains(&unix)
        }
    };
    zone.offset_minutes + if summer { 60 } else { 0 }
}

/// A place by name, or `utc+3` / `gmt-5:30`.
fn find_zone(name: &str) -> Option<Zone> {
    let key = name.trim().to_lowercase();
    if let Some(found) = ZONES.iter().find(|zone| zone.names.contains(&key.as_str())) {
        return Some(*found);
    }
    let rest = key
        .strip_prefix("utc")
        .or_else(|| key.strip_prefix("gmt"))?;
    let sign = match rest.chars().next()? {
        '+' => 1,
        '-' => -1,
        _ => return None,
    };
    let rest = rest.get(1..)?;
    let (hours, minutes) = rest.split_once(':').unwrap_or((rest, "0"));
    let (hours, minutes): (i32, i32) = (hours.parse().ok()?, minutes.parse().ok()?);
    if hours > 14 || minutes > 59 || (hours == 14 && minutes > 0) {
        return None;
    }
    Some(Zone {
        names: &[],
        label: "",
        offset_minutes: sign * (hours * 60 + minutes),
        dst: Dst::None,
    })
}

fn zone_label(zone: &Zone, offset: i32) -> String {
    if !zone.label.is_empty() {
        return zone.label.to_string();
    }
    let sign = if offset < 0 { '-' } else { '+' };
    let offset = offset.abs();
    match offset % 60 {
        0 => format!("UTC{sign}{}", offset / 60),
        minutes => format!("UTC{sign}{}:{minutes:02}", offset / 60),
    }
}

/// `[YYYY-MM-DD] HH:MM|now <zone> to <zone>`.
fn time_answer(input: &str, now_unix: i64) -> Option<String> {
    let lower = input.to_lowercase();
    let (head, target) = ["->", "→", " to ", " in ", " в "]
        .iter()
        .find_map(|joiner| lower.rsplit_once(joiner))?;
    let target = find_zone(target)?;
    let mut words = head.split_whitespace();
    let mut first = words.next()?;
    let date = if first.len() == 10 && first.as_bytes().get(4) == Some(&b'-') {
        let date = first;
        first = words.next()?;
        Some(date)
    } else {
        None
    };
    let source = find_zone(&words.collect::<Vec<_>>().join(" "))?;
    let moment = if matches!(first, "now" | "сейчас") {
        now_unix
    } else {
        let (hours, minutes) = first.split_once(':')?;
        let (hours, minutes): (i64, i64) = (hours.parse().ok()?, minutes.parse().ok()?);
        if !(0..=23).contains(&hours) || !(0..=59).contains(&minutes) {
            return None;
        }
        let day = match date {
            Some(date) => {
                let mut parts = date.split('-').map(str::parse::<i64>);
                let (y, m, d) = (
                    parts.next()?.ok()?,
                    parts.next()?.ok()?,
                    parts.next()?.ok()?,
                );
                if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
                    return None;
                }
                days_from_civil(y, m, d)
            }
            None => (now_unix + i64::from(offset_at(&source, now_unix)) * 60).div_euclid(86_400),
        };
        let local = day * 86_400 + hours * 3600 + minutes * 60;
        local - i64::from(offset_at(&source, local)) * 60
    };
    let offset = offset_at(&target, moment);
    let civil = crate::local_time::civil_at(moment, offset * 60);
    let time = format!(
        "{:02}:{:02} {}",
        civil.hour,
        civil.minute,
        zone_label(&target, offset)
    );
    // The day matters when it was asked for, or when it is another one there.
    let day = |offset: i32| (moment + i64::from(offset) * 60).div_euclid(86_400);
    if date.is_none() && day(offset) == day(offset_at(&source, moment)) {
        return Some(time);
    }
    Some(format!(
        "{:04}-{:02}-{:02} {time}",
        civil.year, civil.month, civil.day,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval(text: &str) -> Option<String> {
        evaluate(text, InlinePrefs::default(), 1_797_500_000)
    }

    #[test]
    fn sums_are_answered_and_plain_text_is_not() {
        assert_eq!(eval("2+2*3").as_deref(), Some("8"));
        assert_eq!(eval("(1+2)^2 / 3").as_deref(), Some("3"));
        assert_eq!(eval("0.1+0.2").as_deref(), Some("0.3"));
        assert_eq!(eval("sqrt 16").as_deref(), Some("4"));
        assert_eq!(eval("10 - 4").as_deref(), Some("6"));
        assert_eq!(eval("5=").as_deref(), None, "a bare number");
        assert_eq!(eval("hello"), None);
        assert_eq!(eval("meet at 5"), None);
        assert_eq!(eval("2+"), None);
        assert_eq!(eval("1/0"), None);
        assert_eq!(eval("2+2\nmore"), None);
        let deep = format!("{}1{}", "(".repeat(40), ")".repeat(40));
        assert_eq!(eval(&deep), None);
    }

    #[test]
    fn units_convert_within_one_dimension() {
        assert_eq!(eval("5 km to mi").as_deref(), Some("3.10685596119 mi"));
        assert_eq!(eval("100c в f").as_deref(), Some("212 f"));
        assert_eq!(eval("1 gib in mb").as_deref(), Some("1073.741824 mb"));
        assert_eq!(eval("5 km to kg"), None);
    }

    #[test]
    fn times_move_between_zones_with_summer_time() {
        // 2026-12-17 (winter): Moscow +3, Berlin +1, New York -5.
        assert_eq!(
            eval("2026-12-17 18:00 msk to berlin").as_deref(),
            Some("2026-12-17 16:00 Berlin")
        );
        assert_eq!(
            eval("2026-07-01 18:00 msk to berlin").as_deref(),
            Some("2026-07-01 17:00 Berlin")
        );
        assert_eq!(
            eval("2026-07-01 12:00 utc to new york").as_deref(),
            Some("2026-07-01 08:00 New York")
        );
        assert_eq!(
            eval("2026-12-17 23:30 utc to utc+5:30").as_deref(),
            Some("2026-12-18 05:00 UTC+5:30")
        );
        // No date typed: only the time, until the day differs.
        assert_eq!(eval("18:00 msk to berlin").as_deref(), Some("16:00 Berlin"));
        assert_eq!(
            eval("23:30 utc to utc+5:30").as_deref(),
            Some("2026-12-18 05:00 UTC+5:30")
        );
        assert_eq!(eval("18:00 mars to berlin"), None);
    }
}
