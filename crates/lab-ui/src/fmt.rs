//! Number formatting for readouts.
//!
//! One [`Notation`] holds for every readout. Angles, decibels, percentages
//! and wavelength fractions stay decimal, and so do input boxes: see
//! [`automatic`].

use num_complex::Complex64 as C64;
use std::cell::Cell;

/// How readouts write their numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Notation {
    #[default]
    Auto,
    Decimal,
    Exponential,
    Scientific,
    Engineering,
}

impl Notation {
    pub const ALL: [Notation; 5] = [
        Notation::Auto,
        Notation::Decimal,
        Notation::Exponential,
        Notation::Scientific,
        Notation::Engineering,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Notation::Auto => "Automatic",
            Notation::Decimal => "Decimal",
            Notation::Exponential => "Exponential",
            Notation::Scientific => "Scientific",
            Notation::Engineering => "Engineering",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Notation::Auto => "Decimal where it fits. Readings near zero round to 0.",
            Notation::Decimal => "Never an exponent. Readings near zero round to 0.",
            Notation::Exponential => "One digit, then e and the power of ten.",
            Notation::Scientific => "One digit, then the power of ten written out.",
            Notation::Engineering => "Powers in steps of three, or the unit's prefix.",
        }
    }

    /// By the start of its name: `sci`, `eng`.
    pub fn from_name(word: &str) -> Option<Self> {
        let word = word.trim().to_lowercase();
        let named = |n: &Notation| n.name().to_lowercase().starts_with(&word);
        Self::ALL.into_iter().find(named).filter(|_| word.len() > 2)
    }
}

thread_local! {
    // readouts are written on the thread that draws
    static NOTATION: Cell<Notation> = const { Cell::new(Notation::Auto) };
}

pub fn notation() -> Notation {
    NOTATION.get()
}

pub fn set_notation(n: Notation) {
    NOTATION.set(n);
}

/// Run `f` with the automatic notation.
///
/// For input boxes, which read their own text back, and for text that
/// already carries a scale.
pub fn automatic<R>(f: impl FnOnce() -> R) -> R {
    let before = NOTATION.replace(Notation::Auto);
    let out = f();
    NOTATION.set(before);
    out
}

/// Exponent in small raised digits.
fn raised(exponent: i32) -> String {
    let digit = |c: char| match c.to_digit(10) {
        Some(d) => ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'][d as usize],
        None => '⁻',
    };
    exponent.to_string().chars().map(digit).collect()
}

/// `x` with `sig` digits in a notation that has powers of ten.
fn with_power(x: f64, sig: usize, n: Notation) -> String {
    let places = sig.saturating_sub(1);
    let text = format!("{x:.places$e}");
    // rounded already, so the power is the final one
    let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
    let power: i32 = power.parse().unwrap_or(0);
    let out = match n {
        Notation::Scientific => format!("{digits}×10{}", raised(power)),
        Notation::Engineering => {
            let shift = power.rem_euclid(3);
            let value = digits.parse().unwrap_or(0.0) * 10f64.powi(shift);
            let places = places.saturating_sub(shift as usize);
            match power - shift {
                0 => format!("{value:.places$}"),
                p => format!("{value:.places$}×10{}", raised(p)),
            }
        }
        _ => text,
    };
    out.replace('-', "−")
}

/// Decimals that give `x` this many significant digits.
fn decimals(x: f64, sig: usize) -> usize {
    let a = x.abs();
    if a == 0.0 || !a.is_finite() {
        return 0;
    }
    let mut mag = a.log10().floor() as i32;
    // 9.9996 rounds up to a longer 10.00
    let last = 10f64.powi(mag + 1 - sig as i32);
    if (a / last).round() * last >= 10f64.powi(mag + 1) * (1.0 - 1e-12) {
        mag += 1;
    }
    (sig as i32 - 1 - mag).max(0) as usize
}

