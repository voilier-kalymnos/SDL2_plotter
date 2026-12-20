# KMSDRM service

SDL2 Plotter can run without a desktop environment through SDL2's KMSDRM
video driver. The systemd service uses the Linux Direct Rendering Manager
(DRM) device and writes its output directly to the connected HDMI display.

## Service configuration

The packaged service contains these settings:

```ini
Environment=LD_PRELOAD=/lib/aarch64-linux-gnu/libudev.so.1
Environment=SDL_VIDEODRIVER=kmsdrm
Environment=SDL_RENDER_DRIVER=opengles2
Environment=SDL_KMSDRM_DEVICE_INDEX=1
Environment=SDL_AUDIODRIVER=dummy
```

`SDL_KMSDRM_DEVICE_INDEX=1` selects the DRM card used by the tested Raspberry
Pi setup. `SDL_RENDER_DRIVER=opengles2` selects the renderer that works with
the KMSDRM display. The desktop launcher does not use these variables.

The service must run as the user that owns the plotter files. That user must
belong to the `video`, `render` and `input` groups:

```bash
sudo usermod --append --groups video,render,input USER
```

Replace `USER` with the Linux account name. Log out and log in again, or
reboot, after changing group membership.

Enable the service with the real account name:

```bash
sudo systemctl enable --now sdl2-plotter@USER.service
```

Do not use the literal text `USER` in the command.

## Check the active configuration

After installing or changing the service, reload systemd and restart the
instance:

```bash
sudo systemctl daemon-reload
sudo systemctl restart sdl2-plotter@USER.service
systemctl show sdl2-plotter@USER.service -p Environment --value \
  | tr ' ' '\n' | grep SDL
```

The output must include:

```text
SDL_VIDEODRIVER=kmsdrm
SDL_RENDER_DRIVER=opengles2
SDL_KMSDRM_DEVICE_INDEX=1
SDL_AUDIODRIVER=dummy
```

To add a local override without changing the packaged unit:

```bash
sudo mkdir -p /etc/systemd/system/sdl2-plotter@USER.service.d
sudo nano /etc/systemd/system/sdl2-plotter@USER.service.d/override.conf
```

Use this content:

```ini
[Service]
Environment=SDL_RENDER_DRIVER=opengles2
```

Then run `daemon-reload` and restart the service again.

## Check the renderer

The application log is stored in the user's data directory:

```bash
grep -a 'Rendu SDL' /home/USER/.local/share/sdl2-plotter/plotter.log | tail
```

The expected line is:

```text
Rendu SDL: opengles2 (flags 0xa)
```

If the log reports `opengl (flags 0x2)`, the OpenGL ES setting is not active
for that process. Check the systemd instance with `systemctl cat` and
`systemctl show`.

The service log is available with:

```bash
journalctl -u sdl2-plotter@USER.service -b
```
