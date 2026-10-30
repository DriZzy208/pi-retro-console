# ROMs

Games live **on the Pi only**, in `/data/roms/<console>/`. Nothing is kept on the Mac.

Add them from the Finder: Go > Connect to Server > `smb://pi-console.local`,
open the **Jeux** share and drop files into the right folder:

```
atari2600/  nes/  snes/  gb/  gbc/  gba/  mastersystem/  genesis/  n64/  psx/  dreamcast/
```

Use dumps of your own cartridges and discs. For PS1 and Dreamcast, prefer CHD
(one file per disc); multi-disc games can use an .m3u listing the discs.

This folder only exists so the Mac build can test the browser; it is git-ignored.