/// `x` with about `sig` significant digits.
///
/// Small values keep their digits: `1.23e−5`. For readings that pass
/// through zero use [`reading`] or [`on_scale`].
pub fn sig(x: f64, sig: usize) -> String {
    if x.is_nan() {
        return "–".into();
    }
    if x.is_infinite() {
        return if x > 0.0 {
            "∞".into()
        } else {
            "−∞".into()
        };
    }
    let a = x.abs();
    if a == 0.0 {
        return "0".into();
    }
    match notation() {
        Notation::Auto => {}
        Notation::Decimal => return fixed(x, decimals(x, sig).min(12)),
        n => return with_power(x, sig, n),
    }
    // below 1e-3 the exponent is the shorter form
    if !(1e-3..1e6).contains(&a) {
        return format!("{:.*e}", sig.saturating_sub(1), x).replace('-', "−");
    }
    format!("{x:.*}", decimals(x, sig)).replace('-', "−")
}

/// Always decimal, with about `sig` digits and at most `most` decimals.
///
/// Near zero the text keeps its width and reads `0.0000`.
pub fn capped(x: f64, sig: usize, most: usize) -> String {
    let a = x.abs();
    if a.is_nan() || (a >= 1e6 && notation() != Notation::Decimal) {
        return automatic(|| self::sig(x, sig));
    }
    let places = if a == 0.0 { most } else { decimals(x, sig) };
    fixed(x, places.min(most))
}

/// Like [`on_scale`], with a plus as well: `+0.667 V`.
///
/// What rounds to zero gets no sign.
pub fn signed_on_scale(x: f64, scale: f64, sig: usize, unit: &str) -> String {
    let text = on_scale(x, scale, sig, unit);
    let number = text.split(' ').next().unwrap_or_default();
    let plus = if x > 0.0 && !is_zero(number) { "+" } else { "" };
    format!("{plus}{text}")
}

/// Nothing but zeros left after rounding, whatever the power.
fn is_zero(text: &str) -> bool {
    let digits = text.split(['e', '×']).next().unwrap_or_default();
    digits.chars().all(|c| matches!(c, '0' | '.' | '-' | '−'))
}

/// A reading of order one that may pass through zero.
///
/// Decimal notations keep its width: at most `sig` decimals.
pub fn reading(x: f64, sig: usize) -> String {
    match notation() {
        Notation::Auto | Notation::Decimal => capped(x, sig, sig),
        _ if !x.is_finite() => self::sig(x, sig),
        // rounding noise is not a reading
        n => with_power(if x.abs() < 1e-12 { 0.0 } else { x }, sig, n),
    }
}

/// `x` with the unit prefix and decimals that suit `scale`.
///
/// Every value on one scale lines up; rounding noise reads as zero.
pub fn on_scale(x: f64, scale: f64, sig: usize, unit: &str) -> String {
    if !matches!(notation(), Notation::Auto | Notation::Decimal) {
        let noise = x.abs() < 1e-9 * scale.abs();
        return si_digits(if noise { 0.0 } else { x }, unit, sig);
    }
    let (f, p) = if (0.1..1e3).contains(&scale.abs()) {
        (1.0, "")
    } else {
        si_scale(scale)
    };
    let most = decimals(scale / f, sig);
    format!("{} {p}{unit}", capped(x / f, sig, most))
}

/// `a + jb`, engineering style.
pub fn complex(z: C64, digits: usize) -> String {
    if !z.re.is_finite() || !z.im.is_finite() {
        return "∞".into();
    }
    // hide rounding noise in either part
    let tiny = 1e-10 * z.norm();
    let snap = |x: f64| if x.abs() < tiny { 0.0 } else { x };
    let z = C64::new(snap(z.re), snap(z.im));
    let im = reading(z.im.abs(), digits);
    let sign = if z.im < 0.0 && !is_zero(&im) {
        "−"
    } else {
        "+"
    };
    format!("{} {sign} j{im}", reading(z.re, digits))
}

