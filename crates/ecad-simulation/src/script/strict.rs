//! JSON read with an eye on words that stand twice in one object, where a plain reader keeps the last one in silence.

use std::cell::RefCell;
use std::fmt;

use serde::de::{DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value};

use super::{Refusal, Wrong, WrongStep};

/// Where something stands: words and places from the whole inwards.
type Path = Vec<Value>;

/// A text as JSON, and each word in it that stands twice.
pub(super) struct Strict {
    pub(super) value: Value,
    twice: Vec<(Path, String)>,
}

pub(super) fn read(text: &str) -> Result<Strict, Refusal> {
    let twice = RefCell::new(Vec::new());
    let refused = |e: serde_json::Error| Refusal::NotATest(e.to_string());
    let mut from = serde_json::Deserializer::from_str(text);
    let value = Seed { at: Vec::new(), twice: &twice }.deserialize(&mut from).map_err(refused)?;
    from.end().map_err(refused)?;
    Ok(Strict { value, twice: twice.into_inner() })
}

impl Strict {
    /// Refuses every word that stands twice: at its step where it is in one, of its test where there are several.
    pub(super) fn refuse_twice(&self) -> Result<(), Refusal> {
        let all: Vec<Refusal> = self.twice.iter().map(|(at, word)| self.refusal(at, word)).collect();
        match <[Refusal; 1]>::try_from(all) {
            Ok([one]) => Err(one),
            Err(all) if all.is_empty() => Ok(()),
            Err(all) => Err(Refusal::Several(all)),
        }
    }

    fn refusal(&self, at: &[Value], word: &str) -> Refusal {
        let place = |of: &Value| of.as_u64().and_then(|i| usize::try_from(i).ok()).unwrap_or_default();
        let why = Wrong::Twice(word.to_string());
        match at {
            [tests, test, inside @ ..] if tests == "tests" => {
                let test = place(test);
                let name = self.value.get("tests").and_then(|all| all.get(test)?.get("test")?.as_str());
                let name = name.map_or_else(|| (test + 1).to_string(), str::to_string);
                Refusal::Tests(vec![(name, self.refusal(inside, word))])
            }
            [steps, step, ..] if steps == "steps" => Refusal::Steps(vec![WrongStep { step: place(step) + 1, why }]),
            _ => Refusal::NotATest(why.to_string()),
        }
    }
}

struct Seed<'t> {
    at: Path,
    twice: &'t RefCell<Vec<(Path, String)>>,
}

impl Seed<'_> {
    fn inside(&self, at: Value) -> Seed<'_> {
        Seed { at: self.at.iter().cloned().chain([at]).collect(), twice: self.twice }
    }
}

impl<'de> DeserializeSeed<'de> for Seed<'_> {
    type Value = Value;

    fn deserialize<D: Deserializer<'de>>(self, from: D) -> Result<Value, D::Error> {
        from.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Seed<'_> {
    type Value = Value;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("JSON")
    }

    fn visit_unit<E: Error>(self) -> Result<Value, E> {
        Ok(Value::Null)
    }

    fn visit_bool<E: Error>(self, is: bool) -> Result<Value, E> {
        Ok(is.into())
    }

    fn visit_i64<E: Error>(self, is: i64) -> Result<Value, E> {
        Ok(is.into())
    }

    fn visit_u64<E: Error>(self, is: u64) -> Result<Value, E> {
        Ok(is.into())
    }

    fn visit_f64<E: Error>(self, is: f64) -> Result<Value, E> {
        Ok(is.into())
    }

    fn visit_str<E: Error>(self, is: &str) -> Result<Value, E> {
        Ok(is.into())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut all: A) -> Result<Value, A::Error> {
        let mut out = Vec::new();
        while let Some(one) = all.next_element_seed(self.inside(out.len().into()))? {
            out.push(one);
        }
        Ok(Value::Array(out))
    }

    fn visit_map<A: MapAccess<'de>>(self, mut all: A) -> Result<Value, A::Error> {
        let mut out = Map::new();
        while let Some(word) = all.next_key::<String>()? {
            let value = all.next_value_seed(self.inside(word.as_str().into()))?;
            if out.insert(word.clone(), value).is_some() {
                self.twice.borrow_mut().push((self.at.clone(), word));
            }
        }
        Ok(Value::Object(out))
    }
}
