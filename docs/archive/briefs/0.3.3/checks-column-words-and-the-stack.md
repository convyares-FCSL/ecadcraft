Historical record (2026-12-30). Not current; see [user/checks.md](../../../user/checks.md), [developer/localization.md](../../../developer/localization.md).

# Three small ends: the Checks column, missing words, and the stack

1. **CHK-65** as its row in `docs/roadmap.md` says. The Checks column has one source (CHK-43): add to it, no second way beside it. No edit and no frame costs more with the size of the project.
2. **The words `publish.to_printer.*`** (about 35) have no French or German: add them, in the terms the guides and the rest of the app use. Why did the check for untranslated words not say so? Mend that check if it is little work, else say what it does not see.
3. **`a_main_contact_comes_with_the_others_of_its_symbol`** overflows a stack of 1.8 MB and has 2 MB: find what takes so much (a large value moved about on the stack while a window is drawn), and put that on the heap where the app holds it, not in the test. Give the need before and after. On Windows the main thread of a program has 1 MB unless it is told otherwise: look at what our program does there, and say it.
