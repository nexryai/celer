# Celer

Celer is a small Wayland launcher for installed applications, arithmetic, and
online currency conversion. Its GTK interface uses a translucent monochrome
theme. A compositor such as MangoWM can blur the layer behind it.

## Use

Type an application name to search, or enter a query such as:

| Query | Result |
| --- | --- |
| `1+1` | Arithmetic evaluated locally |
| `(2+3)^2` | Arithmetic with parentheses and powers |
| `1usd` | USD converted into the default currency, JPY |
| `42 EUR to USD` | Conversion into an explicit currency |

Use ↑ and ↓ to select a result. Enter or a click launches an application or
copies a numeric result. Escape closes the launcher.

Set `CELER_CURRENCY` to another three-letter currency code to change the default
target. Currency conversions use [Frankfurter's reference rates](https://frankfurter.dev/).
The result shows the rate date. Only the two currency codes are sent to the API.

## Build with Docker

```sh
docker buildx build --target artifact --output type=local,dest=dist .
```

The Docker build runs formatting checks, Clippy, and tests before compiling the
release binary. The host needs the GTK 3 and gtk-layer-shell runtime libraries,
plus `wl-copy` from wl-clipboard to copy results. No Rust toolchain or headers
are required on the host.

```sh
install -Dm755 dist/celer "$HOME/.local/bin/celer"
"$HOME/.local/bin/celer"
```

To bind the launcher in MangoWM:

```ini
bindn=SUPER,space,spawn_shell,exec "$HOME/.local/bin/celer"
layer_rule=layer_name:^celer$,animation_type_open:zoom,animation_type_close:fade
```

If you use Flatpak, keep its exported desktop-file directories in
`XDG_DATA_DIRS`. Use `blur=1` and `blur_layer=1` for compositor blur.
On MangoWM 0.19.4, `blur_optimized=0` removes the dark fringe on rounded
launcher corners at fractional display scales. This setting affects the
entire MangoWM session.

The calculator and converter can also be used without opening the launcher:

```sh
./dist/celer --query '1+1'
./dist/celer --query '1usd'
```

The default stylesheet is embedded from `assets/launcher.css`. Put overrides
in `~/.config/celer/style.css` to change the appearance without rebuilding.
