//! Minimal std-only JSON parser and serializer for the csv-driver binary.

use std::fmt::Write;

/// A JSON value.
#[derive(Debug, Clone)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    Str(String),
    Array(Vec<JsonValue>),
    Object(Vec<(String, JsonValue)>),
}

impl JsonValue {
    pub fn as_str(&self) -> Option<&str> {
        if let JsonValue::Str(s) = self { Some(s) } else { None }
    }
    pub fn as_bool(&self) -> Option<bool> {
        if let JsonValue::Bool(b) = self { Some(*b) } else { None }
    }
    pub fn as_i64(&self) -> Option<i64> {
        if let JsonValue::Number(n) = self { Some(*n as i64) } else { None }
    }
    pub fn as_array(&self) -> Option<&Vec<JsonValue>> {
        if let JsonValue::Array(a) = self { Some(a) } else { None }
    }
    pub fn as_object(&self) -> Option<&Vec<(String, JsonValue)>> {
        if let JsonValue::Object(o) = self { Some(o) } else { None }
    }
    pub fn get(&self, key: &str) -> Option<&JsonValue> {
        self.as_object()?.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }
    pub fn is_null(&self) -> bool {
        matches!(self, JsonValue::Null)
    }
}

// ─── Parser ──────────────────────────────────────────────────────────────────

struct Parser<'a> {
    src: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(src: &'a str) -> Self {
        Parser { src: src.as_bytes(), pos: 0 }
    }

    fn peek(&self) -> Option<u8> {
        self.src.get(self.pos).copied()
    }

    fn advance(&mut self) { self.pos += 1; }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.advance();
        }
    }

    fn expect(&mut self, b: u8) -> Result<(), String> {
        self.skip_ws();
        match self.peek() {
            Some(c) if c == b => { self.advance(); Ok(()) }
            other => Err(format!("expected {:?} got {:?} at {}", b as char, other.map(|c| c as char), self.pos)),
        }
    }

    fn parse_value(&mut self) -> Result<JsonValue, String> {
        self.skip_ws();
        match self.peek() {
            Some(b'"') => Ok(JsonValue::Str(self.parse_string()?)),
            Some(b'{') => self.parse_object(),
            Some(b'[') => self.parse_array(),
            Some(b't') => { self.pos += 4; Ok(JsonValue::Bool(true)) }
            Some(b'f') => { self.pos += 5; Ok(JsonValue::Bool(false)) }
            Some(b'n') => { self.pos += 4; Ok(JsonValue::Null) }
            Some(b'-') | Some(b'0'..=b'9') => self.parse_number(),
            other => Err(format!("unexpected {:?} at {}", other, self.pos)),
        }
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.advance(); // consume opening "
        let mut s = String::new();
        loop {
            match self.peek() {
                None => return Err("unterminated string".into()),
                Some(b'"') => { self.advance(); return Ok(s); }
                Some(b'\\') => {
                    self.advance();
                    match self.peek() {
                        Some(b'"') => { s.push('"'); self.advance(); }
                        Some(b'\\') => { s.push('\\'); self.advance(); }
                        Some(b'/') => { s.push('/'); self.advance(); }
                        Some(b'n') => { s.push('\n'); self.advance(); }
                        Some(b'r') => { s.push('\r'); self.advance(); }
                        Some(b't') => { s.push('\t'); self.advance(); }
                        Some(b'b') => { s.push('\x08'); self.advance(); }
                        Some(b'f') => { s.push('\x0C'); self.advance(); }
                        Some(b'u') => {
                            self.advance();
                            let hex: String = (0..4).map(|_| {
                                let c = self.peek().unwrap_or(b'0') as char;
                                self.advance();
                                c
                            }).collect();
                            let cp = u16::from_str_radix(&hex, 16).unwrap_or(0xFFFD);
                            // Handle surrogate pairs
                            if cp >= 0xD800 && cp <= 0xDBFF {
                                // High surrogate — check for low surrogate
                                if self.src.get(self.pos..self.pos+2) == Some(b"\\u") {
                                    self.pos += 2;
                                    let hex2: String = (0..4).map(|_| {
                                        let c = self.peek().unwrap_or(b'0') as char;
                                        self.advance();
                                        c
                                    }).collect();
                                    let cp2 = u16::from_str_radix(&hex2, 16).unwrap_or(0xFFFD);
                                    if cp2 >= 0xDC00 && cp2 <= 0xDFFF {
                                        let full = 0x10000u32 + ((cp as u32 - 0xD800) << 10) + (cp2 as u32 - 0xDC00);
                                        if let Some(c) = char::from_u32(full) { s.push(c); }
                                        continue;
                                    }
                                }
                            }
                            if let Some(c) = char::from_u32(cp as u32) { s.push(c); }
                        }
                        _ => { s.push('\\'); }
                    }
                }
                Some(b) => {
                    // Multi-byte UTF-8: collect the full char
                    let ch = std::str::from_utf8(&self.src[self.pos..])
                        .ok()
                        .and_then(|s| s.chars().next())
                        .unwrap_or(b as char);
                    let len = ch.len_utf8();
                    s.push(ch);
                    self.pos += len;
                }
            }
        }
    }

    fn parse_number(&mut self) -> Result<JsonValue, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') { self.advance(); }
        while matches!(self.peek(), Some(b'0'..=b'9')) { self.advance(); }
        if self.peek() == Some(b'.') {
            self.advance();
            while matches!(self.peek(), Some(b'0'..=b'9')) { self.advance(); }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.advance();
            if matches!(self.peek(), Some(b'+' | b'-')) { self.advance(); }
            while matches!(self.peek(), Some(b'0'..=b'9')) { self.advance(); }
        }
        let s = std::str::from_utf8(&self.src[start..self.pos]).unwrap();
        s.parse::<f64>().map(JsonValue::Number).map_err(|e| e.to_string())
    }

    fn parse_array(&mut self) -> Result<JsonValue, String> {
        self.advance(); // [
        let mut arr = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') { self.advance(); return Ok(JsonValue::Array(arr)); }
        loop {
            arr.push(self.parse_value()?);
            self.skip_ws();
            match self.peek() {
                Some(b']') => { self.advance(); return Ok(JsonValue::Array(arr)); }
                Some(b',') => { self.advance(); }
                other => return Err(format!("expected , or ] got {:?}", other)),
            }
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, String> {
        self.advance(); // {
        let mut obj = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') { self.advance(); return Ok(JsonValue::Object(obj)); }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.expect(b':')?;
            let val = self.parse_value()?;
            obj.push((key, val));
            self.skip_ws();
            match self.peek() {
                Some(b'}') => { self.advance(); return Ok(JsonValue::Object(obj)); }
                Some(b',') => { self.advance(); }
                other => return Err(format!("expected , or }} got {:?}", other)),
            }
        }
    }
}

