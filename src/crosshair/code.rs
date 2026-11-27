//! Valorant crosshair profile codes, e.g. `0;P;c;5;h;0;0l;4;0o;2;0a;1;0f;0;1b;0`.
//!
//! A code starts with `0`, then key/value pairs. `P`, `A` and `S` switch the
//! section to primary, ADS and sniper. Keys the game adds that we do not model
//! are kept verbatim so exporting a code does not lose them.

use thiserror::Error;

#[derive(Debug, Error, PartialEq)]
pub enum CodeError {
    #[error("crosshair code is empty")]
    Empty,
    #[error("crosshair code must start with `0`")]
    BadPrefix,
    #[error("key `{0}` has no value")]
    MissingValue(String),
    #[error("value `{value}` for `{key}` is not valid")]
    BadValue { key: String, value: String },
}

pub const PRESET_COLORS: [[u8; 3]; 8] = [
    [0xFF, 0xFF, 0xFF], // white
    [0x00, 0xFF, 0x00], // green
    [0x7F, 0xFF, 0x00], // yellow-green
    [0xDF, 0xFF, 0x00], // green-yellow
    [0xFF, 0xFF, 0x00], // yellow
    [0x00, 0xFF, 0xFF], // cyan
    [0xFF, 0x00, 0xFF], // pink
    [0xFF, 0x00, 0x00], // red
];

#[derive(Debug, Clone, PartialEq)]
pub struct Lines {
    pub enabled: bool,
    pub thickness: u8,
    pub length: u8,
    /// Separate vertical length (`0g;1` + `0v`), otherwise `length` is used.
    pub vertical_length: Option<u8>,
    pub offset: u8,
    pub opacity: f32,
    pub movement_error: bool,
    pub firing_error: bool,
}

impl Lines {
    const INNER: Lines = Lines {
        enabled: true,
        thickness: 2,
        length: 6,
        vertical_length: None,
        offset: 3,
        opacity: 0.8,
        movement_error: false,
        firing_error: true,
    };
    const OUTER: Lines = Lines {
        enabled: true,
        thickness: 2,
        length: 2,
        vertical_length: None,
        offset: 10,
        opacity: 0.35,
        movement_error: true,
        firing_error: true,
    };

    pub fn vertical(&self) -> u8 {
        self.vertical_length.unwrap_or(self.length)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Profile {
    /// Preset index 0..=7, or 8 for `custom`.
    pub color: u8,
    pub custom: [u8; 4],
    pub outlines: bool,
    pub outline_thickness: u8,
    pub outline_opacity: f32,
    pub center_dot: bool,
    pub dot_thickness: u8,
    pub dot_opacity: f32,
    pub inner: Lines,
    pub outer: Lines,
    /// Keys we do not interpret, in order of appearance.
    pub extra: Vec<(String, String)>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            color: 0,
            custom: [0xFF, 0xFF, 0xFF, 0xFF],
            outlines: true,
            outline_thickness: 1,
            outline_opacity: 0.5,
            center_dot: false,
            dot_thickness: 2,
            dot_opacity: 1.0,
            inner: Lines::INNER,
            outer: Lines::OUTER,
            extra: Vec::new(),
        }
    }
}

