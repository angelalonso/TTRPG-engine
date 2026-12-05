# Next steps

- Please read 000_REQUIREMENTS_GUI.md and 000_REQUIREMENTS_LOGIC.md and take note of the rules of the program. Then check the following tasks and prove if there are incompatibilities between them. Last explain me the incompatibilities (if any) and ask for my confirmation before working on changes.

- On the race results plugin, the "Choose your approach" area with its options should be removed. Please confirm what it's function was before removing.
  - This plugin also needs a "refresh" button that re-reads the data from the results file, manually.
  *- Please move "Choose another results file" and "reset imported results(stay here)" to the same line where we have "refresh results file", and rename them to "Read results", "Reset" and "Choose file" (put the buttons in that order, from left to right)
  *- Remove the "How did .... finish" text and the textbox input below: it is no longer needed.
- After I get a manager of level 1 I already have an offer for the GT championship, even though it says I need a manager of level 4. please review why this may be and sort it out for this and any other similar inconsistencies you may find.
- Hot hatch 200 championship races dont seem to need new tires after each race. I am not sure if that is because my sponsor covers them OR there is an error in code. Please check for this and if you find an issue, correct for any similar situations. I also was able to race the hole championship without having a trailer (same task: check and correct if needed)
- I won the Hot Hatch 200 championship but it does not show on achievements. I can only see a previous championship I won, the amateur one. Maybe we need to save achievements and historic results somewhere, but please check the reason why it does not show up first.
  *- The issue is still there, I have copied over the save db file so that you can check what is wrong.
- The hot hatch 300 championship' test day and prelude both seem to give away points, when they should not. Please correct that and any other championship with this issue.
*- Career goals should show championships of higher level or with higher prices or higher paddock cred than the current championship OR the last one the player did(if the player is not enrolled on a championship).
*- Career pulse should propose the next race in the championship the player is enrolled in. If the player is not on any championship, propose track days or events happening in the next 30 days that have a higher level/prizes/paddock cred than the last one the player did. Right now the player is on HotHatch 300 and we get a proposal for N-GT, which is wrong (it should propose a progression)
- The load game screen needs a "Load" button that is greyed out until a saved game is selected. Then it should be a red button, to the left of the current upper buttons.
- Any "Today is day 200" message (or whatever the number) should show "05.Jul." (or whatever the date) instead.
- Any race on tracks with different layouts should be specific about the layout in use.
- The default description for the race on GTR2 would be:
" Go to 'Race Weekend' and choose:
Track: xxx
Car: www
Opponents: yyy
Race Time: zzz
Qualy session

, then complete the whole race and click below on the 'Continue button'"



- If there were changes (approved by me) that modified the way the program looks or works, please update 000_REQUIREMENTS_GUI.md and/or 000_REQUIREMENTS_LOGIC.md accordingly.

- Android version
