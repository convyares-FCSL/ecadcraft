## Settings by topic

- Settings opens on **Everyday**: the fifteen settings changed in the first week, on one page. Everything else is under **Advanced**, and Settings opens where you left it.
- **Search settings** finds every setting by its words, on whichever page it is.
- Under Advanced, Settings' list is five folding groups, each heading with its count of pages: **Project**, **Drawing**, **Content**,
  **Release** and **This computer**. Only the open page's group is unfolded; the arrows walk the list and Enter or
  Right opens.
- The old "Project sheet and numbering" fold is gone: its rows are on their topic pages (**Sheet and frame**, **Tags and
  numbering**, **References and contacts**, **Wires and cables**, **Revisions**), and **Page types** and **Text
  styles** are pages of their own. The revision scheme moved from Project info to **Revisions**.
- Each topic page lists its defaults (PLC, parts list, terminals and connectors, panel and power among them) with their
  origin and **Reset**; **Where it comes from** opens the chain in Standards, which still holds every default.
- **Terminals and connectors** sets the project's strip defaults: what each accessory and terminal type is bought as
  (Manufacturer, Manufacturer Part No, Supplier, Supplier Part No, Description), and the jumper bar length and markers per card a strip
  without its own takes. Each box writes when you leave it (one undo step); Esc puts it back. Until now these were
  set only with `strippart` and `strip` and `project: true`.
- In any Settings text box, Esc now leaves the box first; the next Esc closes Settings.
