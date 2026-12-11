# Next steps

- Please read 000_REQUIREMENTS_GUI.md and 000_REQUIREMENTS_LOGIC.md and take note of the rules of the program. Then check the following tasks and prove if there are incompatibilities between them. Last explain me the incompatibilities (if any) and ask for my confirmation before working on changes.

- We need a way to "import" new classes of cars, tracks, races, championships... that is sort of automated, maybe using the dataset editor. 
  - The idea is that when I decide to make public this program, I can later create an add-on with a new set of cars, championships, tracks, races (included htmls and images) and the user only has to click a button to add it (maybe from a zip file).
  - This new set of cars, tracks, championships... would be put on top of the existing dataset. For instance we now have UK-based plus N-GT and GT, and I would like to add a Japanese progression, or an openwheeler progression with formula 4, 3, 2 and 1 and some tracks...
- Please modify messages like this on a race: "Requirements not met
Event: Cannot enter 'Hot Hatch 300 Championship Rd. 5 - Round 3: Silverstone': an eligible vehicle is required (allowed: Hot Hatch 300 - Alfa Romeo Giulietta, Hot Hatch 300 – Fiat Punto Evo, Hot Hatch 300 – Ford Focus Evo, Hot Hatch 300 – Mazda 3 Mazdaspeed, megane, Hot Hatch 300 – VW Golf GTI, Helmet).
Hot Hatch 300 – Renault Megane RS: Cannot enter 'Hot Hatch 300 Championship Rd. 5 - Round 3: Silverstone': an eligible car is required (allowed: giulietta;punto;focus;mazda3;megane;vwgolf;helmet)." for something simpler like "Requirements not met: an eligible car is required (giulietta, punto, focus, mazda3, megane or vwgolf)"
- Please modify messages like "Race PluginBefore you continue 
GTR2 INSTRUCTIONS: HOT HATCH 300 CHAMPIONSHIP RD.5 - ROUND 3:
SILVERSTONE
GTR2 SETUP
Start GTR2 and select Hot Hatch 300 Championship - Round 3: Silverstone.
Use the event track and continue the required car/equipment: giulietta, punto, focus, mazda3, megane, vwgolf, helmet.
Run the event, then continue to import or enter the results in the engine."

For something like:
"GTR2 Instructions for most fidelity:
Enter 'Race Weekend'
- Circuit: Silverstone
- Class: Hot Hatch 300
- Car: Renault Megane
- Choose just one qualifying session
- Distance: 10 Laps
- Race Start Time: 15:00
- Start Grid: Rolling
- Opponents: 19
... and adapt the rest to your skills."

- I want IF POSSIBLE to stabilize the dataset versions to just the current one, and move on from there. There are no other versions out there that would need a migration as of now, and so it is a good moment in time to just make this version the only proper one, and move on from here if we later needed newer versions. Maybe make this version 1.

- If there were changes (approved by me) that modified the way the program looks or works, please update 000_REQUIREMENTS_GUI.md and/or 000_REQUIREMENTS_LOGIC.md accordingly.

- Android version
