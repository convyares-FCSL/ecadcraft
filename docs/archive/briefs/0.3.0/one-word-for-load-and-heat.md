Historical record (2026-12-26). Not current; see [reference/glossary.md](../../../reference/glossary.md), [agents/mcp.md](../../../agents/mcp.md), [user/power.md](../../../user/power.md).

# One word each for load, heat and capacity, and typed replies to an agent

Roadmap rows: DEV-78, PAN-21, AGT-2.

1. DEV-78, as its row says: the test names a slot as `place` asks. It still tests what its name says.
2. PAN-21, as its row says. First write what each word means, once, in docs/reference/glossary.md or where the project's words are defined, each with its unit: Capacity (what a source or enclosure can give or lose), Current drawn (what a load takes when running),
   Load (%) (current drawn against capacity), Heat loss (W a device gives off), Inrush (the short current at switch-on), Boost (more than rated for a short time). "Rating" stays the maker's typed figure. Then one word for one thing everywhere: screens, columns, checks' sentences, Help, commands' help, reports, CSV and Excel heads.
   Field names in commands and in the file change too where they say the wrong thing (no old names kept: nothing reads old files before 0.5.0). French and German follow, as drafts. No list of synonyms. A guard only if one exists already to extend.
   If a word seems wrong to an electrical engineer in a place, it is raised; there is no seventh word.
3. AGT-2, as its row says: an agent gets a typed reply from every command, and a refusal as a kind (a small closed list: not found, not allowed here, needs a value, in use, read only, busy, damaged file; look at the refusals there are and name the kinds from them) as well as its sentence. The kinds are an enum with data, the sentence made from it where that is natural;
   don't rewrite every refusal in the program: a kind at the edge is enough where the inside has only a sentence. The guide for agents and the command reference say it. Tests: one of each kind through ecad-mcp.
