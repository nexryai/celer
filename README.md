# Celer

Celer is a small Wayland launcher for installed applications, arithmetic, and
online currency conversion. Its translucent GTK interface supports compositor
blur in MangoWM.

[Install and configure](https://nexryai.github.io/celer/en/)
· [日本語](https://nexryai.github.io/celer/ja/)
· [简体中文](https://nexryai.github.io/celer/zh-CN/)

## Quick start

Install Celer with [APT, DNF, pacman, or Portage](https://nexryai.github.io/celer/en/installation/)
and run `celer` from your Wayland session. Type an application name, `(2+3)^2`,
`1usd`, or `42 EUR to USD`. Use ↑ and ↓ to select, Enter to launch or copy, and
Escape to close. Set `CELER_CURRENCY` to change the default target from JPY.

Run `celer --launchpad` to open the searchable app grid across the available
screen area below Waybar. The compact Spotlight launcher is also available as
`celer --spotlight`.

See [configuration](https://nexryai.github.io/celer/en/configuration/) for
compositor shortcuts and GTK CSS overrides.

## Build with Docker

```sh
docker buildx build --target artifact --output type=local,dest=dist .
install -Dm755 dist/celer "$HOME/.local/bin/celer"
```

The build runs formatting checks, Clippy, and tests. Running the launcher
requires GTK 3 and gtk-layer-shell (0.6 or later), plus `wl-copy` from
wl-clipboard to copy results.