impl Profile {
    /// Line color as RGBA (opacity is applied per element by the renderer).
    pub fn rgba(&self) -> [u8; 4] {
        match self.color {
            8 => self.custom,
            i => {
                let [r, g, b] = PRESET_COLORS[(i as usize).min(7)];
                [r, g, b, 0xFF]
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CrosshairCode {
    pub primary: Profile,
    /// Present only when the code carries an ADS section.
    pub ads: Option<Profile>,
    /// General (pre-`P`) and sniper keys, kept for round-tripping.
    pub general: Vec<(String, String)>,
    pub sniper: Vec<(String, String)>,
}

enum Section {
    General,
    Primary,
    Ads,
    Sniper,
}

pub fn parse(code: &str) -> Result<CrosshairCode, CodeError> {
    let code = code.trim().trim_end_matches(';');
    if code.is_empty() {
        return Err(CodeError::Empty);
    }
    let mut tokens = code.split(';').map(str::trim);
    if tokens.next() != Some("0") {
        return Err(CodeError::BadPrefix);
    }

    let mut out = CrosshairCode::default();
    let mut section = Section::General;
    while let Some(key) = tokens.next() {
        match key {
            "P" => {
                section = Section::Primary;
                continue;
            }
            "A" => {
                section = Section::Ads;
                out.ads.get_or_insert_with(Profile::default);
                continue;
            }
            "S" => {
                section = Section::Sniper;
                continue;
            }
            "" => continue,
            _ => {}
        }
        let value = tokens.next().ok_or_else(|| CodeError::MissingValue(key.to_owned()))?;
        match section {
            Section::General => out.general.push((key.into(), value.into())),
            Section::Sniper => out.sniper.push((key.into(), value.into())),
            Section::Primary => apply(&mut out.primary, key, value)?,
            Section::Ads => apply(out.ads.as_mut().expect("set on `A`"), key, value)?,
        }
    }
    Ok(out)
}

fn apply(p: &mut Profile, key: &str, value: &str) -> Result<(), CodeError> {
    let bad = || CodeError::BadValue { key: key.into(), value: value.into() };
    let flag = || match value {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(bad()),
    };
    let byte = || value.parse::<u8>().map_err(|_| bad());
    let unit = || value.parse::<f32>().map(|v| v.clamp(0.0, 1.0)).map_err(|_| bad());

    let (lines, sub) = match key.as_bytes() {
        [b'0', rest @ ..] => (Some(&mut p.inner), rest),
        [b'1', rest @ ..] => (Some(&mut p.outer), rest),
        _ => (None, key.as_bytes()),
    };
    match (lines, sub) {
        (Some(l), b"b") => l.enabled = flag()?,
        (Some(l), b"t") => l.thickness = byte()?,
        (Some(l), b"l") => l.length = byte()?,
        (Some(l), b"v") => l.vertical_length = Some(byte()?),
        (Some(l), b"g") => {
            if !flag()? {
                l.vertical_length = None;
            } else if l.vertical_length.is_none() {
                l.vertical_length = Some(l.length);
            }
        }
        (Some(l), b"o") => l.offset = byte()?,
        (Some(l), b"a") => l.opacity = unit()?,
        (Some(l), b"m") => l.movement_error = flag()?,
        (Some(l), b"f") => l.firing_error = flag()?,
        (None, b"c") => p.color = byte().and_then(|c| if c <= 8 { Ok(c) } else { Err(bad()) })?,
        (None, b"u") => p.custom = parse_hex(value).ok_or_else(bad)?,
        (None, b"h") => p.outlines = flag()?,
        (None, b"t") => p.outline_thickness = byte()?,
        (None, b"o") => p.outline_opacity = unit()?,
        (None, b"d") => p.center_dot = flag()?,
        (None, b"z") => p.dot_thickness = byte()?,
        (None, b"a") => p.dot_opacity = unit()?,
        _ => p.extra.push((key.into(), value.into())),
    }
    Ok(())
}

fn parse_hex(s: &str) -> Option<[u8; 4]> {
    let s = s.trim_start_matches('#');
    if !(s.len() == 6 || s.len() == 8) || !s.is_ascii() {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok();
    let a = if s.len() == 8 { byte(6)? } else { 0xFF };
    Some([byte(0)?, byte(2)?, byte(4)?, a])
}

/// Serialize back to a code. Only values that differ from the defaults are
/// written, like the game does.
pub fn to_code(c: &CrosshairCode) -> String {
    let mut out = String::from("0");
    let mut push = |k: &str, v: &str| {
        out.push(';');
        out.push_str(k);
        out.push(';');
        out.push_str(v);
    };
    for (k, v) in &c.general {
        push(k, v);
    }
    let mut sections: Vec<(&str, &Profile)> = vec![("P", &c.primary)];
    if let Some(a) = &c.ads {
        sections.push(("A", a));
    }
    let mut s = out;
    for (marker, p) in sections {
        s.push(';');
        s.push_str(marker);
        write_profile(&mut s, p);
    }
    if !c.sniper.is_empty() {
        s.push_str(";S");
        for (k, v) in &c.sniper {
            s.push(';');
            s.push_str(k);
            s.push(';');
            s.push_str(v);
        }
    }
    s
}

fn write_profile(s: &mut String, p: &Profile) {
    let d = Profile::default();
    let mut kv = |k: &str, v: String| {
        s.push(';');
        s.push_str(k);
        s.push(';');
        s.push_str(&v);
    };
    let b = |x: bool| (x as u8).to_string();
    if p.color != d.color {
        kv("c", p.color.to_string());
    }
    if p.color == 8 {
        let [r, g, bl, a] = p.custom;
        kv("u", format!("{r:02X}{g:02X}{bl:02X}{a:02X}"));
    }
    if p.outlines != d.outlines {
        kv("h", b(p.outlines));
    }
    if p.outline_thickness != d.outline_thickness {
        kv("t", p.outline_thickness.to_string());
    }
    if p.outline_opacity != d.outline_opacity {
        kv("o", fmt_unit(p.outline_opacity));
    }
    if p.center_dot != d.center_dot {
        kv("d", b(p.center_dot));
    }
    if p.dot_thickness != d.dot_thickness {
        kv("z", p.dot_thickness.to_string());
    }
    if p.dot_opacity != d.dot_opacity {
        kv("a", fmt_unit(p.dot_opacity));
    }
    for (prefix, l, dl) in [("0", &p.inner, &d.inner), ("1", &p.outer, &d.outer)] {
        let key = |k: &str| format!("{prefix}{k}");
        if l.enabled != dl.enabled {
            kv(&key("b"), b(l.enabled));
        }
        if l.thickness != dl.thickness {
            kv(&key("t"), l.thickness.to_string());
        }
        if l.length != dl.length {
            kv(&key("l"), l.length.to_string());
        }
        if let Some(v) = l.vertical_length {
            kv(&key("v"), v.to_string());
            kv(&key("g"), "1".into());
        }
        if l.offset != dl.offset {
            kv(&key("o"), l.offset.to_string());
        }
        if l.opacity != dl.opacity {
            kv(&key("a"), fmt_unit(l.opacity));
        }
        if l.movement_error != dl.movement_error {
            kv(&key("m"), b(l.movement_error));
        }
        if l.firing_error != dl.firing_error {
            kv(&key("f"), b(l.firing_error));
        }
    }
    for (k, v) in &p.extra {
        kv(k, v.clone());
    }
}

fn fmt_unit(v: f32) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() { "0".into() } else { s.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_example() {
        let c = parse("0;P;c;5;h;0;0l;4;0o;2;0a;1;1b;0").unwrap();
        let p = &c.primary;
        assert_eq!(p.color, 5);
        assert!(!p.outlines);
        assert_eq!(p.inner.length, 4);
        assert_eq!(p.inner.offset, 2);
        assert_eq!(p.inner.opacity, 1.0);
        assert!(!p.outer.enabled);
        assert_eq!(p.rgba(), [0, 0xFF, 0xFF, 0xFF]);
    }

    #[test]
    fn custom_color_and_dot() {
        let c = parse("0;P;c;8;u;FF4500FF;d;1;z;3;a;0.75;0b;0;1b;0").unwrap();
        assert_eq!(c.primary.rgba(), [0xFF, 0x45, 0x00, 0xFF]);
        assert!(c.primary.center_dot);
        assert_eq!(c.primary.dot_thickness, 3);
        assert_eq!(c.primary.dot_opacity, 0.75);
    }

    #[test]
    fn sections_and_unknown_keys_round_trip() {
        let code = "0;s;1;P;c;1;o;1;0t;1;0l;3;0v;5;0g;1;0o;1;0a;1;0f;0;1b;0;0e;0.5;A;c;7;S;s;0.5;c;1";
        let a = parse(code).unwrap();
        assert_eq!(a.general, vec![("s".into(), "1".into())]);
        assert_eq!(a.primary.inner.vertical(), 5);
        assert_eq!(a.primary.extra, vec![("0e".into(), "0.5".into())]);
        assert_eq!(a.ads.as_ref().unwrap().color, 7);
        assert_eq!(a.sniper.len(), 2);
        let b = parse(&to_code(&a)).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn default_code_round_trip() {
        let a = parse("0").unwrap();
        assert_eq!(a.primary, Profile::default());
        assert_eq!(parse(&to_code(&a)).unwrap(), a);
    }

    #[test]
    fn errors() {
        assert_eq!(parse(""), Err(CodeError::Empty));
        assert_eq!(parse("1;P;c;1"), Err(CodeError::BadPrefix));
        assert_eq!(parse("0;P;c"), Err(CodeError::MissingValue("c".into())));
        assert!(matches!(parse("0;P;c;9"), Err(CodeError::BadValue { .. })));
        assert!(matches!(parse("0;P;h;2"), Err(CodeError::BadValue { .. })));
    }
}
