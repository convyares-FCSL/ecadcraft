//! Every built-in symbol, whole, held to `iso.txt`: a line per symbol with its key, number, version and content hash, then its name, tag letter,
//! group, how it joins, its poles, the points that may stay unwired, the names of its terminals and its search words. The hash is over all that is stored with it: the
//! drawing, the points, the texts, the kind of device and what it does in the simulation. A project finds the newest copy of a symbol by its
//! number and hash, so a file of `library/iso` whose drawing changes needs a new version, and its new line here.

use ecad_electrical::symbols::catalogue::STARTERS;
use ecad_model::Word;

#[test]
fn every_symbol_is_what_the_record_says() {
    let now: Vec<String> = STARTERS
        .iter()
        .map(|s| {
            let o = s.definition().unwrap().origin.clone().unwrap();
            let poles: Vec<String> = s.poles.iter().map(|(p, power)| format!("{}{}", p.word(), if *power { " power" } else { "" })).collect();
            let said = [
                s.name,
                s.prefix(),
                s.group.word(),
                &format!("{:?}", s.kind),
                &poles.join(", "),
                &format!("{:?}", s.quiet),
                &s.labels().join(" "),
                &s.aliases.join(", "),
            ];
            let (number, hash) = (o.definition.0 & 0xffff, o.content_hash.hex());
            format!("{} | {number:04x} | {} | {hash} | {}", s.key.word(), o.library_seq, said.join(" | "))
        })
        .collect();
    let record: Vec<&str> = include_str!("iso.txt").lines().collect();
    assert_eq!(now.len(), record.len(), "one line per symbol");
    let changed: Vec<String> = now.iter().zip(&record).filter(|(n, r)| n != *r).map(|(n, r)| format!("  is  {n}\n  was {r}")).collect();
    assert!(changed.is_empty(), "changed symbols; each needs a new version, then its new line in iso.txt:\n{}", changed.join("\n"));
}
