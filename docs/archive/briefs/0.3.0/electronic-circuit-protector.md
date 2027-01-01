Historical record (2026-12-26). Not current; see [user/circuits.md](../../../user/circuits.md), [user/checks.md](../../../user/checks.md).

# An electronic circuit protector as a device of its own

Roadmap rows: CHK-26.

First, one small commit: the rated input frequency takes what a plate says: 50, 60, 50/60 or 47-63 Hz, as typed values (one or two, or a range), wherever a rated frequency stands.
CHK-26: a device of its own in every panel with a 24 V supply: one feed in (+, and 0 V where it has it), several channels out, each with a rated current that can be SET (say 2, 4, 6, 10 A), some with a signal contact and a reset input. One tag (-F),
 channels named as its terminals are.
 - Its kind is typed, not a fuse bank in disguise: poles, channels, In for each channel, and the range it can be set to. The channel's In is what everything after it is sized for; the supply's exception (CHK-23, circuits/upstream.rs) counts its channels
   as breakers: a channel with a wire and no In is unknown, so no exception. Power adds up its loads by channel. A channel loaded over its In is the check breakers have.
 - A symbol for the starter library drawn from its function (a feed, and for each channel a breaker with an electronic trip), in IEC style, our own drawing; number of channels chosen when placing (2, 4, 8, other). Symbols are library data, so
   nothing hardcoded beyond the starter library's own file. Channels can stand on the pages where their loads are, as contacts of a relay do.
 - Checks, Help topics and the guide as the rules say. Picture: one placed with four channels.
