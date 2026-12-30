# Pending messages

A pull request that adds or changes on-screen messages puts them here as **one** JSON file of its own
(name it after the branch, for example `cables-pinout.json`), shaped `{locale: {id: text}}`:

```json
{
  "en": { "cables.pinout.title": "Pin-out" },
  "fr": { "cables.pinout.title": "Brochage" },
  "de": { "cables.pinout.title": "Pinbelegung" }
}
```

The build folds every file here into the catalogs, so `tr!` accepts the new ids at once. Parallel pull
requests never edit the same file, so they never conflict. On `dev`, someone runs
`cargo xtask i18n fold-pending` by hand to move them into `en.json`, `fr.json` and `de.json` and delete
the files. See `docs/developer/localization.md`.
