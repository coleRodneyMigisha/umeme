# umeme

[![Crates.io](https://img.shields.io/crates/v/umeme.svg)](https://crates.io/crates/umeme)
[![License](https://img.shields.io/crates/l/umeme.svg)](LICENSE)

![umeme demo](https://raw.githubusercontent.com/coleRodneyMigisha/umeme/main/doc/status.png)

A battery and power-cut guard for a Linux laptop. *Umeme* is Swahili for electricity. It reads the battery from `/sys` every 30 seconds, keeps the readings in SQLite, learns how long the battery really lasts, and acts before the power dies: a warning at 20%, a snapshot of your git repositories at 10%, and a suspend at 5%.

```bash
umeme status                          # the battery now, the learnt drain rate, the time left
umeme record                          # store one reading
umeme history                         # a summary per day
umeme run [--dry-run]                 # watch the battery (what the service runs)
umeme pause 30m | umeme resume        # switch the actions off for a while
umeme init-config > ~/.config/umeme/config.toml   # levels, repositories to save, suspend command
umeme events                          # charger plug/unplug times (needs the kernel module)
```

## Install
```bash
cargo install umeme
mkdir -p ~/.config/systemd/user
curl -o ~/.config/systemd/user/umeme.service \
  https://raw.githubusercontent.com/coleRodneyMigisha/umeme/main/systemd/umeme.service
systemctl --user daemon-reload && systemctl --user enable --now umeme
```

Config: `~/.config/umeme/config.toml`. History and pause file: `~/.local/share/umeme`.
Tests: `cargo test`. The optional kernel-module build test needs headers for your running kernel.

## Kernel module (optional)

umeme works fully without it. The module only adds one feature: it records the moment the
charger is plugged in or pulled out, and `umeme events` shows those times.

The module is not part of the crates.io package. Get it from this repository:

    git clone https://github.com/coleRodneyMigisha/umeme
    cd umeme/kernel
    make
    sudo insmod umeme_ac.ko
    umeme events

You need the headers for your running kernel (on Ubuntu/Debian:
`sudo apt install linux-headers-$(uname -r)`). The log is also readable directly at
`/proc/umeme_events`. To unload it: `sudo rmmod umeme_ac`.

Loading a kernel module runs code with full privileges, so read `kernel/umeme_ac.c`
(about 150 lines) before you insert it. Secure Boot can block unsigned modules.

## Licence
`kernel/` is GPL-2.0; everything else is MIT