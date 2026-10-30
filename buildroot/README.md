# Buildroot image (step 4, later)

Goal: freeze the prototype into a small, read-only image that boots in about 3 to 5 s
and survives being unplugged.

Planned layout:

- `board/pi-console/`: config.txt, cmdline.txt (copy from `pi/boot/`), post-build script
- `configs/pi_console_defconfig`: based on `raspberrypi4_64_defconfig`
- packages: SDL2 (KMSDRM, no X11), RetroArch + cores, the launcher (as a cargo package)
- partitions: boot (FAT), rootfs (read-only squashfs/ext4), data (exFAT, `/data`) for ROMs and saves

Start this only once the launcher works on Pi OS Lite.
