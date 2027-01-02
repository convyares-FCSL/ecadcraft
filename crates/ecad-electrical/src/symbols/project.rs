//! Project symbols and the symbol search.

use super::*;

/// The library ID of symbols made in a project: one fixed ID, so a project
/// symbol pasted into another project stays a project symbol there.
pub const PROJECT_SYMBOLS: LibraryId = LibraryId(0x0000_ecad_0048_5ea1_0000_0000_0000_0001);

/// Most characters of a project symbol's key.
pub const MAX_KEY: usize = 16;

/// How a project symbol joins a device.
use ecad_model::Join;

/// How a library calls its key in a project: as it is there, a point as `_`, no longer than a project's keys are.
pub(super) fn key_from(key: &str) -> String {
    key.chars().take(MAX_KEY).map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect()
}

/// A key like `key` that no other symbol goes by.
pub(super) fn free_key(doc: &Document, key: &str) -> String {
    let taken = |k: &str| catalogue::by_key(k).is_some() || project_by_key(doc, k).is_some();
    let plain = key_from(key);
    let numbered = (2_u32..).map(|n| {
        let end = format!("_{n}");
        let start: String = plain.chars().take(MAX_KEY.saturating_sub(end.len())).collect();
        format!("{start}{end}")
    });
    std::iter::once(plain.clone()).chain(numbered).find(|k| !taken(k)).unwrap_or(plain)
}

/// `symbol` of a library with a key that is free in `doc`, where its own is not.
///
/// # Errors
/// Its content hash could not be computed.
pub(super) fn with_free_key(doc: &Document, symbol: std::sync::Arc<Definition>) -> Result<std::sync::Arc<Definition>, CmdError> {
    let is_free = |k: &str| catalogue::by_key(k).is_some() || project_by_key(doc, k).is_none();
    let Some(key) = symbol.defaults.key.as_ref().filter(|k| !is_free(k.as_str())) else { return Ok(symbol) };
    let free = free_key(doc, key.as_str());
    let mut d = (*symbol).clone();
    keyed(&mut d, &free)?;
    Ok(std::sync::Arc::new(d))
}

/// Gives `d` the key `key`, and the hash of its content as it is then.
///
/// # Errors
/// The key can't be used, or the hash could not be computed.
pub(super) fn keyed(d: &mut Definition, key: &str) -> Result<(), CmdError> {
    let origin = d.origin.take();
    d.defaults.key = Some(key.parse().map_err(|_| CmdError::refused("its key can't be used"))?);
    let content_hash = ecad_file::definition_hash(d).map_err(|e| CmdError::refused(e.to_string()))?;
    d.origin = origin.map(|o| Origin { content_hash, ..o });
    Ok(())
}

/// Whether `d` is a symbol of the project's own: made or edited in a project, or taken from a library that was opened
/// ([`super::taken`]). The built-in ones are not.
pub fn is_project_symbol(d: &Definition) -> bool {
    own_origin(d).is_some()
}

/// The origin of a symbol of the project's own ([`is_project_symbol`]).
pub(crate) fn own_origin(d: &Definition) -> Option<&Origin> {
    d.origin.as_ref().filter(|o| !of_program(o.library))
}

/// Whether `library` is one of the program's own: its symbols are built in.
pub(crate) fn of_program(library: LibraryId) -> bool {
    library == STARTER_LIBRARY || library == super::builtin::BUILTIN_LIBRARY
}

/// The part a symbol of kind `k` plays in its device, with no poles of its own.
pub(super) fn part_of_kind(k: Kind) -> PartRole {
    match k {
        Kind::Fixed { exclusive: true } => PartRole::Head,
        Kind::Contact { .. } | Kind::ChangeOver => PartRole::Contact,
        Kind::Fixed { exclusive: false } | Kind::SlotTerminal => PartRole::Pole,
        Kind::TerminalBlock => PartRole::TerminalBlock,
        Kind::Channel(_) => PartRole::Channel,
        Kind::ConnectorHalf { .. } => PartRole::Half,
        Kind::Tagless | Kind::CableMark => PartRole::Other,
    }
}

/// A project symbol's part in its device, declared when the symbol is
/// made: its derived starter's kind, else a head unless its defaults join it as a part.
/// A project symbol carries no poles of its own.
pub(crate) fn project_part_role(d: &Definition) -> PartRole {
    let kind = match drawn_from(d) {
        Some(s) => s.kind,
        None => Kind::Fixed { exclusive: join_of(d) != Join::Part },
    };
    part_of_kind(kind)
}

