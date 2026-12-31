//! The one table of the user fields: how many a type of object has, and which types have them.
//!
//! # Semantics
//! - A field more is a number more in the table; a type more is a row more. Every word, label, key and list of them is made from
//!   it: nothing else writes a numbered field out, and `cargo xtask layers` refuses code that does.
//! - A type's word begins the words of its fields (`enclosure.user_1`), which files hold: it is never renamed.
//!
//! This module excludes what a value is ([`crate::objects::user`]) and what a project says of a field
//! ([`crate::objects::fields`]).

use crate::naming::words::Word;
use crate::objects::fields::Object;

macro_rules! user_fields {
    (numbers { $($no:ident $n:literal,)+ } types $types:tt) => {
        crate::word_enum! {
            /// Which of its type's user fields a value is for.
            #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
            pub enum UserFieldNo {
                $(#[strum(serialize = $n)] $no,)+
            }
        }

        impl UserFieldNo {
            /// The key of whether each is shown at a symbol, by number.
            pub const SHOW_KEYS: [&'static str; UserFieldNo::COUNT] = [$(UserFieldNo::$no.show_key()),+];

            /// The field's own name (an English key), which no person sees but where a field is given a name: `User field 1`.
            pub const fn label(self) -> &'static str {
                match self { $(UserFieldNo::$no => concat!("User field ", $n),)+ }
            }

            /// The same in a sentence: `user field 1`.
            pub const fn words(self) -> &'static str {
                match self { $(UserFieldNo::$no => concat!("user field ", $n),)+ }
            }

            /// Its word where the type of object goes without saying, as at a symbol: `user_1`.
            pub const fn short_word(self) -> &'static str {
                match self { $(UserFieldNo::$no => concat!("user_", $n),)+ }
            }

            /// `setprop`'s key of it: `user.1`.
            pub const fn property(self) -> &'static str {
                match self { $(UserFieldNo::$no => concat!("user.", $n),)+ }
            }

            /// The key of whether it is shown at a symbol: `text.user_1.show`.
            pub const fn show_key(self) -> &'static str {
                match self { $(UserFieldNo::$no => concat!("text.user_", $n, ".show"),)+ }
            }

            /// What that key is called in the list of defaults (an English key).
            pub const fn show_label(self) -> &'static str {
                match self { $(UserFieldNo::$no => concat!("User field ", $n, " shown at a symbol"),)+ }
            }
        }

        user_fields!(@types $types ($($n)+));
    };
    (@types { $($object:ident $word:literal,)+ } $numbers:tt) => {
        impl Object {
            /// The types of object that have user fields, in the order Settings lists them.
            pub const WITH_USER_FIELDS: [Object; [$($word),+].len()] = [$(Object::$object),+];

            /// The words of its user fields, by number, if it has any.
            pub(crate) const fn user_words(self) -> Option<&'static [&'static str; UserFieldNo::COUNT]> {
                match self {
                    $(Object::$object => Some(&user_fields!(@words $word $numbers)),)+
                    _ => None,
                }
            }
        }
    };
    (@words $word:literal ($($n:literal)+)) => { [$(concat!($word, ".user_", $n)),+] };
}

#[rustfmt::skip]
user_fields! {
    numbers {
        One "1",
        Two "2",
        Three "3",
        Four "4",
        Five "5",
    }
    types {
        Device "device",
        Connector "connector",
        Plc "plc",
        TerminalBlock "terminal_block",
        Wire "wire",
        Cable "cable",
        PanelPart "enclosure",
        Item "item",
        Page "page",
        Designation "location",
    }
}

impl UserFieldNo {
    /// How many there are of each type.
    pub const COUNT: usize = Self::ALL.len();

    /// Its place among them, from 0.
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The word of the field of this number that `object` has: `device.user_1`; empty where the type has none.
    pub const fn word_of(self, object: Object) -> &'static str {
        match object.user_words() {
            Some(words) => words[self.index()],
            None => "",
        }
    }
}

/// `before`, `each` and `after` as one list of the `N` there are in them: a fixed list with the user fields in it.
pub const fn with_each<T: Copy, const N: usize>(before: &[T], each: &[T; UserFieldNo::COUNT], after: &[T]) -> [T; N] {
    let mut all = [each[0]; N];
    let mut i = 0;
    while i < N {
        all[i] = if i < before.len() {
            before[i]
        } else if i < before.len() + each.len() {
            each[i - before.len()]
        } else {
            after[i - before.len() - each.len()]
        };
        i += 1;
    }
    all
}
