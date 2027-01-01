Historical record (2026-12-26). Not current; see [user/reports.md](../../../user/reports.md), [design/bom.md](../../../design/bom.md).

# A wrong part never reaches the BOM

Roadmap rows: WIR-80, DEV-75, WIR-70, WIR-78, WIR-71, CHK-27, TOOL-19.

WIR-80, first: a wrong part never reaches the BOM. One rule in `WireDraws::bought_as`: a type's part counts only when size AND colour are the type's own; else the one type with that size and colour and the same insulation; two types that name
 the same part count as one; else the part is blank. And a ferrule is never lost: a wire with a known size and no such type still counts its ferrules, by size, with the part blank, as the wire itself does.
DEV-75: mpcb: trip class (as the overload relay has it), rated voltage, rated current, poles; psu and transformer: rated input frequency. One table offers and takes (DEV-74).
WIR-70: such a wire is refused in words, or the doubled point dropped where a tool makes it by a double click; its line never ends on a point without joining it.
WIR-78, WIR-71: a counting test each, with the time before and after from a normal program.
CHK-27: as the row says. Rated secondary current typed or worked out: from one function (circuits/upstream uses it).
TOOL-19: the tests wait for the answer itself, with a long outer limit (minutes) that only a hang meets. Not a longer sleep. Nothing is skipped, and none does less than today.