/// Reflection coefficient as `|Γ| ∠ angle°`.
pub fn gamma(g: C64, digits: usize) -> String {
    // rounding noise has no angle
    let g = if g.norm() < 1e-9 { C64::ZERO } else { g };
    format!(
        "{} ∠ {}°",
        reading(g.norm(), digits),
        fixed(g.arg().to_degrees(), 1)
    )
}

/// `mag ∠ angle°`.
pub fn polar(z: C64, digits: usize) -> String {
    format!(
        "{} ∠ {}°",
        sig(z.norm(), digits),
        fixed(z.arg().to_degrees(), 1)
    )
}

/// Fixed decimals with a real minus sign.
pub fn fixed(x: f64, decimals: usize) -> String {
    if !x.is_finite() {
        return sig(x, 3);
    }
    let s = format!("{x:.decimals$}");
    // avoid "-0.0"
    if is_zero(&s) {
        return s.trim_start_matches('-').to_owned();
    }
    s.replace('-', "−")
}

/// Wavelength fraction, e.g. `0.125 λ`.
pub fn lambda(d: f64) -> String {
    format!("{} λ", fixed(d, 4))
}

/// Length with a sensible metric unit.
pub fn metres(m: f64) -> String {
    if !matches!(notation(), Notation::Auto | Notation::Decimal) {
        // 1 fm: rounding noise of a coordinate
        return si(if m.abs() < 1e-15 { 0.0 } else { m }, "m");
    }
    let a = m.abs();
    if a >= 1.0 {
        format!("{} m", sig(m, 4))
    } else if a >= 1e-2 {
        format!("{} cm", sig(m * 1e2, 4))
    } else {
        millimetres(m, 4)
    }
}

/// Coordinate in the unit of its axis, a bare `0` at the origin.
///
/// Always decimal, with at most `sig` decimals.
pub fn place(x: f64, sig: usize) -> String {
    let s = capped(x, sig, sig);
    if is_zero(&s) {
        return "0".into();
    }
    s
}

/// Length in millimetres, with at most `sig` decimals.
pub fn millimetres(m: f64, sig: usize) -> String {
    let s = reading(m * 1e3, sig);
    format!("{} mm", if is_zero(&s) { "0" } else { &s })
}

/// Area with a sensible metric unit.
pub fn area(m2: f64) -> String {
    if !matches!(notation(), Notation::Auto | Notation::Decimal) {
        return plain(m2, "m²");
    }
    let a = m2.abs();
    if a >= 1.0 {
        format!("{} m²", sig(m2, 4))
    } else if a >= 1e-4 {
        format!("{} cm²", sig(m2 * 1e4, 4))
    } else {
        format!("{} mm²", sig(m2 * 1e6, 4))
    }
}

/// SI prefix and divisor for a magnitude.
pub fn si_scale(x: f64) -> (f64, &'static str) {
    const STEPS: [(f64, &str); 12] = [
        (1e18, "E"),
        (1e15, "P"),
        (1e12, "T"),
        (1e9, "G"),
        (1e6, "M"),
        (1e3, "k"),
        (1.0, ""),
        (1e-3, "m"),
        (1e-6, "µ"),
        (1e-9, "n"),
        (1e-12, "p"),
        (1e-15, "f"),
    ];
    let a = x.abs();
    if a == 0.0 || !a.is_finite() {
        return (1.0, "");
    }
    for (f, p) in STEPS {
        // tiny slack for rounding
        if a >= f * 0.999_999 {
            return (f, p);
        }
    }
    (1e-15, "f")
}

/// Plain number with a unit, no prefix.
pub fn plain(x: f64, unit: &str) -> String {
    format!("{} {unit}", sig(x, 4))
}