pub fn parse(src: &str) -> Result<JsonValue, String> {
    let mut p = Parser::new(src);
    p.parse_value()
}

// ─── Serializer ──────────────────────────────────────────────────────────────

pub fn serialize(val: &JsonValue) -> String {
    let mut out = String::new();
    write_value(&mut out, val);
    out
}

fn write_value(out: &mut String, val: &JsonValue) {
    match val {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        JsonValue::Number(n) => {
            if n.fract() == 0.0 && n.abs() < 1e15 {
                let _ = write!(out, "{}", *n as i64);
            } else {
                let _ = write!(out, "{}", n);
            }
        }
        JsonValue::Str(s) => write_string(out, s),
        JsonValue::Array(arr) => {
            out.push('[');
            for (i, v) in arr.iter().enumerate() {
                if i > 0 { out.push(','); }
                write_value(out, v);
            }
            out.push(']');
        }
        JsonValue::Object(obj) => {
            out.push('{');
            for (i, (k, v)) in obj.iter().enumerate() {
                if i > 0 { out.push(','); }
                write_string(out, k);
                out.push(':');
                write_value(out, v);
            }
            out.push('}');
        }
    }
}

fn write_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => { let _ = write!(out, "\\u{:04x}", c as u32); }
            c => out.push(c),
        }
    }
    out.push('"');
}
