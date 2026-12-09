# Regression workflow

How a change to LARP Winner is checked against the build before it. The script measures; a person
plays the scene and looks at the picture. Nothing here runs by itself, and nothing is uploaded.

## The scenes

Play each for three minutes or more, from the same save, with the same settings, on the same day
as the run it is compared with (runs hours apart are not comparable: see `PERFORMANCE.md`).

| Scene name | Where and what | Look for |
|---|---|---|
| `day-city-walk` | Dense city on foot at midday | Flickering shadows, objects appearing late, black or missing textures |
| `night-city-drive` | The same streets at night, driving | Light flicker, reflections on wet road and car paint, ghost trails behind lights |
| `fast-highway` | Highway at top speed for the whole run | Geometry and textures arriving late, trails behind the car, long frames |
| `interior` | Inside a building, then out through a door and back | Lighting jump at the door, dark interiors, ambient shading |
| `water` | Shore or pool, camera low over the water | Coloured edges, reflection flicker, foam and transparency order |
| `rain` | Any street in rain (wait for it or use a save with it) | Rain streaks ghosting, puddle reflections, volumetric light |
| `characters` | Close to several people, camera on hair and skin | Hair shimmer, outlines around characters, skin shading |
| `vegetation` | Park or countryside, slow pan across trees | Leaf shimmer, pop-in, shadows crawling |
| `long-session` | Any play of 40 minutes or more | Frame rate falling over time, memory rising, a freeze |

## One run

1. In `bin\extra-env.txt` add `LARP_FRAME_CSV=<a file path>` (and remove it afterwards: it writes a
   line per frame). Without it the script still records everything except the 1 % and 0.1 % lows.
2. Start the game, load the save, press F9 twice for the Rendering view, play the scene.
3. Take a screenshot at two fixed places per scene (Windows: Win+PrtScn; NVIDIA app: Alt+F1) and
   note anything from the "look for" column. Keep the pictures in a folder per build; compare by eye
   with the same places from the build before. Frame generation and temporal upscaling make two
   screenshots differ in every pixel, so a pixel comparison only works with both off.
4. Read these rows of the Rendering view while playing and note any that are not zero:
   "draws without a shader", "indirect draws dropped", "shaders the driver refused", "errors logged".
5. Quit from the game's menu.
6. Record it:

       py -I tools\regress.py record night-city-drive --csv <the CSV file> --note "what was changed"

7. After the same scene on the changed build:

       py -I tools\regress.py compare night-city-drive

   It prints both runs side by side and marks what got worse: average fps (3 %), 1 % low (5 %),
   0.1 % low (8 %), P99 frame time (5 %), frames of 120 ms or more, memory, draws dropped, errors,
   crash records, device removals. Two runs of the same build differ too: record the base twice
   first to see by how much, and do not read less than that as a change.

## What the script records

Average fps, the lowest second, draws a frame, 1 % and 0.1 % lows and P99 (from the CSV), frames
of 120 ms or more and the longest, seconds with draws dropped, shaders the driver refused, RAM and
video memory (first, last, most, and the rise per minute over the second half of a session of 20
minutes or more), the least free PC memory, errors, panics, device-removed lines, crash records
gained during the session, and whether the session ended in order. A figure the log does not hold is
left out, not filled in.

## A capture of the card's work

Where a fault shows only in one place and the list above does not explain it:

- `LARP_D3D12_DEBUG=1` in `extra-env.txt` for one run: Direct3D's own checks, written to the log
  (slow; not for measuring).
- `LARP_D3D12_DRED=1` for the run after a "device removed" crash: the log then names the last
  commands the card finished (costs a few percent while on).
- F10 switches one feature off at a time without a restart (upscaler, frame generation, ray
  tracing, speckle filter, the game's own anti-aliasing): the first one that makes the fault go is
  where to look. Put it back afterwards; none of them is a fix.

## Crashes

`%APPDATA%\GimzzyLarp\data\<id>\crashes.log` holds one entry per crash; the newest three dumps are
kept beside it. The launcher keeps the last six play logs only, so copy `logs\play.log` somewhere
else right after a crash, before starting the game again.
