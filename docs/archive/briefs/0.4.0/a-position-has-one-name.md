Historical record (2026-12-31). Not current; see [user/simulation.md](../../../user/simulation.md).

# A selector's position has one name everywhere

Roadmap rows: SIM-25.

Seen on the page: the tip says "At Up, goes back to Stop" and Operate says Up, while the mark beside the same device says "in position 2".

1. The mark on the page, the steps and results of a test, the graph (`ecad-simulation/src/page.rs:693`) and what an agent reads say the position's name from the drawing where it has one ("at Up"), else its number as now. One function gives the name everywhere: `Positions::called` in the engine, or moved down to where `ecad-simulation` can use it too; no second reading of the names. What is stored in a test stays the number, so a renamed position breaks no test; an agent gets the number as well as the name.
2. The guide `docs/user/simulation.md` no longer says that the mark shows a number. Words in en, de and fr by the glossary.
3. French and German of 0.4.0's own texts (`locales/pending/simulation*.json`) against `docs/reference/translation-glossary.md`: the 0.3.4 languages work changed words there that newer texts may still have the old way (Contrôle/Vérification, Kontrolle/Prüfung and the like). Mend those that differ.
4. Tests: a device with names and one without, in the mark, a test's step and the agent's answer.
