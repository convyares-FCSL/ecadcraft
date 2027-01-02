# Translation glossary

One English term per idea, and the French and German used for it everywhere. The English words themselves
are defined in `glossary.md`; how catalogs and the review sheet work is in
`docs/developer/localization.md`. Every translation is a draft until a person checks it.

## Words with two meanings: one id per meaning

An English word that stands for two ideas gets a separate message id for each, so each language can use its
own word. Don't reuse one id for both.

| English | Meaning | French | German | Not to confuse with |
| --- | --- | --- | --- | --- |
| slot | a text slot in a symbol | emplacement de texte | Feld | a PLC slot |
| slot | a PLC slot in a node | emplacement de carte | Steckplatz | a text slot; a location (localisation) |
| panel | a part of the window | panneau | Bereich | the cabinet |
| panel / enclosure | the cabinet or box the devices are built into | armoire (coffret for a small wall box) | Gehäuse (Schaltschrank for a floor-standing cabinet) | a part of the window; never "enveloppe" |
| panel | the cabinet that holds the devices | armoire | Schaltschrank | a part of the window |
| tag | a device's tag (`-K01`) | repère | Kennzeichen | a PLC variable |
| PLC variable | a channel's name in the PLC program | variable automate | SPS-Variable | a device's tag |
| number | a noun: a wire number, a field | numéro | Nummer | the action |
| number | a verb: give numbers | numéroter | nummerieren | the noun |
| group | a noun: things kept together, the heading of a column | groupe | Gruppe | the action |
| group | a verb: put the rows or the cores together | grouper | gruppieren | the noun |
| rating | a device's rated value | calibre | Bemessungswert | what a cable carries |
| rating | a cable's current-carrying capacity | courant admissible | Belastbarkeit | a device's rating |
| capacity | what a source can give or an enclosure can lose (A, W) | capacité | Kapazität | what a cable carries; courant admissible, Belastbarkeit |
| current drawn | what a load takes when running (A) | courant absorbé | Stromaufnahme | what a source can give |
| load (%) | the current drawn, or the heat loss, against the capacity | charge | Auslastung | a load: a device (charge, Verbraucher) |
| heat loss | the heat a device gives off (W) | pertes thermiques | Verlustleistung | chaleur, dissipation, Wärme |
| inrush | the short current at switch-on (A) | courant d'appel | Einschaltstrom | pointe, Spitze |
| boost | more than rated for a short time (A) | boost | Boost | surintensité: an overcurrent |
| release | a noun: an issued set of documents | diffusion | Freigabe | the action |
| release | a verb: issue the documents | diffuser | freigeben | the noun |
| current | electric current (amperes) | courant | Strom | up to date |
| current | up to date: the current revision | actuel, actuelle | aktuell | electric current |
| Manufacturer Part No | the manufacturer's number for a part | référence fabricant | Herstellerteilenummer; the field's name is Herst.-Teilenr. | the supplier's number |
| Supplier Part No | the supplier's or stock number for a part | référence fournisseur | Lieferantenteilenummer; the field's name is Lief.-Teilenr. | the manufacturer's number |

Where English that two ids share is read by its English (a label kept in a table, or a word the page view draws),
`rekey-map.json` names the id it takes: "Current" reads as electric current, because the revision rows read
their own id; "Group" reads as the noun, and a button that groups holds the verb's id.

## Terms

