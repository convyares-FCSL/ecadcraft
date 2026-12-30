# Tests kept in the project

A test of the simulation shows that a circuit does what it must. It belongs with the drawing: whoever opens the project can run it
again after a change. This page says what of it is stored, and how.

## What is stored

| What | Where | Why there |
| --- | --- | --- |
| The steps of a test, with its own setup | A file of its own in the project, in `ecad-tests/1`, the format that **Save…** and `simulate` have | One format to read and to check; what is in the project can go out as it is |
| Its name, that it is a test, the hash and the size of that file | An **attachment**: an item of the project, as an image is | The history has one short step for a changed test, and opening a project reads none of the files |
| The setup that all tests share: the supply, the sensors, kinds of single devices | One more attachment, of the kind simulation setup | It holds for every test, so it stands once |

- **A run, a click, a fault and a result are never stored.** They are of one moment, and of one person.
- **A person says what goes in.** A test that was only tried stays on that person's computer. **Add to project** puts it in.
- **Adding, saving a changed one and taking one out are one step each**, in the history and for Undo. The files of older versions stay as long as a
  step, a branch or a revision names them, so each of them finds the test it had. **Clean up** removes those that nothing names.

## How it is read

- What comes in is read whole first. A field that is not known is refused, by name, and nothing is stored.
- Each thing in a test has its ID, beside the name it had. **An ID that the project does not have is said, and the step stays as it was given.**
  It is never replaced by another thing of that name without a word.
- The name of the attachment is the name of the test, and is blank inside the file. It stands once, and a test can be named anew, by a person or by a
  merge, without its file.
- No two tests have one name, in any case of letters.

## Two branches

A test that only one side changed comes over as it is. Where both changed it, or each added one of that name, a person picks: this
branch's, the other's, or **both**, the other one then with a number after its name. Two that are the same in every byte are one. Of the shared setup there is one,
so there the choice is between the two.

## On this computer

The window keeps its own list of tests for each project, as before. One that is in the project is linked to it, and says whether the project has it
like that. When it changes in the project, by an undo, an agent or a merge, the list follows, unless the test was changed here
as well: that one stays, and says so. Nothing that a person wrote is lost by following.