/// How project symbol `d` joins a device: `part` only when its defaults say so.
pub fn join_of(d: &Definition) -> Join {
    d.defaults.join.unwrap_or_default()
}

/// The starter an origin names (by library and ID).
pub fn starter_of_origin(o: &Origin) -> Option<&'static Starter> {
    (o.library == STARTER_LIBRARY).then(|| STARTERS.iter().find(|s| s.id == o.definition)).flatten()
}

/// Whether `key` is a valid symbol key: 1 to [`MAX_KEY`] letters, digits, `-`
/// and `_`, starting with a letter or digit.
pub(crate) fn valid_key(key: &str) -> bool {
    (1..=MAX_KEY).contains(&key.len())
        && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        && key.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric())
}

/// One embedded version of a project symbol.
#[derive(Debug, Clone, Copy)]
pub struct Version<'a> {
    pub id: DefinitionId,
    pub def: &'a Definition,
    /// Its lineage (`origin.definition`).
    pub lineage: DefinitionId,
    /// Its version (`origin.library_seq`).
    pub seq: u64,
}

impl<'a> Version<'a> {
    /// `def` as a project-symbol version, if it is one.
    pub fn of(id: DefinitionId, def: &'a Definition) -> Option<Self> {
        let o = own_origin(def)?;
        Some(Version { id, def, lineage: o.definition, seq: o.library_seq })
    }

    /// The symbol it is a version of: its lineage in [`PROJECT_SYMBOLS`], the same for every
    /// version and every rename.
    pub fn symbol(&self) -> ecad_model::naming::prefix::SymbolId {
        ecad_model::naming::prefix::SymbolId { library: PROJECT_SYMBOLS, definition: self.lineage }
    }

    /// Its key (`defaults.key`), if it has one.
    pub fn key(&self) -> Option<&'a str> {
        self.def.defaults.key.as_ref().map(|k| k.as_str())
    }
}

/// Every embedded project-symbol version (a pass over the project's definitions, which are few: the
/// symbols it uses, not its objects).
pub(crate) fn project_versions(doc: &Document) -> impl Iterator<Item = Version<'_>> {
    doc.definitions().iter().filter_map(|(id, d)| Version::of(*id, d))
}

/// The versions of `lineage`, oldest first.
pub fn versions_of(doc: &Document, lineage: DefinitionId) -> Vec<Version<'_>> {
    let mut v: Vec<Version<'_>> = project_versions(doc).filter(|x| x.lineage == lineage).collect();
    v.sort_by_key(|x| (x.seq, x.id));
    v
}

/// The newest version of `lineage` (highest version; the higher ID on a tie, from a merge).
pub fn newest(doc: &Document, lineage: DefinitionId) -> Option<Version<'_>> {
    versions_of(doc, lineage).pop()
}

/// The newest version of every lineage, by name then lineage.
pub fn project_symbols(doc: &Document) -> Vec<Version<'_>> {
    let mut by: BTreeMap<DefinitionId, Version<'_>> = BTreeMap::new();
    for v in project_versions(doc) {
        match by.get(&v.lineage) {
            Some(cur) if (cur.seq, cur.id) >= (v.seq, v.id) => {}
            _ => {
                by.insert(v.lineage, v);
            }
        }
    }
    let mut out: Vec<Version<'_>> = by.into_values().collect();
    out.sort_by(|a, b| a.def.name.cmp(&b.def.name).then(a.lineage.cmp(&b.lineage)));
    out
}

/// The project symbol whose newest version has key `key` (case-insensitive), as that version.
pub fn project_by_key<'a>(doc: &'a Document, key: &str) -> Option<Version<'a>> {
    let k = key.trim();
    let keyed = |v: &Version<'_>| v.key().is_some_and(|x| x.eq_ignore_ascii_case(k));
    // The lineages some version of which has the key, few or none; the first by name, as `project_symbols` lists them.
    let lineages: BTreeSet<DefinitionId> = project_versions(doc).filter(keyed).map(|v| v.lineage).collect();
    let found = lineages.into_iter().filter_map(|l| newest(doc, l)).filter(keyed);
    found.min_by(|a, b| a.def.name.cmp(&b.def.name).then(a.lineage.cmp(&b.lineage)))
}

