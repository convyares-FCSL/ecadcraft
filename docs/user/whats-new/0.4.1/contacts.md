## Checks, power and simulation

- **The load of a breaker in a project you already have can rise.** What is behind the outputs of a safety relay, or behind the DC OK contact of a power
  supply, now counts in the breaker that feeds it, as behind any other contact. Until now it counted nowhere. Look at **Power** and **Checks** again: a
  breaker or a wire that was within its rating may now be over it. See [Which points are a contact](../../power.md#which-points-are-a-contact).
- A copy of a built-in contact, contactor or switch is followed as the built-in one is, whatever its points are marked with. That too can add to a load.
- Checks, Power and Simulation now agree on which points of a device make a pole or a contact. A wire round a pole you marked yourself, or a pole of it
  left open, is now in Checks.
- A breaker with its neutral marked `N` on both sides has that pole in Simulation and in Checks.
- For a breaker marked `R`, `S`, `T` and `U`, `V`, `W` Checks proposes `R` with `U`, no longer `R` with `S`.
- A test pulse is followed through a switch-disconnector.
