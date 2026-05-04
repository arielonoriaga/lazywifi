<div align="center">

# `lazywifi`

<img src="https://readme-typing-svg.demolab.com?font=JetBrains+Mono&weight=600&size=16&duration=3500&pause=1200&color=58A6FF&center=true&vCenter=true&width=620&lines=Manage+wifi+without+leaving+the+terminal.;Wifi+%C2%B7+Ethernet+%C2%B7+VPN+%C2%B7+all+via+NetworkManager.;Scan%2C+connect%2C+share+QR%E2%80%94in+keystrokes." alt="typing" />

**Terminal UI for NetworkManager — wifi, ethernet, VPN. Inspired by [lazygit] and [lazydocker].**

[![Rust](https://img.shields.io/badge/Rust-edition_2021-CE422B?style=flat-square&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![ratatui](https://img.shields.io/badge/ratatui-0.29-FFCC00?style=flat-square)](https://ratatui.rs/)
[![NetworkManager](https://img.shields.io/badge/NetworkManager-required-4A90E2?style=flat-square)](https://networkmanager.dev/)
[![Linux](https://img.shields.io/badge/platform-linux-181717?style=flat-square&logo=linux&logoColor=white)](#requirements)
[![License](https://img.shields.io/badge/license-MIT-58A6FF?style=flat-square)](#license)

| 📡 wifi | 🌐 ethernet | 🔐 vpn | 🦀 rust |
|:---:|:---:|:---:|:---:|
| scan · connect · forget · QR | active iface fallback | up · down · delete | 68 tests · 0 warnings |

</div>

[lazygit]: https://github.com/jesseduffield/lazygit
[lazydocker]: https://github.com/jesseduffield/lazydocker

---

## Demo

```
┌──────────────────────────┐ ╭ Info  Connections  󰐲 QR  Traffic  Logs ──╮
│ > MyHomeNet      ▮▮▮▮  │ │  rx 1.2 MB/s ▁▂▅▇▆▃▂▁                       │
│   coffeeshop  󰌽 ▮▮▮     │ │  tx 340 KB/s ▁▁▂▃▂▁                         │
│   neighbor       ▮▮      │ │   wlp3s0                                  │
│ * old-saved   󰌾 ▮▮▮     │ ╰──────────────────────────────────────────╯
│   ...                    │
╰──────────────────────────╯
 connected: MyHomeNet · wlp3s0
 j/k nav · s share QR · c connect · w radio · ? help
```

> Asciinema demo placeholder — record once UX stabilizes.

---

## Features

- **Wifi** — live scan, connect with password prompt, forget saved profiles, signal/security/saved glyphs.
- **Radio toggle** — `w` flips `nmcli radio wifi`. Empty states for no-adapter and radio-off.
- **Connections tab** — every NM profile (wifi, ethernet, VPN, WireGuard, tun, bridge, bond) with type glyph + state color. Bring up, down, delete with confirm.
- **Traffic sparkline** — rx/tx tied to the *connected* iface. Falls back to ethernet when wifi is down.
- **QR sharing** — `s` generates `WIFI:` payload + ANSI QR. Auto-prompts for password when needed; caches in-memory.
- **Single binary** — async, zero config, no daemon.

---

## Install

```sh
cargo install --path . --locked
```

Or build locally:

```sh
cargo build --release
./target/release/lazywifi
```

### Requirements

- Linux + [NetworkManager] + `nmcli` on `$PATH`.
- Rust toolchain (edition 2021, stable).
- Nerd-font terminal recommended for glyphs — set `LAZYWIFI_ASCII=1` to use ASCII fallbacks.

[NetworkManager]: https://networkmanager.dev/

---

## Keys

### Global

| Key            | Action                |
| -------------- | --------------------- |
| `q` / `Esc`    | Quit                  |
| `j` / `Down`   | Move down             |
| `k` / `Up`     | Move up               |
| `h` / `Left`   | Focus list            |
| `l` / `Right`  | Focus tabs            |
| `Tab`          | Cycle right pane tabs |
| `?`            | Toggle help overlay   |

### Wifi list

| Key | Action                       |
| --- | ---------------------------- |
| `r` | Rescan                       |
| `c` | Connect                      |
| `d` | Forget                       |
| `s` | Share QR for selected SSID   |
| `w` | Toggle wifi radio            |

### Connections tab

| Key | Action                                  |
| --- | --------------------------------------- |
| `u` | Bring profile up                        |
| `D` | Bring profile down                      |
| `x` | Delete profile (with y/n confirmation)  |

---

## Environment

| Variable           | Effect                                                  |
| ------------------ | ------------------------------------------------------- |
| `LAZYWIFI_IFACE`   | Override iface autodetect (e.g. `wlp3s0`, `eth0`).      |
| `LAZYWIFI_ASCII=1` | Disable nerd-font glyphs, use ASCII fallbacks.          |

---

## Architecture

```
src/
├── main.rs              event loop · key dispatch · async msg routing
├── app.rs               state (networks, connections, modes, focus)
├── keys.rs              KeyAction enum + binding map
├── nm/                  NetworkManager adapter (nmcli subprocess)
│   ├── scan.rs          wifi scan
│   ├── connect.rs       connect / forget
│   ├── saved.rs         two-pass saved-profile SSID lookup
│   ├── conn.rs          connection profiles list/up/down/delete
│   ├── radio.rs         wifi radio detect/toggle
│   ├── iface.rs         active iface autodetect (env > nmcli > /proc)
│   └── parse.rs         pure parsers (escaped colons, etc.)
├── traffic.rs           /proc/net/dev sampler with delta bps
├── qr.rs                WIFI: payload + ANSI rendering
└── ui/
    ├── theme.rs         single source of color + glyph truth
    ├── list.rs · tabs.rs · help.rs · prompt.rs · confirm.rs
```

Hexagonal-ish: `nm/` is the only module that spawns `nmcli`; `ui/` only depends on `app::App`; parsers are pure and unit-tested.

---

## Tradeoffs

- **`nmcli` subprocess vs `zbus`** — chose subprocess: faster to ship, output stable, no D-Bus bindings. Spawn overhead irrelevant for TUI cadence.
- **Linux-only** — macOS/Windows wifi APIs are entirely different (`networksetup`, `netsh`). Out of scope.
- **In-memory password cache** — passwords cached during the session for QR generation, lost on exit. No persistent secret store (intentional v1).

---

## Contributing

Issues + PRs welcome. Repo lives on a personal remote — open an issue to discuss before large changes.

```sh
cargo test          # 68 tests
cargo build         # zero warnings
cargo clippy        # one known: prompt.rs manual_is_multiple_of
```

---

## License

MIT.
