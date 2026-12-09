larp, GIMZZY build, for GTA VI, Xbox Series files.

1. configure.cmd     once: asks for the game's folder (the one with game_scarlett_master.exe).
                     Then asks where the shader cache goes. Run it again to change either.
2. play.cmd          starts the game: asks for Series X or Series S, the resolution, and the
                     ultrawide mod (experimental). The first time it also asks which drive or
                     folder the shader cache goes to, and about an NVIDIA driver setting.
                     Keep the intro video with -Intro: play.cmd -Intro
   change-cache.cmd  asks again where the shader cache goes. Close the game first.

options.ini          the frame-rate cap, the game's budget for streamed textures (lower it for a
                     card whose memory fills), audio, mouse and keyboard, and whether to wait for
                     shader compiling; read at each launch, the file explains each line.

In the game: F9 shows the performance dashboard (frame rate and time, GPU, memory, stutter causes); F10 the settings menu:
the upscaler (DLSS or FSR) with its mode and sharpening, frame generation (by DLSS or FSR), fullscreen and
Reflex, the frame-rate cap, a texture cache cap and the menu's background picture, kept for the next
launch.

Plays with a controller or mouse and keyboard (keys in KEYBOARD.txt, bin\bindings.ini).

What runs write: the shader cache where you chose (made during the first runs, so the first
loads are slow); saves, settings and logs in %APPDATA%\GimzzyLarp. To hand on a problem:
%APPDATA%\GimzzyLarp\logs\play.log. bin\ is the program.

To update: unpack the new package into a new folder and move game-dir.txt (and cache\, if you kept
it in the game folder) over; saves stay in %APPDATA%; options.ini comes with the package, so set
your values again.

Needs Windows 10/11 x64 and an NVIDIA card with a current driver.

TROUBLESHOOTING
---------------
The game closes at once after play.cmd (exit code -1073740791 or 0x887A0004):
  - Run fix-gpu.cmd. It checks your Windows build, the files in bin\ (SDL3.dll,
    D3D12\D3D12Core.dll, larp.exe), downloaded-file marks, and which graphics card
    Windows picks. On a laptop or a PC with an Intel/AMD iGPU plus an NVIDIA card,
    Windows often starts the game on the weak one: fix-gpu.cmd can set the strong one
    (it asks first; it changes only your account's graphics preference).
  - Make sure your antivirus did not quarantine anything in bin\.
  - Update the NVIDIA driver; Windows 10 needs 22H2 or later (or use Windows 11).
  - Still failing: send %APPDATA%\GimzzyLarp\logs\play.log.

