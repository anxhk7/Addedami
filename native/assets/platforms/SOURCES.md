# Platform logos

The logos the library header and the platform bar draw. Made from the SVGs in
[src/assets/systems](../../../src/assets/systems/SOURCES.md) and
[src/assets/stores](../../../src/assets/stores/SOURCES.md), which list where
each came from. `gog.png`, `riot.png` and `microsoft.png` come from the Wikimedia Commons files
listed under "Full logos" below.

The logos are trademarks of their owners and are used only to name the
console or store whose games a platform holds.

Each PNG keeps the source's colors and is 160 pixels tall, so it stays sharp
when scaled down for a 200% display. The
app draws them in full color in the header and on the selected platform, and
as a one-color mark elsewhere in the bar.

Where the full logo is a symbol beside a wordmark, only the symbol is kept, so
it reads at bar size. The crop, as fractions of the source's width and height
(left, top, width, height):

| File          | Kept                  | Crop                    |
| ------------- | --------------------- | ----------------------- |
| gamecube.png  | the cube              | 0, 0, 0.226, 1          |
| dreamcast.png | the swirl             | 0, 0, 1, 0.73           |
| xbox.png      | the X sphere          | 0, 0, 0.33, 1           |
| saturn.png    | the planet            | 0, 0, 0.185, 1          |
| microsoft.png | the four squares      | 0, 0, 0.2133, 1         |
| nds.png       | "DS"                  | 0.54, 0, 0.46, 1        |
| n3ds.png      | "3DS"                 | 0.47, 0, 0.53, 1        |
| gbc.png       | "COLOR"               | 0.592, 0, 0.408, 1      |
| ps2.png       | the logo, no tagline  | 0, 0, 1, 0.7            |
| psp.png       | the logo, no tagline  | 0, 0, 1, 0.7            |

The rest are the whole logo, trimmed to its edges, except `n64.png`.

`n64.png` is made from `n64.svg` in this folder: the 3D N of
[N64 Logo.svg](https://www.mariowiki.com/File:N64_Logo.svg) from the Super
Mario Wiki, every face's outline unchanged, without the lettering. Its colors
are three grays, so the app draws the top, left and right faces as 100%, 72%
and 45% of one color. The logo is Nintendo's copyrighted artwork and
trademark; the wiki lists it as fair use, not under a free license.

`n64-controller.svg` is an original drawing made for Addedami, the mark used
before. The app doesn't draw it.

## Full logos

`full/` holds the whole logo of each platform, 160 pixels tall and trimmed to
its edges, for the library header. Each comes from the same SVG as its bar
mark, except where the table below names another source. All of these are
public domain on Wikimedia Commons (text logos, below the threshold of
originality).

| File               | Source                                                                                                      |
| ------------------ | ----------------------------------------------------------------------------------------------------------- |
| full/ps1.png       | [PlayStation wordmark (1994-2009).svg](https://commons.wikimedia.org/wiki/File:PlayStation_wordmark_(1994-2009).svg) |
| full/steam.png     | [Steam 2016 logo black.svg](https://commons.wikimedia.org/wiki/File:Steam_2016_logo_black.svg)               |
| full/microsoft.png | [Microsoft logo (2012).svg](https://commons.wikimedia.org/wiki/File:Microsoft_logo_(2012).svg)               |
| full/gog.png       | [GOG.com logo no URL.svg](https://commons.wikimedia.org/wiki/File:GOG.com_logo_no_URL.svg)                   |
| full/riot.png      | [Riot Games 2022 wordmark.svg](https://commons.wikimedia.org/wiki/File:Riot_Games_2022_wordmark.svg)         |

The bar marks `microsoft.png` (cropped as above), `gog.png` and `riot.png` are
made from the same three Commons files.
