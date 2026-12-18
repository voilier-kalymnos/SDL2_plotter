# DietPi image preparation

1. Download the official DietPi 64-bit image for the target Raspberry Pi.
2. Flash the image to a temporary SD card or mount its boot partition.
3. Copy the official `dietpi.txt` to a working directory.
4. Apply the settings from `dietpi.txt`. Do not replace the official file with
   the short file in this directory.
5. Copy `Automation_Custom_Script.sh` to the boot partition.
6. Copy the ARM64 package to the boot partition as:

   ```text
   /boot/sdl2-plotter.deb
   ```

7. Change `AUTO_SETUP_GLOBAL_PASSWORD`, the locale, keyboard and timezone.
8. Eject the card and boot the new DietPi system.

The script installs the package, adds the DietPi user to the required device
groups, and enables `sdl2-plotter@dietpi.service`. It does not start the
service during the first boot. The service starts after the next reboot.

The package must contain the `sdl2-plotter@.service` unit. To install a
package from a URL instead, set `PLOTTER_DEB_URL` in the script before copying
it to the boot partition.