/// Whether the project holds some version of project symbol `id`.
pub(crate) fn holds_project_symbol(doc: &Document, id: ecad_model::naming::prefix::SymbolId) -> bool {
    id.library == PROJECT_SYMBOLS && project_versions(doc).any(|v| v.lineage == id.definition)
}

/// The ops that keep the project's overrides of project symbols true after `ops`: the tag prefix
/// and the description and rating overrides of a project symbol none of whose versions is left are
/// cleared. A rename keeps them, as they are keyed by the symbol's lineage. Empty when nothing
/// changes.
///
/// # Semantics
/// Reads only the project's symbol versions and `ops`' `EmbedDefinition`/`RemoveDefinition`, so
/// it goes last in the plan.
pub(crate) fn overrides_follow(doc: &Document, ops: &[Op]) -> Vec<Op> {
    let removed: BTreeSet<DefinitionId> = ops.iter().filter_map(|o| if let Op::RemoveDefinition { id, .. } = o { Some(*id) } else { None }).collect();
    let mut after: BTreeSet<DefinitionId> = project_versions(doc).filter(|v| !removed.contains(&v.id)).map(|v| v.lineage).collect();
    after.extend(
        ops.iter()
            .filter_map(|o| if let Op::EmbedDefinition { id, definition } = o { Version::of(*id, definition) } else { None })
            .map(|v| v.lineage),
    );
    let kept = |id: &ecad_model::naming::prefix::SymbolId| id.library != PROJECT_SYMBOLS || after.contains(&id.definition);
    let before = doc.settings().clone();
    let mut next = before.clone();
    next.tag_prefixes.retain(|id, _| kept(id));
    let mut out: Vec<Op> = (next != before).then_some(Op::SetProjectSettings { before, after: next }).into_iter().collect();
    for (key, value) in doc.display() {
        if crate::defaults::symbols::override_of(key).is_some_and(|(id, _)| !kept(&id)) {
            out.push(Op::SetProperty { object: ecad_model::ObjectRef::Project, key: key.clone(), before: Some(value.clone()), after: None });
        }
    }
    out
}

/// The key a symbol's registry entries use: a starter's catalogue key, else a project symbol's own.
pub fn registry_key(d: &Definition) -> Option<String> {
    if let Some(s) = of_definition(d) {
        return Some(s.key.to_string());
    }
    d.defaults.key.as_ref().map(|k| k.to_string())
}

/// Whether `d` is a connector half or pin: a connector starter whose bridges join the
/// side keys.
pub fn is_mating(d: &Definition) -> bool {
    of_definition(d).is_some_and(|s| matches!(s.kind, Kind::ConnectorHalf { .. }))
        && d.bridges.iter().any(|g| g.contains(&SOCKET_KEY) && g.contains(&PLUG_KEY))
}

/// Whether bridge key `k` of definition `d` is one a placement can write:
/// one of the definition's own terminal keys (of one that draws itself, those with the most it may draw), a side key on a connector half, or a level
/// key of its multi-level terminal type.
pub fn bridge_key_ok(d: &Definition, k: &PointKey) -> bool {
    if d.every_key().contains(k) {
        return true;
    }
    match of_definition(d) {
        Some(s) if matches!(s.kind, Kind::ConnectorHalf { .. }) => *k == SOCKET_KEY || *k == PLUG_KEY,
        _ => crate::terminal_strips::terminal_blocks::of_symbol(d).is_some_and(|(t, _)| t.bridge_keys().iter().any(|g| g.contains(k))),
    }
}

/// Most characters of a search query that are used.
pub const MAX_QUERY: usize = 60;

/// The text a search looks for: trimmed, no longer than [`MAX_QUERY`], in lower case.
fn query_text(query: &str) -> String {
    query.trim().chars().take(MAX_QUERY).collect::<String>().to_lowercase()
}

/// Whether every word of the lower-case text `q` starts a word of one of `said`, in any order: `changeover contact` and
/// `contact normally open` are found though nobody wrote them so.
fn every_word<'a>(q: &str, said: impl Iterator<Item = &'a str>) -> bool {
    let words = |t: &str| {
        let cut = t.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '/' | '(' | ')')).filter(|w| !w.is_empty());
        cut.map(str::to_lowercase).collect::<Vec<_>>()
    };
    let said: Vec<String> = said.flat_map(words).collect();
    let asked = words(q);
    !asked.is_empty() && asked.iter().all(|w| said.iter().any(|s| s.starts_with(w.as_str())))
}

