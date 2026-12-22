# Addedami for emulators

The [first Windows x64 beta](https://github.com/anxhk7/Addedami/releases/tag/v0.4.0-beta.1)
is available. This branch includes changes for **0.4.0-beta.4**. The main screen
puts game covers, console filters and search together. The launcher runs as
a single native process using Rust and egui through eframe. It replaces
the Electron app, whose last release was 0.3.0.

## Try it

### Install

Find the [release](https://github.com/anxhk7/Addedami/releases) for
your version. Download the installer and its matching `.sha256` file
into the same folder. In PowerShell, check the download from that folder.
Set `$setup` to the exact filename of the version you downloaded.

```powershell
$setup = 'Addedami-0.4.0-beta.4-x64-Setup.exe'
$expected = (Get-Content -LiteralPath "$setup.sha256" -Raw).Trim()
$actual = (Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash
if ($expected -ne "$actual  $setup") { throw 'Checksum mismatch. Stop and download both files again.' }
```

If the check succeeds, run the installer and open **Addedami** from
Start. Setup installs for the current user under
`%LOCALAPPDATA%\Programs\Addedami`. The package includes the runtime and
app icon. Installed copies can run without the Rust toolchain. The
installer is unsigned and Windows may show a warning.

The installed app checks GitHub for a newer release when it starts and
under **Settings → About**. It downloads the installer, checks it against
the release's `.sha256` file and offers **Restart to update**. To repair
Addedami, close it and run the installer again. To remove it, open
**Settings → Apps → Installed apps** and uninstall **Addedami**. Uninstall
keeps the library, covers, games and emulator settings.

**Coming from the preview (0.4.0-beta.2 or earlier) or 0.3.0?** Uninstall
**Addedami Native Preview**, then install this one. The preview's library
carries over. To bring over a 0.3.0 library, import it from **Settings →
Advanced** before you uninstall 0.3.0, which is the **Addedami** entry
with version 0.3.0 in Installed apps.

### Run from source

Use Windows x64, stable Rust (MSVC), the Visual Studio C++ build tools and a
Windows SDK. From the repository root run

```powershell
cargo run --manifest-path native/Cargo.toml --release --locked
```

The app reads emulator entries, folder exclusions, favorites, custom titles,
icons and covers from `%APPDATA%\Addedami`. It leaves those files alone.
The Rust app saves its own changes in
`%LOCALAPPDATA%\Addedami Native\library.sqlite3`. SQLite is bundled.

- Choose a console, or press **Ctrl+F** to search the current view. Clear
  the search with **×** to keep the selected console or collection.
- The bar along the bottom has **All**, **Favorites** and **Hidden** at the
  left, your consoles, stores and pages in the middle, and **Scan again** and
  **Settings** at the right. The menu button at the top right, or a right-click
  on an empty spot, opens the library menu.
- Switch any view between **Grid** and **Carousel** in the library menu, with
  **V** on the keyboard, or **View** (Back) on a controller. Each view
  remembers its own layout, defaulting to **Grid**, and keeps the selected
  game when you switch. In **Carousel**, click a side case or scroll the mouse
  wheel to step through covers, and click the center case or press **Enter**
  to play.
- Under **Sort by** in the library menu, sort any view **A to Z** or in **Your
  order**. **All games**, **Favorites**, **Hidden** and the pages you make can
  also sort **By source**, which keeps each console's and store's games
  together. Each view remembers its choice.
- In **Your order**, drag cards in **Grid** to arrange them, or select one and
  press **Alt** and an arrow key, which works in **Carousel** too. **Esc**
  cancels a drag. Each view has its own order, and new games go last. Clear the
  search first: results can't be arranged. A finger scrolls instead of dragging.
- Choose **Select games** in the library menu in **Grid**, or **Ctrl**+click
  and **Shift**+click, to pick several games, then **Remove…** them together.
  Files and programs you added leave the library. Games that scans find, and
  ROMs in archives, move to **Hidden**, where selecting lets you unhide
  several at once. Nothing is deleted from disk.
- Under **Settings → Appearance**, choose a light or dark theme, or follow
  Windows. Pick an accent color there, or make your own with **Custom**. Text,
  panels and menus take on its hue.
- Right-click a card to favorite a game, or choose **Customize** there to
  rename or hide it. **Hidden** lists games you can unhide. **Reset game
  edits** restores the title, visibility and favorite status from the source
  and takes the game off its page. Renaming leaves the filename intact.
- An open console or store shows its logo at the top and lights the background
  in its own color.
- Make your own pages with **New page…** in the library menu. Right-click a
  card and choose **Customize → Move to page** to put it on one, or **New
  page…** there to make a page for it. A game is on one page at a time and
  leaves its console or store; **All games** and **Favorites** still show it.
  **Back to** in the same menu returns it. Right-click a page in the bottom
  bar to change its name or icon, or to remove it. Removing a page sends its
  games back and deletes nothing.
- Click a card to play. For an automatically detected executable, verify
  its path the first time you use it each session. A matching filename
  alone cannot establish that a file is trustworthy.
- Under **Show in library**, click a chip to show or hide
  **Emulators**, **PC ports**, **Steam**, **Epic Games**, **GOG**, **Riot
  Games**, **Microsoft Store**, **Other PC games** or **Programs**, in any mix.
  The first-run welcome asks, and the chips stay in **Settings → General**. The
  same choices are under **Filters** in the library menu.
  Hidden kinds leave every view and count. Scans still find them, and their
  edits are kept for when you turn them back on.
- Open **Settings → Emulators** to choose a recognized executable or attach a
  games folder to it. These choices survive restarts.
  **Use default** clears an executable override. **Remove** forgets a
  manually added folder. A game can still appear through another source.
- **Scan notes**, under **Settings → Library**, lists problems and cached disc
  header counts. When a scan finds an issue, **Scan again** shows a dot and the
  library menu links to the notes.
- Under **Settings → Library**, choose **Add mixed folder** to scan one folder
  for all installed emulators. Open **Review matches** to assign a console and
  emulator to an uncertain file. These files stay out of the playable grid
  until resolved.
- Choose **Add game files…** there to select one or more games without scanning
  their parent folders. You can also drop files and folders together from
  Explorer. Each dropped folder becomes a mixed folder. Dropping a whole
  drive or network share scans it just like **Add mixed folder**. Choose a
  specific subfolder to narrow the scan. For a multi-track disc, select the
  CUE or GDI sheet and keep its tracks beside it.
- After a scan, the message shows new cards and files that need review.
  A saved path can point to a game already in the library. **Scan notes**
  lists unsupported saved paths. Closing during the initial file check
  cancels that batch. Once the save starts, the app waits for it to finish.
- Find saved files under **Settings → Library → Individual game files**.
  **Remove** forgets the path and leaves the game on disk. A game may
  still appear through a scanned folder or an imported library. Reconnect
  an offline drive and choose **Scan again** to pick up missing files.
- Right-click a card and choose **Manage → Choose console & emulator** to
  change the match for that file. **Use automatic matching** clears the override
  and keeps your game edits and chosen cover.
- After moving a manually added folder, choose **Locate** beside the saved
  path. Game edits and manual matches follow the relative paths under that folder.
  A conflict cancels the change. If a drive is offline, the app keeps its
  choices and edits. Reconnect the drive and choose **Scan again**.
- Right-click a game and choose **Customize → Choose cover** to save a local
  PNG or JPEG. **Reset cover** removes that choice and restores automatic
  selection.

### Set launch options for a game

Right-click a game and choose **Manage → Launch settings**. The settings apply
to this game with its current emulator or RetroArch core. Switching back to a
previous match brings back its settings. Each ROM in an archive has its own
settings. A multi-disc card shares one set for all its starting discs.

| Emulator            | Display                | Boot             |
| ------------------- | ---------------------- | ---------------- |
| DuckStation, PCSX2  | Fullscreen or windowed | Fast or full     |
| Dolphin, Cemu, mGBA | Fullscreen or windowed | Emulator default |
| RetroArch, Snes9x   | Fullscreen             | Emulator default |

**Default** leaves the choice to the emulator. Some emulators remember
their last display mode. Select **Reset to defaults** and **Save settings**
to clear all overrides for the current game and emulator or core.

All profiles accept custom arguments. Enter one argument per line without
quotes. **Put each switch’s value on the next line.** A missing value can
make the emulator treat the game path as the value. Addedami catches
common incomplete switches, but each emulator has its own options.
For example, to request 2× scaling in mGBA, enter

```text
--scale
2
```

Spaces within a line stay together. Use full paths because environment
variables such as `%APPDATA%` are passed literally. Addedami supplies the
game path, required launch switches and RetroArch core. Use **Choose console &
emulator** to change cores. Avoid repeating switches set by the controls.
Only use arguments you trust. They can change emulator settings or load
other files. Addedami asks you to review custom arguments the first time
you play with them each session. **Launch details** shows the resulting
options. Recreate existing desktop shortcuts to pick up changes.

### Use RetroArch cores

1. Open **Settings → Emulators** and look for RetroArch. If needed, use
   **Choose emulator…** to select `retroarch.exe`. Addedami recognizes
   installed copies, Steam libraries listed in `libraryfolders.vdf` and
   portable folders named `RetroArch` or `RetroArch-Win64` under your
   profile or at the root of a drive.
2. Expand **Compatible cores** to see installed cores and consoles.
   If the list is empty, check the folder shown, install a core in
   RetroArch and choose **Scan again**. Addedami checks for `retroarch.cfg`
   beside the executable, then in `%APPDATA%` and finally in
   `%APPDATA%\RetroArch`. The settings `libretro_directory`,
   `libretro_info_path` and `playlist_directory` default to `cores`,
   `info` and `playlists` beside the executable.
3. Add a games folder to RetroArch or use the regular file and folder
   import options. In a shared folder, compatible standalone emulators
   keep priority. Shared disc formats can need **Review matches**.
4. To change the selection for one game, right-click it, select
   **Manage → Choose console & emulator** and pick a RetroArch core. The choice
   survives rescans. A missing saved core sends the game to **Review
   matches**. Reinstall it, select another match or use **Use automatic
   matching**.

To set a default for a whole console, choose a default core for its
system playlist in RetroArch and scan again in Addedami. Addedami reads
`default_core_path` from standard JSON playlists such as
`Nintendo - Game Boy Advance.lpl` (up to 16 MiB). It uses only the DLL
filename to select an installed, compatible core. Saved choices for
individual games still take priority.

If the playlist has no usable default, Addedami prefers cores by console,
including mGBA for Game Boy Advance, Snes9x for SNES and PCSX ReARMed
for PlayStation. Other compatible cores break ties by filename.

Addedami scans `*_libretro.dll` filenames and matching `.info` files
without loading the DLLs. It uses the supported extensions and console
metadata together. A limited set of common cores can also be identified
by filename when metadata is missing. Only formats in Addedami's catalog
are eligible.

**Launch details** shows both paths. Addedami passes the full core DLL
path with [RetroArch's `-L` option](https://docs.libretro.com/guides/cli-intro/)
and checks it again before launch. Verify each core the first time you
play with it in a session, even if you selected RetroArch yourself.
Desktop shortcuts capture the selected core and bypass the session
prompt. Recreate a shortcut if you switch cores or move the DLL.

### Play multi-disc games

Put numbered discs together in one folder. For example, `Voyage (Disc 1).chd`
and `Voyage (Disc 2).chd` share a card with a **2 discs** badge. Numbers
must start at 1 and be consecutive. Labels such as `[Disk 2 of 3]` and
`Voyage - Disc 02 (USA).chd` also work. Region and revision tags can
follow the disc number. The other tags, extension, console and emulator
must match. In a mixed folder, resolve uncertain matches first.

To set an explicit order, drop an existing UTF-8 `.m3u` file onto the
library or place it in a scanned games folder. Each line names a disc
relative to the playlist folder. For example, `Voyage.m3u` could contain

```text
# Play the main story before the bonus disc
Main/Story.cue
Bonus/Extras.cue
```

Use one unquoted filename per line. Blank lines and comments starting
with `#` are fine. The scanner ignores playlists without disc entries,
including soundtrack lists. List CUE or GDI sheets and keep their tracks
beside them. The scanner accepts up to 32 discs and 64 KiB per playlist. It
skips broken playlists, nested playlists, absolute paths, links and
references outside the playlist folder. Check **Scan notes** for details.

A matched playlist takes priority over numbered filenames. **Review
matches** lets you choose one console and emulator for the playlist.
The playlist path identifies the card for edits and custom covers.
Without a playlist, the first disc identifies the card. Grouping leaves
the files and any edits for other discs intact.

DuckStation, Dolphin and RetroArch cores with M3U support open the
playlist directly. Other emulators and
numbered sets start with the first disc. Right-click the card and choose
**Manage → Start with** to select a specific disc until the next scan. **Launch
details** shows the launch target and disc order. Desktop shortcuts use
the current target. To change discs during play, use the emulator's own
disc controls.

### Play compressed ROMs

Drop a `.zip` or `.7z` on the library, use **Add game files…** or put it
in a scanned games folder. Each supported cartridge ROM gets a card with
a ZIP or 7Z badge. Names, console matches, favorites and cover choices
belong to each ROM. Removing an individual archive path removes that source
for all its games. Scans read archive listings and small portions of ZIP
entries for GBA, DS, Nintendo 64 and 3DS cover matching. No games are
written to disk during discovery.

Addedami caches listings and cover IDs in `library.archives.sqlite3` next
to the library. It reuses them when the archive path, size, creation time
and last write time match. **Scan notes** shows the reuse count. Play
rechecks the selected entry directly in the archive.

**Launch details** shows the archive, the ROM inside and how it will open.
For one ROM at the top level with no other entries, [mGBA](https://github.com/mgba-emu/mgba#features)
opens ZIP and 7z directly, and [Snes9x for Windows](https://github.com/snes9xgit/snes9x/blob/master/win32/docs/readme-windows.txt)
opens ZIP directly. These games also support desktop shortcuts.

For other emulators, nested folders or multiple entries, play from Addedami.
It extracts the selected ROM under `%LOCALAPPDATA%\Addedami Native\roms`.
**Launch details** shows the exact folder. Emulators that save beside the
ROM can find those saves after you rename or move the archive. The folder
depends on the ROM's name and path inside the archive, size and checksum
when available. Changing the internal path or ROM can change the folder.

Normally Addedami removes the temporary ROM when the emulator exits.
If the emulator immediately hands the game to an existing instance, or
you close Addedami first, a later startup or scan checks for leftover
copies. Cleanup waits at least one minute and skips active emulator
sessions, changed files and saves. A running instance of the same
emulator can delay cleanup until you close it and scan again.

Use unencrypted ZIPs (stored or Deflate) or 7z archives such as LZMA
and LZMA2. Limits are 4,096 entries, 512 MiB on disk and 512 MiB unpacked
in total. A 128 MiB limit applies to 7z header parsing and decoder
dictionary memory. Extract disc images,
playlists, nested archives or larger games yourself before adding them.
Folder scans quietly skip unreadable or unsupported archives. Add a file
explicitly to see the reason in **Scan notes**. Open **Review matches**
for ROMs without a compatible emulator.

### Create a desktop shortcut

Right-click a game and choose **Create desktop shortcut…**. Check both paths
under **Advanced details**, then choose **Create shortcut**. Open the new
Windows shortcut to start the game with the same emulator, options and working
directory as the cover in Addedami. Addedami can stay closed. Windows starts
the emulator directly, so the shortcut skips Addedami's session trust prompt.
Creating it does not grant trust inside Addedami.

Addedami checks for a miniature save icon first, including GameCube and
Wii saves in Dolphin and PlayStation memory cards in DuckStation. It uses
the first readable frame. If no save icon is available, it tries an
embedded or imported game icon, a local or cached cover, then the
emulator's own icon. It never downloads art to create a shortcut.
Generated icons live under `%LOCALAPPDATA%\Addedami Native\shortcut-icons`.

Each shortcut captures the paths and artwork at creation time. Recreate
it after moving files, changing the emulator or creating a new save.
Existing desktop files stay in place. Name collisions get a number.
Removing the shortcut leaves the library, game and saves intact.

### Add PC games and programs

Open **Settings → Library** and choose **Add program…**, or drop `.exe`
and `.lnk` files on the window. Choose **Game** or **Program** for them.
Games appear under **PC** and **All games**. Programs appear only under
**Programs**. Right-click a card and choose **Manage → Move to
PC** or **Manage → Move to Programs** to change it later.

A shortcut is read when you add it. Addedami saves the program it opens,
its arguments and its start folder, then starts that program directly
without a command shell. A shortcut with arguments asks for trust the
first time you play it each session. Add the shortcut again after you
change it. Removing the shortcut file afterwards doesn't affect the card.

The card uses the program's own icon. Choose a local cover with **Customize →
Choose cover**. Known PC ports and recomps download the cover of the console
game they came from: Unleashed Recompiled, Marathon Recompiled, Sonic
Project-06, Shadow Recomp, Sonic 3 A.I.R., 2 Ship 2 Harkinian, Zelda 64:
Recompiled, Ship of Harkinian and sm64coopdx. Addedami recognizes them by the
card's name, the added file's or the program's, not by folder. Sonic
Project-06's own file is `Sonic the Hedgehog.exe`, so rename its card to Sonic
Project-06 to get the cover.

Other cards under **PC**, such as repacks, get the tall cover of the game with
the same name on Steam's store. Only an exact name counts, apart from case,
spaces, accents and punctuation. If a card has no cover or the wrong one,
rename it to the name on its Steam page, or use **Choose cover**. Cards under
**Programs** other than known ports are never looked up.

Play can't start a program that needs administrator rights. Right-click its
card and choose **Manage → Launch as administrator** instead.
Find added programs under **Settings → Library → Programs**, where
**Remove** forgets one and leaves its files on disk.

### Play Steam games

Addedami finds the games installed in every library of your Steam client
on each scan, from Steam's `appmanifest_<id>.acf` files. They appear under
**Steam** and **All games**. A game still on its first download waits
until it finishes, and one you uninstall leaves on the next scan. Steam's
RetroArch is listed under emulators instead. To keep an installed game
out of view, right-click it and choose **Customize → Hide game**.

Play runs `steam.exe` with the game's `steam://rungameid/<id>` link, as
Windows does when you open one, so Steam handles updates and sign-in. The
first time each session, Play shows where Addedami found Steam and asks
you to trust it, as for a detected emulator. The cover is the one you set
in Steam, or the newest portrait Steam keeps in its library cache; the
icon comes from the same cache. Nothing is downloaded.

### Play Epic games

Addedami finds the games the Epic Games Launcher installed on each scan,
from the launcher's manifests in
`%ProgramData%\Epic\EpicGamesLauncher\Data\Manifests`. They appear under
**Epic Games** and **All games**. Add-ons that share a game's folder, such
as Fortnite's Save the World, are left out, and so is an unfinished first
download.

Play runs `EpicGamesLauncher.exe` with the game's
`com.epicgames.launcher://apps/...` link, the program Windows runs for that
link, so the launcher handles updates and sign-in. The first time each
session, Play shows where Addedami found the launcher and asks you to trust
it. The icon comes from the game's own `.exe`. The cover is the tall store
art the launcher's catalog (`Data\Catalog\catcache.bin`) names, downloaded
from `cdn1.epicgames.com` and kept until the catalog names new art, such as
a new season's.

### Play GOG games

Addedami finds the games GOG Galaxy or a GOG offline installer installed on
each scan, from the registry key each install writes under
`HKLM\SOFTWARE\WOW6432Node\GOG.com\Games`. They appear under **GOG** and
**All games**. DLC, which gets its own key, is left out.

GOG games have no copy protection, so Play starts the game's own `.exe` with
the arguments and start folder its key names, without Galaxy. Galaxy's
playtime, cloud saves and overlay don't run. The first time each session,
Play shows the game's `.exe` and arguments and asks you to trust them, as
for a detected emulator: game folders outside Program Files often let any
program replace the `.exe`. The cover and icon are the
newest ones Galaxy keeps in `%ProgramData%\GOG.com\Galaxy\webcache`, so
they follow Galaxy when GOG changes them. A game from an offline installer
has no cover there and shows its `.exe` icon. Nothing is downloaded.

### Play Riot games

Addedami finds the games the Riot Client installed on each scan, from
`%ProgramData%\Riot Games`: `RiotClientInstalls.json` names the client, and
each `Metadata\<product>.<patchline>` folder names where a game is
installed. They appear under **Riot Games** and **All games**; a PBE install
shows as its own game.

Play runs `RiotClientServices.exe --launch-product=<product>
--launch-patchline=<patchline>`, as Riot's own shortcuts do. Any program
can change the client's list, so the first time each session Play shows
where Addedami found the Riot Client and asks you to trust it. The icon is
the `.ico` the client keeps beside the game's metadata. The cover is the
game's 3:2 library card: Riot's public client config names a theme
manifest, which names the card, all on Riot's CDN. Riot changes the card
with each season, so it's downloaded again after 30 days; the old one stays
while Riot can't be reached.

### Play Microsoft Store games

Addedami finds the games the Microsoft Store or the Xbox app installed on
each scan, from Windows' own list of packages. Games made with Microsoft's
game tools carry a `MicrosoftGame.config`, which tells them from the Store's
other apps. They appear under **Microsoft Store** and **All games**. Older
Store games without that file aren't found.

Play runs `explorer.exe shell:AppsFolder\<app ID>`, which starts the game as
its Start menu tile does. Windows names the app and starts it, so there is no
file to trust first. Favorites and names are kept by app ID and survive
updates. The icon is the logo in the game's folder. The cover is the game's
2:3 poster from the Store's public catalog, looked up by the Store ID in its
config and downloaded again after 30 days; the old one stays while the Store
can't be reached.

## Build the Windows installer

Install NSIS 3 alongside the Windows build tools listed above. In
PowerShell, run this from the repository root.

```powershell
.\native\windows\Build-Installer.ps1 -Test
```

The script uses `makensis.exe` on PATH or in the default NSIS folder.
For a custom location, pass `-MakeNsis 'C:\path\to\makensis.exe'`.
It builds the locked x64 Rust release with a statically linked C runtime.
The version comes from `native/Cargo.toml`. The installer and its SHA-256
checksum go into `native/target/installer`. Local builds never publish files.

`-Test` also builds a disposable installer with a unique name. It checks
the installed executable, shortcut, Installed apps registration, in-use
file handling, reinstall, a silent update and uninstall. It checks that an
unrelated file survives removal and that setup refuses an occupied folder.
Omit `-Test` to build only. Both setup and uninstall support silent mode
with `/S`. The update step starts the installed copy, so close Addedami
before a local run.

The installer test runs the installed executable with `--check-migration`
after setup and repair. It draws the actual egui library and dialogs
offscreen and sends pointer and keyboard events to them. The check uses
a temporary 0.3.0 profile and native database. It skips system discovery,
artwork workers and controller polling.

1. Choose **Review import** and **Import snapshot** on first run.
2. Change the temporary source title, favorite the game with **F** and
   rescan. The original title and new favorite should remain.
3. Restore **Before import**, then **Before restore**. Check the title
   and favorite after each restore.
4. Switch back to live data. Check that the changed title appears, the
   native favorite survives and the source files remain intact.

The check returns zero after the temporary profile closes and is removed.
For a visual review, repeat these steps on a test Windows account with a
disposable 0.3.0 profile. Check that the dialogs fit at your display scale.

### Prepare a release

Update the package version in `native/Cargo.toml` and `native/Cargo.lock`.
Add notes at `native/releases/v<version>.md`. After building the installer,
verify the intended tag from the repository root.

```powershell
.\native\windows\Test-Release.ps1 -Tag v0.4.0-beta.4
```

Pull requests and pushes to main run the Rust checks, Windows launch
recorder, installer smoke test and package verification. The verifier
checks the version, notes, installer metadata and checksum. It uses the
Cargo version as the expected tag when you omit `-Tag`.

After reviewing the merged commit, push its matching `vX.Y.Z`,
`vX.Y.Z-beta.N` or `vX.Y.Z-rc.N` tag to publish. The [Checks workflow](../.github/workflows/pr-checks.yml)
rebuilds and tests that commit. Only the publishing job has write access.
It rechecks the downloaded installer against its checksum and publishes
both files. Beta and rc tags become prereleases; a `vX.Y.Z` tag becomes
the latest release. Installed copies find either kind through the updater.

## Keyboard and controller navigation

Press an arrow key or move the D-pad or left stick to highlight a game.
The bottom-right corner shows shortcuts for the current input device. If the
controller buttons shown don't match yours, choose them under **Settings →
Appearance → Controller buttons**. Moving the mouse returns to pointer controls.

| Action                                        | Keyboard            | XInput controller   |
| --------------------------------------------- | ------------------- | ------------------- |
| Browse games or the bottom bar                | Arrow keys          | D-pad or left stick |
| Play the highlighted game or open a bar item  | Enter               | A                   |
| Inspect launch details from the grid          | I                   | Menu, then Details  |
| Search                                        | Ctrl+F              | Y                   |
| Clear search, go to the bottom bar or cancel  | Esc                 | B                   |
| Toggle a favorite                             | F                   | X                   |
| Open the highlighted game's menu              | M                   | Menu (Start)        |
| Open or close the library menu                |                     | LT                  |
| Open or leave Settings                        |                     | RT                  |
| Switch between Grid and Carousel              | V                   | View (Back)         |
| Move a game, in Your order                    | Alt + arrow keys    | Not available       |
| Cycle through pages, consoles and All games   | Q / E               | LB / RB             |
| Scroll a page of games                        | Page Up / Page Down |                     |
| Jump to the first or last item                | Home / End          |                     |

Move down from the last row to reach the bottom bar. Choose a view with left
or right, press **Enter** or **A** to open it, then move up to its games.
Press **Ctrl+F** to search. **Enter** or **Down** leaves the search field and
selects a result. Press **Enter** again to play.

With a controller, **Y** opens an on-screen keyboard. Move with the D-pad
and press **A** to select a key. The buttons shown on its keys work from
anywhere: **X** Backspace, **Y** Space, **LB** and **RB** move the cursor,
the left stick Caps and **Start** Done. Hold **LT** for symbols or **RT** for
accents. **Done** or **B** goes to the results; **B** on the results clears
the search. Spaces alone are not kept as a search.

On a touchscreen, tap the search field to open the same keyboard without
the controller buttons. Tap a key to type it, **Symbols** or **Accents** to
switch to that page and again to go back, and **Done** to see the results.
The keyboard grows with the window.

With a controller, the triggers wait for an open dialog, menu or text
field, and **RT** in Settings returns to the same game, platform and
scroll position. A trigger counts once per pull, however long it is held.

The first launch through an automatically detected emulator starts with
**Cancel** selected. Check the executable path, then move right and press
**Enter** or **A** to trust it for this session.

Addedami uses XInput. Controllers that only expose DirectInput
need an XInput mapping. A controller can also use the menus and Settings.
Use the keyboard for text entry.
When returning from a game, release any held buttons before navigating.

## Covers and icons

Addedami checks for your chosen cover first, then a 0.3.0 custom cover,
a PNG or JPEG beside the game with the same stem (such as `Race.png` beside
`Race.sfc`), and cached images. A manual choice stores a resized copy in
SQLite. The original image can move. Use images up to 12 MB and 4096 pixels
per side. **Locate** carries these choices to a reconnected folder.

**Download missing covers automatically** is on by default. Turn it off in
**Settings → General** to use local images and cached downloads only.
Downloads run separately from scanning and local image decoding as rows
come into view. When a game first appears, Addedami can also copy a resized
thumbnail from the 0.3.0 download cache into the native cache. This works
offline and leaves the original file alone. Chosen covers and images beside
games keep priority over both caches.

If a high-resolution GameTDB request times out, Addedami tries a smaller
front cover and prefers that size for five minutes. A temporary outage
pauses requests to the affected host for 30 seconds. Visible cards retry
temporary failures after 30 seconds and then after another two minutes.
Scrolling away defers retries until the card comes back into view.

Hover over a card for the reason its cover is missing. Right-click and
choose **Customize → Retry cover download** for one game, or open **Settings →
General** and choose **Retry missing covers**. These actions respect the
host pause and leave other covers alone. A confirmed miss waits for a
manual retry or **Scan again**.

The downloader uses GameTDB, xlenore's PlayStation collections and Libretro
thumbnails, plus Epic's, Riot's and Microsoft's store art for their games and
Steam's for PC games you add.
HTTPS requests go to `art.gametdb.com`, `raw.githubusercontent.com`,
`cdn1.epicgames.com`, `clientconfig.rpg.riotgames.com` (its public product
config only), `<game>.secure.dyn.riotcdn.net`,
`displaycatalog.mp.microsoft.com` (product lookups only),
`store-images.s-microsoft.com`, `store.steampowered.com` (store search only)
and `shared.steamstatic.com`, with redirects disabled.

Requests may identify a game by its public ID, serial or catalog title. For a
card under **PC** that isn't a known port, Steam's search receives the card's
name, which starts as the added file's name. Turn off downloads or choose
**Manage → Move to Programs** to keep it local. File paths, other filenames
and custom titles, and game contents stay local. Libretro checksums and title
matches are resolved locally using console catalogs. Cached thumbnails and
catalogs live under `%LOCALAPPDATA%\Addedami Native\covers` and `dats`.

The app reads icons from Nintendo DS banners, extracted PS3 games and
PlayStation PBP packages. It can also display the first icon frame from
DuckStation memory cards (`.mcd`), Dolphin GameCube saves (`.gci` and
`.raw`) and Wii saves (`banner.bin`). Save files are read locally and
left unchanged. The artwork worker indexes memory cards on first use.
Choose **Scan again** after adding saves. For raw GameCube cards, the
icon and palette must fit in the first block of the save. If an icon is
unavailable, the app tries the imported icon and then the emulator icon.

### Custom platform logos

You can replace any platform's logo with your own PNG. Put the files under
`%LOCALAPPDATA%\Addedami Native\logos` and restart Addedami:

```text
%LOCALAPPDATA%\Addedami Native\logos\
    n64.png          the mark in the platform bar at the bottom
    full\
        n64.png      the logo in the header, under the wordmark
```

Each file is named after the platform's ID: `gamecube`, `wii`, `wiiu`,
`ps1`, `ps2`, `psp`, `ps3`, `saturn`, `dreamcast`, `xbox`, `xbox360`,
`nes`, `snes`, `n64`, `gb`, `gbc`, `gba`, `nds`, `n3ds`, `genesis`,
`atari2600`, `atari5200`, `atari7800`, `jaguar`, `steam`, `epic`, `gog`,
`riot` or `microsoft`. Either file can be left out. A platform without
its own file keeps the bundled logo.

- Use a PNG with a transparent background, at most 8 MB and 4096 pixels per
  side. SVG isn't supported; export it as a PNG first.
- Addedami trims the transparent margin and keeps the logo's proportions. It
  sizes the logo to match the others and scales a logo taller than 320
  pixels down once, when it loads. A logo at least 160 pixels tall stays
  sharp at 200% display scaling.
- Custom logos keep their colors. Black and gray parts take the theme's text
  color so they read in light and dark mode. When a platform isn't
  selected, its mark in the bar is drawn in one muted color, like the bundled
  ones.
- Files are read once when Addedami starts. Addedami names any file it skips
  and says why.

## Bringing over a 0.3.0 library

By default each scan reads the current 0.3.0 profile. When Addedami creates
your native library, choose **Keep reading live** to see future changes or
**Review import** to check the paths for a fixed copy. You can also open
**Settings → Advanced** and select **Review & import** later.

**Import snapshot** saves the reviewed emulator paths,
game folders, exclusions and emulator entries with their titles, favorites,
visibility and icons. Desktop apps, store entries and raw launch arguments
are excluded. Review shows the number of unsupported entries and invalid
paths skipped, including folder exclusions that point outside the folder.
Games and cover images stay at their original locations.

The snapshot replaces the live profile as an input to discovery. Scans
still check the filesystem and emulator settings for new games. To undo the
import, choose **Review import** and **Switch back to live data**.
This removes the snapshot and keeps native edits and saved paths.
If a profile file cannot be read or parsed, check **Scan notes** and fix it
before importing or switching back to live data.

## Backups and recovery

Choose **Settings → Advanced → Backups → Back up now** to save your native
library. Addedami also makes a backup before upgrading an existing database,
importing a snapshot, switching back to live data, reconnecting a folder
with **Locate** or restoring over a healthy library. If the backup fails,
the operation stops. Individual edits do not trigger automatic backups.

Backups include native paths, game edits, pages, matches, chosen covers, the cover
download setting, what Addedami shows and any imported snapshot. Games, emulators, downloaded
artwork and the original 0.3.0 profile stay separate. Restoring a backup
made in live mode reads the **current** 0.3.0 profile again.

1. Close other copies of Addedami. Open **Backups** in **Settings → Advanced**
   or choose **Review backups** if Addedami reports a library error.
2. Check the local date, time, reason and size. Select **Restore** and
   confirm with **Restore library**. Only use backups you trust because
   they can change emulator executable paths.
3. To undo a restore, select the corresponding **Before restore** backup.
   If the original database was corrupt, Addedami preserves the damaged
   file as `damaged-*.bin` instead. Recovery stops if SQLite side files
   are present beside a corrupt database.

Addedami keeps backups in `%LOCALAPPDATA%\Addedami Native\backups` until
you remove them. To keep an off-device copy, copy a completed `.sqlite3`
backup to another drive. Put it back in this folder to restore it.

The library uses SQLite schema version 13. Addedami saves a backup before
upgrading an existing library. Older builds cannot open a library a newer one
has upgraded. Version 7 added programs, version 8 what Addedami
shows, version 9 pages, version 10 their icons, version 11 how each view is
sorted, version 12 the order you arrange it in and version 13 the accent
color. When you restore an older backup, Addedami upgrades a working copy and
leaves the selected file unchanged. It refuses to replace a newer library.

## Discovery and launch

The catalog lists 32 standalone emulators and RetroArch across 24 consoles.
RetroArch's available systems depend on its installed cores. Native
overrides take precedence over 0.3.0 paths, Windows uninstall records and
common install folders. The scanner checks Program Files and local Programs.
It also checks `Emulators`, `Games\Emulators`, `Emulation\Emulators` and
`PortableApps` under your user profile and at the root of fixed and
removable drives. Empty removable drives are skipped.

Dolphin, DuckStation, PCSX2 and Cemu supply game directories through
their settings. The scanner also reads the Snes9x ROM directory from
`snes9x.conf` or `snes9x.cfg` beside the executable. For PPSSPP it checks
local folders pinned in `PSP\SYSTEM\ppsspp.ini` under the portable memory
stick, the drive path specified in `installed.txt` or `Documents\PPSSPP`.
All profiles look for `roms` and
`games` beside the executable. Each recursive search goes up to three
directories deep and examines up to 20,000 entries per root. Program Files
searches go one level deep. The scanner skips nested junctions and symlinks.
Use a more specific games folder for deeper collections.

Right-click a game and choose **Details** to open **Launch details**, with the
console, executable, working folder, options and game file. Addedami checks
the files in the background without opening the emulator or granting trust.
Choose **Check again** after reconnecting a drive or replacing a missing
track. CUE and GDI tracks must sit beside their sheet. GDI track numbers and
the declared track count must agree.

Playing a game repeats the checks and starts the emulator from its own
folder. Addedami passes the game path as a separate argument and ignores
legacy command lines. During startup, the grid stays responsive and further
launch requests are ignored. Addedami reports Windows startup errors and
nonzero exits during the first second. It leaves running emulators open.
A successful check cannot confirm that the game boots or that the emulator
has the firmware and settings it needs.

Shared folders are scanned once. The scanner checks GameCube and Wii
headers, PlayStation boot records, PSP images and packages, Sega boot
signatures and Xbox disc directories. It follows the first data file in
a CUE sheet. Files without a recognizable signature, including CHD and
CSO images, can use a single compatible folder association. In a mixed
folder, shared formats without a clear match go to review. If an emulator
is missing, add it in **Settings → Emulators** and scan again.

## Performance and checks

Discovery starts while the window opens. Once the library is sorted, the
app starts reading local art for the first 15 non-hidden games. Search uses
precomputed lowercase titles. Scrolling drops queued local reads and
downloads for cards outside the grid's current rows. Work already running
can finish. Revisited cards can request their artwork again.

The app decodes covers up to 540 × 720 pixels, smaller in the grid on displays
scaled to 150% or less. It uses two local workers when at least four logical
processors are available and one otherwise.
It evicts the least recently used off-screen textures to target 48 MiB and
128 cards. The visible rows take priority if they exceed either limit.
These limits apply only to retained cover and icon textures. Decoding,
queued results, the renderer and the library also use memory.

A background worker checks up to
four XInput slots while the window has focus. It requests a redraw only
when a controller action is ready. Disconnected slots are checked once
per second.

Scans still enumerate directories. For identified single-file disc images,
the scanner reuses the console and available cover ID when the Windows path, size,
creation time and modification time match the saved record. Header changes
invalidate the result when the file metadata changes. The scanner rechecks
CUE tracks on every scan. Changing a match triggers a background scan.
Title, favorite and visibility edits update the current view immediately.

Run from `native` on Windows

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo test --release --locked large_scan -- --ignored --nocapture
cargo test --release --locked local_scan -- --ignored --nocapture
cargo test --release --locked windows_launch_profiles -- --ignored --nocapture
cargo test --release --locked live_providers -- --ignored --nocapture
cargo test --release --locked profile_library -- --ignored --nocapture
```

The last five commands are opt-in. `large_scan` measures discovery, sorting
and a title lookup over 10,000 empty cartridge files in a temporary directory.
It excludes file creation, Windows registry searches and artwork.
`local_scan` reads your Windows profile twice with a temporary SQLite
database, reports header reuse, counts available art and validates launch
commands by emulator without starting one. Its timer covers discovery
through sorting. Neither test measures time to the first rendered frame.

`windows_launch_profiles` runs three checks. The first compiles a temporary
argument recorder with `rustc` and runs it under the Windows filename of
each standalone profile and RetroArch in a simulated secondary Steam library.
It checks the working directory, argument boundaries, Unicode paths,
early errors and a process that stays open past the startup check. The test
uses synthetic game files. The second imports a game, removes its entry
from the temporary source profile, rescans and clicks the imported card.
It verifies that the recorder receives the original path as a single
argument in the emulator directory. The third asks the Windows shell to
open a temporary desktop shortcut and checks the arguments and working
directory received by the recorder. All three use disposable files.

To check display overrides with Dolphin Qt, point this optional test at
a trusted Windows executable. It runs a generated GameCube program twice
with isolated user folders, each set to the opposite display preference.
The test compares the render window sizes after startup. It needs a
desktop larger than the 640 × 480 window and a working graphics backend.

```powershell
$env:ADDEDAMI_TEST_DOLPHIN = 'C:\path\to\Dolphin.exe'
cargo test --locked dolphin_display_smoke -- --ignored --nocapture
```

To check real RetroArch launches, prepare a disposable portable Windows
build with trusted Gambatte and mGBA cores. This optional test runs a
generated cartridge for 30 frames per core with video and audio disabled.
RetroArch may create settings and runtime files in the portable folder.

```powershell
$env:ADDEDAMI_TEST_RETROARCH = 'C:\path\to\portable\retroarch.exe'
cargo test --locked portable_retroarch_smoke -- --ignored --nocapture
```

`live_providers` checks all three artwork sources over the network with
fixed public IDs and a temporary cache.

### Profiling the Windows grid

`profile_library` opens two temporary 1180 × 760 windows in separate
processes. It uses a synthetic collection of 10,000 empty cartridge files
with 960 × 1320 JPEGs along the scrolling path. The first pass creates a
temporary SQLite database. The second reuses it. Both use the same files
and leave Windows filesystem caching enabled. The test bypasses registry
discovery, personal profiles and network access.

The timer starts just before window setup and discovery. Grid time ends
when the UI builds the first populated grid. Cover time ends when the
first 15 textures are available to the UI. Both exclude process creation
and physical display latency. After 120 scrolling updates the test jumps
to the last game and times the wait for the last 15 covers.

Compare the 95th percentile of UI draw time and frame intervals separately.
Frame intervals also reflect rendering and display scheduling. The test
reports retained cover bytes at the end and peak process working set
throughout the run. Repeat on the same machine and compare medians.

## Roadmap

1. **Playable preview (complete).** Scan, browse and launch games in the
   native app while keeping the stable release available.
2. **Persistent library (complete).** Save choices and game edits in SQLite,
   review and undo legacy imports, reconnect moved folders and cache
   GameCube and Wii disc identification.
3. **Compatibility and artwork (in progress).** Automatic and custom covers
   are available, along with GCZ, 3DS, PlayStation PBP and extracted Wii U
   and PS3 identification. Mixed folders, per-game matching and save icons
   are available. All profiles have Windows process tests and in-app
   launch details. Automatic retries, manual retries and offline reuse of
   downloaded 0.3.0 covers are available. A local Windows check launched
   a generated GBA program from an imported card in mGBA 0.10.3. Its display
   changed on a simulated A-button press and returned to its initial color
   on release. Gameplay across consoles remains open.
4. **Navigation and release (in progress).** Keyboard and XInput library
   navigation, large-library profiling, a separate per-user installer and
   native backup and recovery are available. Tests cover compact layouts
   and the import, restore and rollback dialogs in the installed executable.
   Physical controller testing passed. Visual review of the installed
   preview and broader gameplay checks remain open.

### Release plan

Release when the build is ready. The first beta shipped on December 11, 2026.

- **Betas (in progress)** — Beta 4 is the current one. Fixes from beta
  feedback and more checks with real emulators continue.
- **Release candidate** — Verify upgrades and rollback, review the
  installed interface at different Windows display scales and resolve
  outstanding release blockers.
- **Stable 0.4.0** — Tag `v0.4.0` once the release
  candidate passes compatibility and migration checks.

### Feature priorities

These priorities guide development independently of release dates.

1. **Discovery and importing (available).** Individual game files, drag and
   drop, additional portable locations, Snes9x ROM folders and PPSSPP
   pinned folders are available.
2. **Game formats and launch options (available).** This includes
   multi-disc grouping, M3U playlists, ZIP and 7z ROMs, and RetroArch
   core discovery and selection. Per-game launch settings include display
   and boot controls for supported emulators and custom arguments.
3. **Library maintenance.** Detect duplicates across folders, reduce
   repeated scanning. Automatic updates are available.
4. **Browsing and personalization.** Add recently played games and playtime,
   richer game metadata and artwork selection. Custom pages and sorting are
   available.
5. **Later controller work.** Build a fullscreen interface navigable
   entirely by controller. Keep current keyboard, mouse and XInput support.
