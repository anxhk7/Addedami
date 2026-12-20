# Console and store logos

Made from the SVGs in [src/assets/systems](../../../src/assets/systems/SOURCES.md)
and [src/assets/stores](../../../src/assets/stores/SOURCES.md), which list where
each came from, and from these Wikimedia Commons files, marked public domain:

| File          | Commons file                         |
| ------------- | ------------------------------------ |
| ps1.png       | PlayStation wordmark (1994-2009).svg |
| steam.png     | Steam 2016 logo black.svg            |
| gog.png       | GOG.com logo no URL.svg              |
| riot.png      | Riot Games 2022 wordmark.svg         |
| microsoft.png | Microsoft logo (2012).svg            |

The logos are trademarks of their owners and are used only to name the
console or store whose games a tab holds.

Each PNG is trimmed to the logo and is at most 60 pixels tall and 354 wide;
the NES logo is 697 wide. The library header shows them in place of the tab's
name. `gba`, `genesis`, `epic` and `microsoft` keep their colors. The rest are
white, so the app can draw them in any text color.

Changed from the source: the white lettering in the red NES badge is cut out,
and its "Entertainment System" stands beside the badge at its height instead
of small below it. The Dreamcast lettering stands beside the swirl instead of
under it. The "Microsoft" lettering is white instead of gray, to read on navy.