/// The built-in symbols matching `query`: a substring of the key, name, an alias or the word of its group, or the
/// tag prefix with or without `-`. The symbol whose key is the query comes first, the rest in table order. A query that
/// finds none so is looked for word by word, each of them in the name, the aliases or the group. An empty query finds
/// all, in table order. Only those that are offered are found ([`Starter::is_offered`]).
pub fn search(doc: &Document, query: &str) -> Vec<&'static Starter> {
    search_with(query, Starter::is_offered, |s, typed| crate::defaults::symbols::library_prefix(doc, s).eq_ignore_ascii_case(typed))
}

/// The tag letter of each built-in symbol as the libraries of a project give it: for [`Letters::search`] where the project is not at hand.
#[derive(Debug, Clone)]
pub struct Letters(std::collections::HashMap<crate::symbols::StarterKey, String>);

impl Default for Letters {
    fn default() -> Self {
        Letters::of(&Document::default())
    }
}

impl Letters {
    /// The letters of `doc`.
    pub fn of(doc: &Document) -> Letters {
        Letters(STARTERS.iter().map(|s| (s.key, crate::defaults::symbols::library_prefix(doc, s).to_string())).collect())
    }

    /// The letter of symbol `key`; empty for one without a tag.
    pub fn of_symbol(&self, key: crate::symbols::StarterKey) -> &str {
        self.0.get(&key).map_or("", String::as_str)
    }

    /// [`search`] by these letters.
    pub fn search(&self, query: &str) -> Vec<&'static Starter> {
        search_with(query, Starter::is_offered, |s, typed| self.of_symbol(s.key).eq_ignore_ascii_case(typed))
    }

    /// As [`Letters::search`], with the symbols that can only be looked at: for the Library.
    pub fn search_library(&self, query: &str) -> Vec<&'static Starter> {
        search_with(query, |s| !s.is_size(), |s, typed| self.of_symbol(s.key).eq_ignore_ascii_case(typed))
    }
}

/// The built-in symbols that `query` finds, of those that `offered` takes.
fn search_with(query: &str, offered: impl Fn(&Starter) -> bool, has_letter: impl Fn(&Starter, &str) -> bool) -> Vec<&'static Starter> {
    let q = query_text(query);
    if q.is_empty() {
        return STARTERS.iter().filter(|s| offered(s)).collect();
    }
    let bare = q.trim_start_matches('-');
    let mut found: Vec<&'static Starter> = STARTERS
        .iter()
        .filter(|s| offered(s))
        .filter(|s| {
            s.key.word() == q
                || s.name.to_lowercase().contains(&q)
                || super::groups::said_by(s.group, &q)
                || s.aliases.iter().any(|a| a.contains(q.as_str()))
                || (!bare.is_empty() && has_letter(s, bare))
        })
        .collect();
    if found.is_empty() {
        let said = |s: &Starter| every_word(&q, [s.name, s.group.word()].into_iter().chain(s.aliases.iter().map(String::as_str)));
        return STARTERS.iter().filter(|s| offered(s) && said(s)).collect();
    }
    found.sort_by_key(|s| s.key.word() != q);
    found
}

/// Whether a search for `query` finds the project symbol `d`, by what it says of itself as [`search`] does a built-in: its
/// key, name, an alias or its group's word in part, its tag prefix, or every word of the query in its name, aliases and group.
/// An empty query finds every symbol.
pub fn search_finds(d: &Definition, query: &str) -> bool {
    let q = query_text(query);
    let bare = q.trim_start_matches('-');
    let said = |t: &str| t.to_lowercase().contains(&q);
    let family = crate::symbols::groups::family_of(d);
    said(&d.name)
        || d.defaults.key.as_ref().is_some_and(|k| said(k.as_str()))
        || d.defaults.aliases.iter().any(|a| said(a.as_str()))
        || crate::symbols::groups::said_by(family, &q)
        || d.defaults.prefix.as_ref().is_some_and(|p| !bare.is_empty() && p.as_str().trim_start_matches('-').eq_ignore_ascii_case(bare))
        || every_word(&q, [&*d.name, family.word()].into_iter().chain(d.defaults.aliases.iter().map(|a| a.as_str())))
}
