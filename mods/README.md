# Mods for larp-winner

The main build has no mods. Each folder here is one optional mod you copy in yourself.

## open-interiors (Open Access v10)

Opens the game world up: unlocks doors as you walk up to them, clears the story's "unavailable"
flag on 733 places, keeps your weapons usable indoors, and can teleport you to named interiors.

**Needs VISE 0.3.1** (a third-party script loader for the port, not included here and not ours).
Install VISE into `bin\` first by its own instructions, and check that its menu opens (F4 or Insert).

Install:

1. Close the game.
2. Drag the `scripts` folder from `mods\open-interiors\` into `bin\`. If Windows asks, merge the
   folders: the mod adds `scripts\open_access.luau` and four `scripts\lib\open_access_*.luau` files
   and replaces nothing of VISE's.
3. Start the game. In the VISE menu: Extensions > Open Access.

Remove: delete `bin\scripts\open_access.luau` and `bin\scripts\lib\open_access_*.luau`.

Notes:

- Use a separate save while it is on. It changes what the story allows.
- v10 leaves four places alone on purpose: Leonida State Prison, Dept. Of Corrections, Jason's House
  and Watson Bay Safehouse. With those forced open (v9), a player saw Lucia playable while the story
  has her in jail. That change is checked in a mock of the game; in the game v10 has since loaded and run in several sessions (733 places cleared, no failed calls), but nobody has replayed the jail part of the story with it.
- "Unlock all story places" is a switch in the menu; turn it off if anything about the story looks wrong.
- The lists of places and interiors come from rage.tools vi-data (build xboxsx-930).
- Tested on GTA VI 1.0.2.1 (Xbox Series files) with VISE 0.3.1 on one PC.
