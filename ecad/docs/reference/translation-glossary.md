# Translation glossary

One English term per idea, and the French and German used for it everywhere. The English words themselves
are defined in `glossary.md`; how catalogs and the review sheet work is in
`docs/developer/localization.md`. Every translation is a draft until a person checks it.

## Words with two meanings: one id per meaning

An English word that stands for two ideas gets a separate message id for each, so each language can use its
own word. Don't reuse one id for both.

| English | Meaning | French | German | Not to confuse with |
| --- | --- | --- | --- | --- |
| slot | a text slot in a symbol | emplacement de texte | Feld | a PLC card slot |
| slot | a PLC card slot in a rack | emplacement de carte | Steckplatz | a text slot |
| panel | a part of the window | panneau | Bereich | the cabinet |
| panel | the cabinet that holds the devices | armoire | Schaltschrank | a part of the window |
| tag | a device's tag (`-K01`) | repère | Kennzeichen | a PLC variable |
| tag | a PLC variable | variable automate | SPS-Variable | a device's tag |
| number | a noun: a wire number, a field | numéro | Nummer | the action |
| number | a verb: give numbers | numéroter | nummerieren | the noun |
| rating | a device's rated value | calibre | Bemessungswert | what a cable carries |
| rating | a cable's current-carrying capacity | courant admissible | Belastbarkeit | a device's rating |
| release | a noun: an issued set of documents | diffusion | Freigabe | the action |
| release | a verb: issue the documents | diffuser | freigeben | the noun |

## Terms

| English | French | German | Notes |
| --- | --- | --- | --- |
| project | projet | Projekt | |
| page | page | Seite | a drawing page, not a sheet of paper |
| sheet (paper) | feuille | Blatt | the paper size and frame |
| frame / title block | cadre / cartouche | Rahmen / Schriftfeld | |
| column / row (of the frame) | colonne / ligne | Spalte / Zeile | |
| device | appareil | Betriebsmittel | the real part, not its drawing |
| symbol | symbole | Symbol | the drawing of a device |
| connection point | point de connexion | Anschlusspunkt | "pin" only where space is tight: broche / Pin |
| terminal block | borne | Klemme | one unit on the rail |
| terminal strip | bornier | Klemmleiste | a tagged run of terminal blocks |
| level (of a terminal block) | étage | Etage | |
| jumper bar | barrette de pontage | Steckbrücke | a part on the strip, not a wire |
| bridge (of real wire) | pont | Brücke | a wire, not a jumper bar |
| end stop / end plate / partition / marker | butée / flasque / cloison / repère de borne | Endhalter / Abschlussdeckel / Trennplatte / Markierer | |
| connector / plug / socket | connecteur / fiche / embase | Steckverbinder / Stecker / Buchse | |
| bulkhead | traversée de paroi | Wanddurchführung | |
| wire | fil | Draht | what is drawn and routed |
| conductor | conducteur | Leiter | the electrical path a wire carries |
| core (of a cable) | conducteur | Ader | |
| wire number | numéro de fil | Drahtnummer | |
| cross-section | section | Querschnitt | |
| net / potential | réseau / potentiel | Netz / Potenzial | |
| junction | jonction | Verbindungspunkt | |
| continuation arrow | flèche de renvoi | Fortsetzungspfeil | |
| other end | autre extrémité | anderes Ende | not "andere Seite", which reads as a page |
| caption | légende | Beschriftung | |
| reference / cross-reference | référence / renvoi | Verweis / Querverweis | |
| cable / gland | câble / presse-étoupe | Kabel / Kabelverschraubung | |
| spare / used | réserve / utilisé | Reserve / belegt | |
| fixed (tag, number) | figé | fest | |
| provisional | provisoire | vorläufig | |
| function (`=`) / location (`+`) | fonction / emplacement | Funktion / Einbauort | |
| report | rapport | Bericht | |
| BOM | nomenclature | Stückliste | keep "BOM" where it names a file type |
| wire report / cable report | liste des fils / liste des câbles | Drahtliste / Kabelliste | |
| I/O list | liste des E/S | E/A-Liste | |
| PLC | automate | SPS | |
| rack / card / channel | rack / carte / voie | Baugruppenträger / Baugruppe / Kanal | for slot, see above |
| revision | révision | Revision | |
| approved | approuvé | genehmigt | not the same as released |
| check (the Checks list) | vérification | Prüfung | |
| warning / error | avertissement / erreur | Warnung / Fehler | |
| preview | aperçu | Vorschau | |
| library | bibliothèque | Bibliothek | |
| standard (the project's) | norme | Norm | |
| settings | paramètres | Einstellungen | |
| history / branch / merge | historique / branche / fusionner | Verlauf / Zweig / zusammenführen | |
| undo / redo | annuler / rétablir | rückgängig / wiederholen | |
| save / save as | enregistrer / enregistrer sous | speichern / speichern unter | |
| snapshot | instantané | Momentaufnahme | |
| theme | thème | Design | |
| coil / contact / change-over contact | bobine / contact / contact inverseur | Spule / Kontakt / Wechsler | |
| fuse | fusible | Sicherung | |
| maker / part number | fabricant / référence | Hersteller / Artikelnummer | |
| description | désignation | Beschreibung | |
| (no tag) | (sans repère) | (ohne Kennzeichen) | |

## Kept as written

`{placeholders}`, device tags and references, `Ctrl`/`Shift`/`Alt` shortcuts (not `Strg`), units, file names
and types (`PDF`, `CSV`, `DXF`, `JSON`), PLC card types (`DI`, `DQ`, `AI`, `AO`), command words and the options
in a tool prompt's square brackets, ids with dots, product names. A trailing `…` and edge spaces stay.

## Style

Buttons and commands: French infinitive ("Enregistrer"), German infinitive or noun ("Speichern"). Formal
address: "vous", "Sie". Sentence case and punctuation as in the English. Short where the English is short.
