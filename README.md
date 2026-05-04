# lazywifi

A terminal UI for managing wifi networks, inspired by [lazygit](https://github.com/jesseduffield/lazygit) and [lazydocker](https://github.com/jesseduffield/lazydocker).

Backed by NetworkManager via `nmcli`.

## Requirements

- Linux with [NetworkManager](https://networkmanager.dev/) and `nmcli` on `PATH`.
- Rust toolchain (edition 2021, stable).

## Build & Run

```sh
cargo build --release
cargo run
```

## Status

Early scaffold. Real wifi scan works; connect / forget / traffic / QR trigger are stubs.

## Keys

| Key            | Action                       |
| -------------- | ---------------------------- |
| `q`            | Quit                         |
| `j` / `Down`   | Next network                 |
| `k` / `Up`     | Previous network             |
| `r`            | Rescan                       |
| `c`            | Connect (stub)               |
| `d`            | Forget (stub)                |
| `Q`            | QR panel for selected SSID   |
| `Tab`          | Cycle right pane tab         |
| `?`            | Toggle help overlay          |
