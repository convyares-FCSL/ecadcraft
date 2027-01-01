Historical record (2026-12-28). Not current; see [reference/file-format.md](../../../reference/file-format.md), [user/projects.md](../../../user/projects.md).

# Project files end in .ecadproj

Roadmap rows: FIL-40.

Libraries stay `.ecadlib`. No users yet: no old ending is read, offered or explained anywhere (no compatibility before 0.5.0).

1. First list every place that knows the ending: the engine (new, open, Save As, the recovery journal and daily copies beside the file, samples, the resolver that adds an ending), the app (dialogs' filters, Home,
   drag and drop, messages, the title), ecad-mcp and its descriptions, ecadinspect, ecad-bench, the demo and guide pictures (`xtask`), the Linux and Windows packaging (file association, MIME, icon), the SolidCraft plugin and the
   exchange files, tests and golden files, translations, docs and the user guides. One constant holds the ending; everything else uses it.
2. Then change them. A file typed without an ending gets `.ecadproj`.
3. Leave as they are: the format number (15), crate and program names (`ecad-…`), the words ECAD and ECADCraft, CHANGELOG or released notes and archived documents (records stay as written).
4. The plugin (plugins/solidcraft) reads projects: change it with its own tests; bump its version if its README says a changed file needs it.
5. A test that no source or current document names the old ending, by the pattern of the guards that exist.
