Historical record (2026-12-26). Not current; see [developer/testing.md](../../../developer/testing.md).

# Three tests that wait for the right thing

Roadmap rows: DEV-83, DEV-84, DEV-85.

Rows in docs/roadmap.md say what fails. Never weaken a test: DEV-83 gets real cases for the output set changes and for those of the report commands if they lack one, with what the Raw and Readable views must show; DEV-84 waits for the word the inspector now writes; DEV-85 waits for the state it needs (autosave held back in the test), not for the clock. Run DEV-85's test 20 times on a busy machine.
