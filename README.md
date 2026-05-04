# lazywifi

A terminal UI for managing NetworkManager connections — wifi, ethernet, and VPN — inspired by [lazygit](https://github.com/jesseduffield/lazygit) and [lazydocker](https://github.com/jesseduffield/lazydocker).

Backed by NetworkManager via `nmcli`.

## Features

- Wifi scan/connect/forget with password prompt and signal/security glyphs
- Wifi radio toggle (`w`) with empty states for no-adapter / radio-off
- Connection profiles pane: list every NM profile (wifi, ethernet, VPN, wireguard, tun, bridge…) with type glyph + state color, bring up/down/delete
- Traffic sparkline that follows the connected interface (wifi or ethernet fallback)
- Per-SSID QR code generation
- Single-binary, async, zero-config

## Requirements

- Linux with [NetworkManager](https://networkmanager.dev/) and `nmcli` on `PATH`.
- Rust toolchain (edition 2021, stable).
- A nerd-font–patched terminal font for glyphs (set `LAZYWIFI_ASCII=1` to fall back to ASCII).

## Build & Run

```sh
cargo build --release
cargo run
```

Or install:

```sh
cargo install --path . --locked
```

## Keys

### Global

| Key            | Action                       |
| -------------- | ---------------------------- |
| `q` / `Esc`    | Quit                         |
| `j` / `Down`   | Move down                    |
| `k` / `Up`     | Move up                      |
| `h` / `Left`   | Focus list                   |
| `l` / `Right`  | Focus tabs                   |
| `Tab`          | Cycle right pane tabs        |
| `?`            | Toggle help overlay          |

### Wifi list

| Key   | Action                       |
| ----- | ---------------------------- |
| `r`   | Rescan                       |
| `c`   | Connect                      |
| `d`   | Forget                       |
| `s`   | Share (QR) for selected SSID |
| `w`   | Toggle wifi radio            |

### Connections tab

| Key   | Action                                |
| ----- | ------------------------------------- |
| `u`   | Bring connection profile up           |
| `D`   | Bring connection profile down         |
| `x`   | Delete profile (with y/n confirmation)|

## Environment

- `LAZYWIFI_IFACE` — override iface autodetect (e.g. `wlp3s0`, `eth0`).
- `LAZYWIFI_ASCII=1` — disable nerd-font glyphs, use ASCII fallbacks.
