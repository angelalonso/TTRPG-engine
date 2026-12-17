# Next steps

- Please read 000_REQUIREMENTS_GUI.md and 000_REQUIREMENTS_LOGIC.md and take note of the rules of the program. Then check the following tasks and prove if there are incompatibilities between them. Last explain me the incompatibilities (if any) and ask for my confirmation before working on changes.

- The managers now need a reshuffle, maybe even create their funcionality on a plugin (in python like the other plugins).
  - The plugin should know about the current status of the player, results, xp, cred, current championship...
  - It should also know the different progressions.
  - It should know about the different sponsors and their "scope"
  - With that information, it should be able to identify the current progression for the player.
  - Then, when we click on crew > "view details" on the manager's card, it should not show the current HTML but the path in which the player is right now (maybe reusing some parts of the progression map in the dataset editor, but since it's programmed in python, the plugin should probably use a similar library)

- If there were changes (approved by me) that modified the way the program looks or works, please update 000_REQUIREMENTS_GUI.md and/or 000_REQUIREMENTS_LOGIC.md accordingly.

- Android version
