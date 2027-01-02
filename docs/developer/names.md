# Names in code

The name in code of each word of the [glossary](../reference/glossary.md). The glossary says what the word means; this page is for whoever
reads or writes the code, a project file or a command. Words not listed have the glossary's own name, or none.

- **"Terminal" alone is never a code word:** a type, field, module, file or function says `ConnectionPoint`, `TerminalBlock` or
  `TerminalStrip`, whichever it means.
- **Areas and folders** are the glossary's plural nouns: `references`, `cables`, `terminal_strips`, `connectors`, `devices`, `circuits`,
  `reports`.
- **`references`** is the one word for every cross-reference, in areas, modules and views: not "xref", "cross-refs" or "refs".
- **`draw`** is making something visible on a page or screen. Never "look" for the same thing.

## Objects, their ops and their parameters

| Object | In code | Ops | In a project file and in commands |
| --- | --- | --- | --- |
| connection point | `ConnectionPoint`, `ConnectionPointId` | `AddConnectionPoint`, `RemoveConnectionPoint` | `connection_point(s)`; the command `addconnectionpoint` |
| device | `Device`, `DeviceId`; what it is, `DeviceType`; a sub-part's device, `PartOf` | `CreateDevice`, `DeleteDevice`, `SetDeviceDefinition`, `ModifyDevice` | `device(s)` |
| conductor, wire | `Wire`, `WireId` | `CreateWire`, `DeleteWire`, `ModifyWire` | `wire(s)` |
| terminal strip | a device whose type is `DeviceType::TerminalStrip`; `TerminalStrip` | | its jumper bars are `TerminalStrip.jumper_bars`, and the parameter `jumper_bar` |
| cross-reference | `references` | | the commands `references` and `cablereferences` |

A `ConductorId` is the conductor's lasting identity, kept when its wire is rewritten (its `WireId` changes), and `NumberBy::Conductor` numbers
by it.

## Words that are not on screen

| Word | In code | Means |
| --- | --- | --- |
| **representation** | `Representation` | The model's link between a subject (a device, a conductor, a cable) and what draws it on one page: a symbol, a drawn outline, a wire's route, a cable's slash or reference. |
| **definition** | `Definition` | A symbol's shape and its connection points, embedded in the project. |
| **kept copy** | `Asset` | The bytes of a file the project keeps in itself (an underlay's DXF, a part view), by their hash. |
| **fingerprint** | `Fingerprint` | The SHA-256 of a panel exchange file's canonical content; a panel drawing file names the one its 3D design was built from. |
| **in 3D** | `in_3d` | What the 3D program last said of an enclosure, a device or a panel item, kept beside ECAD's own values. |

## Wires, cables, strips and connectors

| Word | In code |
| --- | --- |
| **terminal block** | `TerminalBlock` |
| **jumper bar** | `JumperBar` |
| **item** of a strip | `TerminalStrip.items` |
| **terminal label** | `TerminalBlock.levels` |
| **fuse terminal block** | protection type `FuseTerminalBlock` |
| **connector** | `Connector` |
| **saved connector type** | `SavedConnector` |
| **wire type** | `WireType`; a wire's choice is `wire.type` |
| **gland type**, an end's gland | `GlandType`, `EndGland` |
| **custom type** | a style record of the kind `custom` (`RecordKind`) |
| **reference arrow** | `continuation` in files and commands |
| **report** | `Report` |

## Panel layout

| Word | In code |
| --- | --- |
| **enclosure** | `Enclosure` |
| **mounting plate** (plate) | `Face::Plate` |
| **door** | `Face::DoorOutside`, `Face::DoorInside` |
| **wall** | `Face::is_wall` |
| **face** (side) | `Face` |
| **panel layout page** | `PageKind::PanelLayout` |
| **view** | `View`, `ViewSet` |
| **footprint** | `Role::Footprint` |
| **depth view** | `View::Depth`, `DepthFrom` |
| **plate to door** | `Enclosure::room` |
| **depth behind** | `Datasheet::behind` |
| **rail position** | `Datasheet::rail_at`, `Document::middle_of` |
| **panel item** | `PanelItem` |
| **rail** | `PanelItemKind::Rail` |
| **trunking** | `PanelItemKind::Trunking` |
| **cut-out** | `PanelItemKind::CutOut`, `Datasheet::cut_out` |
| **fitted plate** | `PanelItemKind::FittedPlate`, `PlateUse` |
| **datasheet values** | `Datasheet` |
| **consumable** | `OnBom::Consumables` |
| **stock length** | `PartLine::stock_length` |
| **panel standard values** | `panel.*` registry entries |
| **panel exchange file** | `PanelExchange` |
| **exchange folder** | `Folder` |
| **underlay** (background drawing) | `Underlay` |
| **part view** | `Picture`, `SheetIn3d` |

## Power

| Word | In code |
| --- | --- |
| **capacity** (A, W; a backplane's in mA) | `SourceBudget::capacity`, `EnclosureBudget::capacity` |
| **current drawn** (A; from a backplane in mA) | `current_drawn` |
| **load** (%) | `load()` |
| **heat loss** (W) | `heat_loss` |
| **other load** (W) | `OtherLoad` |
| **inrush** (A) | `inrush` |
| **boost** (A) | `PowerValues::boost` |
| **diversity group** | `DiversityGroup` |
| **warn level** | `power.warn_level` |
| **potential kind** | `PotentialKind` |
| **test pulse** | `TestPulse`, `PointPulse` |
| **neutral and earth bond** | `WiringSettings::neutral_earth_bond` |
| **fed by** | `PotentialDef::fed_by` |
| **power values** | `PowerValues` |
| **cooling or heating** | `Climate` |
| **cooling power** (W) | `CoolingPower` |
| **cooling per kelvin** (W/K) | `ClimateFigure::CoolingPerKelvin` |
| **installation** | `Installation` |
| **heat transfer** | `HeatTransfer` |
