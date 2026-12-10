<!-- Thanks for contributing! Pull requests go into `dev`. CONTRIBUTING.md has the house rules. -->

## What it does

<!-- What changes for a person using ECAD (or for a developer), and why. A screenshot helps for anything visible. -->

## Where it comes from

<!-- The issue or discussion: "Fixes #123", "Closes #123" or a link to the Proposals thread. -->

## What ran

<!-- Say what you ran and what you did not. A check that did not run is not a pass. -->

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo xtask test-changed`
- [ ] `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- [ ] `cargo xtask layers`
- [ ] Tried it in the app (say how)

## Checklist

- [ ] One change, nothing the change does not need
- [ ] A bug fix adds a test that fails without it
- [ ] The user guide, READMEs and comments the change affects are updated
- [ ] No copied code, symbols or wording from another product; any new asset has a row in `ATTRIBUTION.md`
- [ ] No secrets, personal details or real customer material in code, tests or screenshots
- [ ] No changes to `.github/workflows/` (those go in a pull request of their own)