/// Value with SI prefix, e.g. `2.09 µm`.
///
/// Forced powers of ten take the bare unit: `2.09×10⁻⁶ m`.
pub fn si(x: f64, unit: &str) -> String {
    si_digits(x, unit, 4)
}

/// [`si`] with another number of digits.
pub fn si_digits(x: f64, unit: &str, digits: usize) -> String {
    let powers = matches!(notation(), Notation::Exponential | Notation::Scientific);
    if powers || !x.is_finite() || x == 0.0 {
        return format!("{} {unit}", sig(x, digits));
    }
    let (f, p) = si_scale(x);
    format!("{} {p}{unit}", sig(x / f, digits))
}

/// `mag ∠ deg°` with a unit.
pub fn polar_unit(z: C64, unit: &str) -> String {
    format!(
        "{} {unit} ∠ {}°",
        sig(z.norm(), 4),
        fixed(z.arg().to_degrees(), 1)
    )
}

/// `mag ∠ deg°` with an SI prefix.
pub fn polar_si(z: C64, unit: &str) -> String {
    format!(
        "{} ∠ {}°",
        si(z.norm(), unit),
        fixed(z.arg().to_degrees(), 1)
    )
}

/// Percentage with one decimal.
pub fn percent(x: f64) -> String {
    format!("{} %", fixed(100.0 * x, 1))
}

