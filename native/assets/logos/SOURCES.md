# Console and store logos

Made from the SVGs in [src/assets/systems](../../../src/assets/systems/SOURCES.md)
and [src/assets/stores](../../../src/assets/stores/SOURCES.md), which list where
each came from, and from these Wikimedia Commons files, marked public domain:

| File          | Commons file                 |
| ------------- | ---------------------------- |
| gog.png       | GOG.com logo no URL.svg      |
| riot.png      | Riot Games 2022 wordmark.svg |
| microsoft.png | Microsoft logo.svg           |

The logos are trademarks of their owners and are used only to name the
console or store whose games a tab holds.

Each PNG is trimmed to the logo and fits in 354 x 60 pixels. The library
header shows them. `gba`, `genesis`, `steam`, `epic` and `microsoft` keep
their colors. The rest are white, so the app can draw them in any text color.
The white lettering in the red NES badge is cut out, the Dreamcast swirl is
without the name under it, and the Microsoft squares are without the light
square behind them.