| English | French | German | Notes |
| --- | --- | --- | --- |
| project | projet | Projekt | |
| page | folio | Seite | a drawing page, not a sheet of paper. French keeps "page" for the cover (page de garde), for a page of a list and for the keys |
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
| device with devices of its own: a sub-part | sous-élément | Teilkomponente | not "Unterteil", the base of a fuse |
| protective device | dispositif de protection | Schutzeinrichtung | |
| clamp (of a terminal) | raccordement | Klemmstelle | not "serrage", which is tightening |
| bulkhead | traversée de paroi | Wanddurchführung | |
| wire | fil | Draht | what is drawn and routed |
| conductor | conducteur | Leiter | the electrical path a wire carries |
| core (of a cable) | conducteur | Ader | |
| wire number | numéro de fil | Drahtnummer | |
| wire label | étiquette de fil | Drahtbeschriftung | not "repère", which is a tag |
| cross-section | section | Querschnitt | the field's English name is Size; a device's or a sheet's size is taille / Größe |
| net / potential | réseau / potentiel | Netz / Potenzial | |
| load (electrical) / a load (a consumer) | charge / récepteur | Last / Verbraucher | "last" (the latest) is letzte / zuletzt: German "Last" is always the load |
| junction | jonction | Verbindungspunkt | |
| reference arrow | flèche de renvoi | Verweispfeil | |
| other end | autre extrémité | anderes Ende | not "andere Seite", which reads as a page |
| caption | légende | Beschriftung | |
| reference / cross-reference | référence / renvoi | Verweis / Querverweis | |
| cable / gland | câble / presse-étoupe | Kabel / Kabelverschraubung | gland type: type de presse-étoupe, Verschraubungstyp |
| shielded / armoured (cable) | blindé / armé | geschirmt / armiert | |
| spare / used | réserve / utilisé | Reserve / belegt | |
| fixed (tag, number) | figé | fest | |
| provisional | provisoire | vorläufig | |
| function (`=`) / location (`+`) | fonction / localisation | Funktion / Einbauort | never "emplacement", which is a PLC slot |
| report | rapport | Bericht | |
| BOM | nomenclature | Stückliste | keep "BOM" where it names a file type |
| wire report / cable report | liste des fils / liste des câbles | Drahtliste / Kabelliste | |
| I/O list | liste des E/S | E/A-Liste | |
| PLC | automate | SPS | |
| node / channel (PLC) | nœud / voie | Knoten / Kanal | for slot, see above |
| revision | révision | Revision | |
| approved | approuvé | genehmigt | not the same as released |
| check (the Checks list) | vérification | Prüfung | |
| warning / error | avertissement / erreur | Warnung / Fehler | |
| preview | aperçu | Vorschau | |
| style (of a text, a box) | style | Stil | the text comes after it: "Style du repère", "Stil des Kennzeichens" |
| tag prefix | préfixe de repère | Kennzeichenpräfix | the letters before a tag's number |
| run (of texts in a line) | suite de textes | Textreihe | a run of trunking is a goulotte / Kabelkanal |
| target (of a terminal) | cible | Ziel | what its conductor goes to |
| basis (of a wire's or a cable's current) | base des valeurs | Wertebasis | datasheet, rating table or a typed figure |
| bundling | groupement | Häufung | |
| installation method | mode de pose | Verlegeart | |
| ambient (temperature) | température ambiante | Umgebungstemperatur | |
| in the field / in the panel | sur site / d'armoire | im Feld / im Schaltschrank | |
| safe state | état sûr | sicherer Zustand | |
| drain core | conducteur de drainage | Beidraht | |
| library | bibliothèque | Bibliothek | |
| standard (the project's) | norme | Norm | |
| default (a value used when none is set) | valeur par défaut | Vorgabe | never "Standard", which reads as the standard (norm) |
| settings | paramètres | Einstellungen | |
| history / branch / merge | historique / branche / fusionner | Verlauf / Zweig / zusammenführen | |
| undo / redo | annuler / rétablir | rückgängig / wiederholen | |
| save / save as | enregistrer / enregistrer sous | speichern / speichern unter | |
| snapshot | instantané | Momentaufnahme | |
| theme | thème | Design | |
| coil / contact / change-over contact | bobine / contact / contact inverseur | Spule / Kontakt / Wechsler | |
| fuse | fusible | Sicherung | |
| Manufacturer / Manufacturer Part No | fabricant / référence fabricant | Hersteller / Herstellerteilenummer | Supplier Part No is référence fournisseur / Lieferantenteilenummer; the English names are the list in [Fields](fields.md#shown-names) |
| part (in a device's part set) | article | Artikel | |
| box (a function or location box) | cadre | Rahmen | the same words as the page frame for now; a checker may choose words that keep the two apart |
| description | désignation | Beschreibung | |
| (no tag) | (sans repère) | (ohne Kennzeichen) | |

### Page types

| English | French | German |
| --- | --- | --- |
| Cover sheet | Page de garde | Deckblatt |
| Schematic | Schéma | Schaltplan |
| Network | Réseau | Netzwerk |
| Single-line | Unifilaire | Einlinienplan |
| Feed (single-line) | Départ | Abgang |
| Way (single-line) | Sortie | Abzweig |
| Panel layout | Implantation d'armoire | Schaltschrankaufbau |
| Report | Rapport | Bericht |
| Plain | Simple | Einfach |

A sentence that names a page type says it is one ("Le type Simple…", "Der Seitentyp Einfach…"), so the name is
not read as an adjective.

## Kept as written

`{placeholders}`, device tags and references, `Ctrl`/`Shift`/`Alt` shortcuts (German writes `Strg` for `Ctrl`; the Enter key is `Entrée` in French, and the space bar `Espace` and `Leertaste`), units, file names
and types (`PDF`, `CSV`, `DXF`, `JSON`), PLC types (`DI`, `DQ`, `AI`, `AO`), command words and the options
in a tool prompt's square brackets, ids with dots, product names. A trailing `…` and edge spaces stay.

## Style

Buttons and commands: French infinitive ("Enregistrer"), German infinitive or noun ("Speichern"). Formal
address: "vous", "Sie". Sentence case and punctuation as in the English. Short where the English is short.

The `?` that marks a doubtful value in Reports is a mark, not a question: French and German quote it,
"marquées « ? »", "mit „?“ markiert", so it is not read as asking something.

A command, panel or report named inside a sentence takes its translated name, the same words as its menu
entry: "Inspecter le projet", "Projekt untersuchen", never the English name left in the sentence.

A symbol that stands in the English as a word (the dash in "Leading - on tags", the `+` of a location, the `=`
of a function) keeps its meaning: say what it is and keep the symbol, "Tiret initial (-) devant les repères",
"Bindestrich (-) vor Kennzeichen". Never translate the words around it one by one.

A longer word in French or German is fine: the strip, the rail, form labels, panel headers and the Settings list
make room for it (they widen, wrap or step down a type size, and a table column starts as wide as its heading).
Don't abbreviate to fit.
