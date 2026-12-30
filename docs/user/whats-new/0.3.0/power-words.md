## Checks, power and simulation

### Power and heat

- An enclosure's heat is typed in one place, the section **Heat** of its Properties, in Panels, on its layout page and in Calculations: how it stands, the ambient and inside limit, its heat transfer, the minimums of a heated one, and now **other loads**, heat that no device of the project gives off.
- It says the temperature inside and what that rests on (`36.7 °C, from 20 W and +CAB1's surface; 3 devices have no heat loss typed`), and which temperature the panel wires are rated at: the higher of that and the panel temperature typed. A wire rated at it says so in its Rating.
- **Heat load (%)** in the Panels list is always that of the project as it is now; it could be one change behind, or blank until Calculations had been opened.
- **Diversity groups** are set in Settings ▸ Panel, power and ratings, and a load's group in its own Properties.
- **Cooling or heating** in a device's Properties says what it is: a fan, a filter fan, a heater, an air conditioner, a heat exchanger, or **Custom** with a name of your own. Its figures are typed from the datasheet below it, and count in the heat of the enclosure it stands in.
- The enclosure's Heat names each cooler with what it counted, and each one it left out with why (`-E10 not counted: no airflow typed`). The temperature is with the cooling running all the time; no usual figure is ever put in for a blank one.
- An enclosure with an air conditioner may have an inside limit at or below its ambient.
- One word means one thing in Power, Heat, Properties, Checks, Help and the exports: **Capacity**, **Current drawn**, **Load (%)**, **Heat loss**, **Inrush** and **Boost**. **Rating** is the manufacturer's figure, as typed.
- A device's Supply current is now **Current drawn**, its Peak current **Inrush**, its Peak limit **Boost** and its Dissipation **Heat loss**; a wire's or cable's typed Load is **Current drawn**.
- For agents, `climate` takes the kind alone (`fan`, `air_conditioner`…) and each figure has a key (`airflow`, `cooling_power`…); `heat` lists coolers and heaters as `climate`, in place of `fans` and `heaters`.
- For agents the keys follow: `heat_loss`, `current_drawn`, `inrush`, `boost`, `backplane_capacity` and `backplane_current_drawn`; `rating` takes `current_drawn`.
