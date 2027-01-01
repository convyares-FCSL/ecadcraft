Historical record (2026-12-25). Not current; see [user/checks.md](../../../user/checks.md), [design/electrical-modules.md](../../../design/electrical-modules.md).

# A wire fed from a power supply with no breaker between

Roadmap rows: CHK-21, CHK-22.

CHK-21: a wire fed from a power supply with no breaker between is protected only by the supply's own output current. Today such a wire gets no line at all.
 - Where a wire has no breaker or fuse upstream but a power supply with an output current: judge the wire by that current, in the words the breaker check uses, naming the supply.
 - A breaker or fuse nearer the wire still wins. A transformer is not this item: leave it as it is.
 - A supply with no output current filled in, or a wire with no rating to compare: the same treatment a breaker without one gets today. No new nag.
 - `rating {wire, protected_by: <supply>}` works for a rated supply; the refusal for an unrated one names the field the person must fill in.
 Steps that show it: place psu [100,200] -G1; place coil [100,150] -K1; setprop -G1 rating.current "20 A"; wire [[100,195],[100,155]] category dc24; renumberwires all;
 setprop wire 24V-01 length 2; checks rating-under, rating-no-device, rating-no-data => nothing; rating 24V-01 basis manual manual 3 => only a note that nothing protects it;
 rating 24V-01 protected_by -G1 => "-G01 has no rated current", which is untrue. Same with symbol mcb1 of 20 A works: "24V-01 carries 3 A; -F01 is 20 A".
CHK-22 (seen in the code, not tried): the joined-lines check takes a fuse bank's minus as a feed, so a short between two banks can read only "check that it is meant". Try it with a
 test first; the point data CHK-14 now uses says which points are feeds. If it is right already, keep the test and say so.