/// Parse `2.4 GHz`, `10k`, `5e-3`.
///
/// A lone `m` is not a prefix.
pub fn parse_si(text: &str) -> Option<f64> {
    let t = text.trim().replace('−', "-");
    let end = t
        .char_indices()
        .find(|(_, c)| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E')))
        .map_or(t.len(), |(i, _)| i);
    let (mut num, mut rest) = (&t[..end], t[end..].trim_start());
    // "2e" is not an exponent
    if num.ends_with(['e', 'E']) {
        num = &num[..num.len() - 1];
        rest = &t[num.len()..];
    }
    let value: f64 = num.parse().ok()?;
    let mut chars = rest.chars();
    let scale = match chars.next() {
        Some('T') => 1e12,
        Some('G') => 1e9,
        Some('M') => 1e6,
        Some('k') | Some('K') => 1e3,
        Some('m') if chars.next().is_some_and(char::is_alphabetic) => 1e-3,
        Some('µ') | Some('u') => 1e-6,
        Some('n') => 1e-9,
        Some('p') => 1e-12,
        Some('f') => 1e-15,
        _ => 1.0,
    };
    Some(value * scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(sig(2.618_03, 3), "2.62");
        assert_eq!(sig(0.044_72, 3), "0.0447");
        assert_eq!(sig(1234.6, 3), "1235");
        assert_eq!(sig(f64::INFINITY, 3), "∞");
        assert_eq!(complex(C64::new(2.0, -1.0), 3), "2.00 − j1.00");
        assert_eq!(fixed(-0.000_01, 2), "0.00");
        assert_eq!(lambda(0.125), "0.1250 λ");
        assert_eq!(metres(0.25), "25.00 cm");
        assert_eq!(area(0.1304), "1304 cm²");
        assert_eq!(area(2.5), "2.500 m²");
        assert_eq!(area(1.2e-6), "1.200 mm²");
        assert_eq!(si(2.0898e-6, "m"), "2.090 µm");
        assert_eq!(si(1e9, "Hz"), "1.000 GHz");
        assert_eq!(si(0.0, "S/m"), "0 S/m");
        assert_eq!(percent(0.0404), "4.0 %");
        assert_eq!(parse_si("2.4 GHz"), Some(2.4e9));
        assert_eq!(parse_si("10k"), Some(1e4));
        assert_eq!(parse_si("5e-3"), Some(5e-3));
        assert_eq!(parse_si("3 m"), Some(3.0));
        assert_eq!(parse_si("3 mS/m"), Some(3e-3));
        assert_eq!(parse_si("1.000 µm"), Some(1e-6));
        assert_eq!(parse_si("x"), None);
    }

    /// Sweeps toward zero: 1, 0.7, 0.5 … 1e-18, then 0.
    fn toward_zero() -> impl Iterator<Item = f64> {
        let small = (0..120).map(|k| 10f64.powf(-0.15 * k as f64));
        small.chain([0.0]).flat_map(|x| [x, -x])
    }

    fn width(s: &str) -> usize {
        s.trim_start_matches('−').chars().count()
    }

    #[test]
    fn width_stays_put_near_zero() {
        for x in toward_zero() {
            // "0.1234" is the longest
            assert!(width(&capped(x, 4, 4)) <= 6, "{x}: {}", capped(x, 4, 4));
            assert!(width(&place(x, 3)) <= 5, "{x}: {}", place(x, 3));
            let volts = on_scale(x, 1.0, 4, "V");
            assert_eq!(width(&volts), "1.000 V".len(), "{x}: {volts}");
            for z in [C64::new(1.0, x), C64::new(x, 1.0), C64::new(x, x)] {
                let s = complex(z, 4);
                assert!(width(&s) <= "0.1234 + j0.1234".len(), "{z}: {s}");
            }
            let g = gamma(C64::from_polar(x.abs(), 1.0), 4);
            assert!(width(&g) <= "0.1234 ∠ 57.3°".chars().count(), "{x}: {g}");
        }
    }

    /// Run under one notation. Every test has a thread, so a setting, of its own.
    fn within<R>(n: Notation, f: impl FnOnce() -> R) -> R {
        set_notation(n);
        let out = f();
        set_notation(Notation::Auto);
        out
    }

    #[test]
    fn notations() {
        use Notation::*;
        let z = C64::new(0.9826, -6.084e-4);
        let cases = [
            (Auto, "0.0447", "1.23e−5", "0.983 − j0.001", "2.090 µm"),
            (Decimal, "0.0447", "0.0000123", "0.983 − j0.001", "2.090 µm"),
            (
                Exponential,
                "4.47e−2",
                "1.23e−5",
                "9.83e−1 − j6.08e−4",
                "2.090e−6 m",
            ),
            (
                Scientific,
                "4.47×10⁻²",
                "1.23×10⁻⁵",
                "9.83×10⁻¹ − j6.08×10⁻⁴",
                "2.090×10⁻⁶ m",
            ),
            (
                Engineering,
                "44.7×10⁻³",
                "12.3×10⁻⁶",
                "983×10⁻³ − j608×10⁻⁶",
                "2.090 µm",
            ),
        ];
        for (n, a, b, c, d) in cases {
            within(n, || {
                assert_eq!(sig(0.0447, 3), a);
                assert_eq!(sig(1.23e-5, 3), b);
                assert_eq!(complex(z, 3), c);
                assert_eq!(si(2.0898e-6, "m"), d);
                // these stay put, whatever is asked
                assert_eq!(fixed(-12.84, 1), "−12.8");
                assert_eq!(capped(7.594, 3, 4), "7.59");
                assert_eq!(percent(0.04), "4.0 %");
                assert_eq!(lambda(0.125), "0.1250 λ");
                assert_eq!(automatic(|| si(1e9, "Hz")), "1.000 GHz");
                assert_eq!(notation(), n, "back after `automatic`");
                assert_eq!(sig(0.0, 3), "0");
                assert_eq!(sig(f64::INFINITY, 3), "∞");
            });
        }
    }

    #[test]
    fn powers_of_ten() {
        use Notation::*;
        within(Engineering, || {
            // 999.96 rounds up into the next step
            let steps = [999.4, 999.96, 1000.0, 12_346.0, 0.5, 2.0, 1e-3];
            let texts = steps.map(|x| sig(x, 4));
            let want = [
                "999.4",
                "1.000×10³",
                "1.000×10³",
                "12.35×10³",
                "500.0×10⁻³",
                "2.000",
                "1.000×10⁻³",
            ];
            assert_eq!(texts, want);
            assert_eq!(metres(0.9993), "999.3 mm");
            assert_eq!(on_scale(-2.0 / 27.0, 0.6667, 3, "V"), "−74.1 mV");
        });
        within(Scientific, || {
            assert_eq!(sig(9.999_6, 4), "1.000×10¹");
            assert_eq!(sig(-1.043e12, 4), "−1.043×10¹²");
            assert_eq!(metres(0.25), "2.500×10⁻¹ m");
            assert_eq!(area(0.1304), "1.304×10⁻¹ m²");
            assert_eq!(signed_on_scale(0.0123, 0.6667, 3, "V"), "+1.23×10⁻² V");
        });
        within(Decimal, || {
            assert_eq!(sig(4.156e6, 4), "4156000");
            assert_eq!(capped(4.156e6, 4, 4), "4156000");
        });
    }

    #[test]
    fn rounding_noise_is_zero_in_every_notation() {
        for n in Notation::ALL {
            within(n, || {
                let z = complex(C64::new(1.0, -1.1e-16), 3);
                assert!(z.contains("+ j0.00"), "{n:?}: {z}");
                let g = gamma(C64::new(-1e-17, 1e-17), 3);
                assert!(g.starts_with("0.00") && g.ends_with("∠ 0.0°"), "{g}");
                let v = signed_on_scale(-3e-17, 1.0, 3, "V");
                assert!(v.starts_with('0'), "{n:?}: {v}");
                assert!(!reading(1e-15, 3).contains('⁻'), "{n:?}");
                assert_eq!(metres(-1e-17).split(' ').next(), Some("0"));
            });
        }
    }

    #[test]
    fn notation_names() {
        for n in Notation::ALL {
            assert_eq!(Notation::from_name(&n.name()[..3]), Some(n));
            assert!(!n.about().is_empty());
        }
        assert_eq!(
            Notation::from_name("engineering"),
            Some(Notation::Engineering)
        );
        assert_eq!(Notation::from_name(""), None);
        assert_eq!(Notation::from_name("roman"), None);
    }

    #[test]
    fn near_zero() {
        assert_eq!(capped(0.044_72, 4, 4), "0.0447");
        assert_eq!(capped(-1.2e-9, 4, 4), "0.0000");
        assert_eq!(capped(f64::INFINITY, 4, 4), "∞");
        assert_eq!(complex(C64::new(1.0, -1.1e-16), 3), "1.00 + j0.000");
        assert_eq!(complex(C64::new(1.0, -0.02), 3), "1.00 − j0.020");
        assert_eq!(gamma(C64::new(0.2, 0.0), 4), "0.2000 ∠ 0.0°");
        assert_eq!(gamma(C64::new(-1e-17, 1e-17), 3), "0.000 ∠ 0.0°");
        assert_eq!(on_scale(-2.0 / 81.0, 2.0 / 3.0, 3, "V"), "−0.025 V");
        assert_eq!(on_scale(1e-17, 0.02, 4, "A"), "0.00 mA");
        assert_eq!(signed_on_scale(0.6667, 0.6667, 3, "V"), "+0.667 V");
        assert_eq!(signed_on_scale(-3e-4, 0.6667, 3, "V"), "0.000 V");
        assert_eq!(metres(-1e-17), "0 mm");
        assert_eq!(millimetres(0.2567e-3, 3), "0.257 mm");
        // a small value on its own keeps its digits, in the shorter form
        assert_eq!(sig(0.001_234, 4), "0.001234");
        assert_eq!(sig(0.000_123_4, 4), "1.234e−4");
        // rounding up does not add a digit
        assert_eq!(sig(9.999_6, 4), "10.00");
        assert_eq!(sig(999.96, 4), "1000");
        assert_eq!(sig(1000.0, 4), "1000");
    }
}
