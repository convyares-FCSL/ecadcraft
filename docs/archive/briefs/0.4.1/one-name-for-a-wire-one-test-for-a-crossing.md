Historical record (2027-01-01). Not current; see [design/electrical-modules.md](../../../design/electrical-modules.md), [design/wires.md](../../../design/wires.md).

# What a wire is called, and whether a line crosses a box

Roadmap rows: TOOL-70.

1. **Whether a line crosses a box** (about six places in `ecad-electrical`, perhaps more in other crates): list them with what each counts as crossing (touching an edge, ending on it, lying along it, a tolerance). First a test that puts the same lines and boxes to all. Then one function in the lowest place that all can use (a geometry module that exists, if there is one). Where two mean different things on purpose, such as touching and crossing, they are two functions with names that say so, side by side.
2. **What a wire is called** (its number, its potential, its page and place, for a person or an agent, in a check, a list, a message): list who makes it and how they differ. One function for one question; an answer that differs on purpose keeps its own name, said in its doc.
3. A difference that is a fault goes to what is right, with a case in the test. Text that is only differently worded stays as it is unless two places say the same thing in two ways; then the better one. Words need en, de and fr.
4. A guard if a textual one is simple and sure (see `tools/xtask/src`); none if it would be a guess.
