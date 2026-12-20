# Platform logos

The logos the library header and the platform bar draw. Made from the SVGs in
[src/assets/systems](../../../src/assets/systems/SOURCES.md) and
[src/assets/stores](../../../src/assets/stores/SOURCES.md), which list where
each came from. `gog.png`, `riot.png` and `microsoft.png` are copies of the
files in [assets/logos](../logos/SOURCES.md).

The logos are trademarks of their owners and are used only to name the
console or store whose games a platform holds.

Each PNG keeps the source's colors and is 160 pixels tall, so it stays sharp
when scaled down for a 200% display; the three copies are 60 pixels tall. The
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
| n64.png       | the red "64"          | 0.855, 0, 0.145, 0.72   |
| nds.png       | "DS"                  | 0.54, 0, 0.46, 1        |
| n3ds.png      | "3DS"                 | 0.47, 0, 0.53, 1        |
| gbc.png       | "COLOR"               | 0.592, 0, 0.408, 1      |
| ps2.png       | the logo, no tagline  | 0, 0, 1, 0.7            |
| psp.png       | the logo, no tagline  | 0, 0, 1, 0.7            |

The rest are the whole logo, trimmed to its edges.
