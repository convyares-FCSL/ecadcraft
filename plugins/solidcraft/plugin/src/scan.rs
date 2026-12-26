//! A walk through a long reply of SolidCraft's that takes only the values asked for. The faces and edges of a cabinet are tens of
//! megabytes of JSON, nearly all numbers that are not needed, and taking all of it apart would use most of the instructions a run is
//! allowed.
//!
//! # Semantics
//! - It goes once from start to end. Whatever is not as asked gives `None`, and the reply counts as not readable.
//! - A number is right to its 17th digit, not always to its last bit.
//! - A key or word with an escape in it is given as it is written.
//!
//! Excludes: replies of ordinary size, which `serde_json` reads.

pub struct Scan<'a> {
    text: &'a [u8],
    at: usize,
}

impl<'a> Scan<'a> {
    pub fn new(text: &'a str) -> Scan<'a> {
        Scan { text: text.as_bytes(), at: 0 }
    }

    fn next(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn space(&mut self) {
        while self.next().is_some_and(|b| b.is_ascii_whitespace()) {
            self.at += 1;
        }
    }

    /// Whether `b` comes next, and then past it.
    fn is(&mut self, b: u8) -> bool {
        self.space();
        let found = self.next() == Some(b);
        self.at += usize::from(found);
        found
    }

    fn eat(&mut self, b: u8) -> Option<()> {
        self.is(b).then_some(())
    }

    /// The text between two quotes.
    pub fn word(&mut self) -> Option<&'a [u8]> {
        self.eat(b'"')?;
        let from = self.at;
        loop {
            match self.next()? {
                b'"' => break,
                b'\\' => self.at += 2,
                _ => self.at += 1,
            }
        }
        let word = self.text.get(from..self.at)?;
        self.at += 1;
        Some(word)
    }

    pub fn number(&mut self) -> Option<f64> {
        self.space();
        let from = self.at;
        let minus = self.is(b'-');
        let (mut whole, mut digits, mut places, mut has_point) = (0u64, 0i32, 0i32, false);
        loop {
            match self.next() {
                Some(b @ b'0'..=b'9') if digits < 17 => {
                    whole = whole * 10 + u64::from(b - b'0');
                    digits += i32::from(whole > 0);
                    places += i32::from(has_point);
                }
                Some(b'0'..=b'9') if has_point => {}
                Some(b'.') if !has_point => has_point = true,
                Some(b'0'..=b'9' | b'e' | b'E') => return self.long_number(from),
                _ => break,
            }
            self.at += 1;
        }
        if self.at == from + usize::from(minus) {
            return None;
        }
        let value = whole as f64 / 10f64.powi(places);
        Some(if minus { -value } else { value })
    }

    /// The number from `from`, of any length or with an exponent.
    fn long_number(&mut self, from: usize) -> Option<f64> {
        while self.next().is_some_and(|b| matches!(b, b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-')) {
            self.at += 1;
        }
        std::str::from_utf8(self.text.get(from..self.at)?).ok()?.parse().ok()
    }

    /// `null`, or what `value` reads.
    pub fn maybe<T>(&mut self, value: impl FnOnce(&mut Self) -> Option<T>) -> Option<Option<T>> {
        self.space();
        if self.next() == Some(b'n') {
            self.skip()?;
            return Some(None);
        }
        value(self).map(Some)
    }

    /// A point: a list of three numbers.
    pub fn point(&mut self) -> Option<[f64; 3]> {
        self.eat(b'[')?;
        let x = self.number()?;
        self.eat(b',')?;
        let y = self.number()?;
        self.eat(b',')?;
        let z = self.number()?;
        self.eat(b']')?;
        Some([x, y, z])
    }

    /// Every value of the list that comes next; `each` reads or skips it.
    pub fn list(&mut self, mut each: impl FnMut(&mut Self) -> Option<()>) -> Option<()> {
        self.eat(b'[')?;
        if self.is(b']') {
            return Some(());
        }
        loop {
            each(self)?;
            if !self.is(b',') {
                return self.eat(b']');
            }
        }
    }

    /// Every key of the object that comes next; `each` reads or skips its value.
    pub fn object(&mut self, mut each: impl FnMut(&mut Self, &'a [u8]) -> Option<()>) -> Option<()> {
        self.eat(b'{')?;
        if self.is(b'}') {
            return Some(());
        }
        loop {
            let key = self.word()?;
            self.eat(b':')?;
            each(self, key)?;
            if !self.is(b',') {
                return self.eat(b'}');
            }
        }
    }

    /// Past the value that comes next, whatever it is.
    pub fn skip(&mut self) -> Option<()> {
        self.space();
        let mut depth = 0usize;
        loop {
            match self.next()? {
                b'"' => {
                    self.word()?;
                }
                b'[' | b'{' => {
                    depth += 1;
                    self.at += 1;
                }
                b']' | b'}' => {
                    depth = depth.checked_sub(1)?;
                    self.at += 1;
                }
                _ => self.at += 1,
            }
            if depth == 0 && self.next().is_none_or(|b| matches!(b, b',' | b']' | b'}')) {
                return Some(());
            }
        }
    }
}
