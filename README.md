# umeme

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
cargo install --path .
mkdir -p ~/.config/systemd/user && cp systemd/umeme.service ~/.config/systemd/user/
systemctl --user daemon-reload && systemctl --user enable --now umeme
```

Config: `~/.config/umeme/config.toml`. History and pause file: `~/.local/share/umeme`.
Tests: `cargo test` (they use a fake battery folder).

## Kernel module (optional)

`kernel/umeme_ac.c` records the moment the charger is plugged in or pulled out and shows the log in
`/proc/umeme_events`. Build with `make` in `kernel/`, load with `sudo insmod umeme_ac.ko`. It needs the headers of the running kernel.

## Licence
`kernel/` is GPL-2.0; everything else is MIT