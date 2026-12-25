# NFS Heat Save Manager

A small Windows desktop app for keeping separate local save profiles in *Need for Speed Heat*. Built with Rust (`eframe`/`egui`) because I wanted something simple enough for kids to pick their own profile without accidentally overwriting each other's saves.

It swaps `SaveGame/savegame/1` (and optionally `SaveGame/wraps`) before the game starts, takes automatic backups before every change, and launches the game when you're ready. No memory editing, no DLL injection, no internet access.

![NFS Heat Save Manager](assets/screenshot.png)

## What it does

- **Separate profiles:** Start fresh or clone an existing profile (including the active one). Each card gets a name, color, icon, optional note, and optional manual REP/Bank labels.
- **Per-profile wraps:** Car wraps in `SaveGame/wraps` are stored separately per profile (can be turned off in Settings).
- **Safe switching:** Checks if `NeedForSpeedHeat.exe` is running and locks profile switching while the game is open. Checks the `NFSS` header and payload size before replacing the live save.
- **Automatic backups:** Keeps an initial backup of your original save permanently, plus rolling snapshots before every switch or restore. Deleting a profile moves it to `data/trash/` instead of wiping it.
- **Power-loss safe config:** Writes `config.json` and backup metadata via temp file + `sync_all()` + `.bak` fallback.
- **Launch button:** Click a profile card to select it, then click **PLAY NFS HEAT** to launch. Auto-detects Steam (`steam://rungameid/1222680`, works on any drive) or `NeedForSpeedHeat.exe` from the Windows Registry / common paths, with native **Browse...** pickers in Settings.
- **EN / ID:** Defaults to English with a quick `EN | ID` toggle in the footer and Settings.

## Using it

1. Grab `nfs-heat-save-manager.exe` from the [Releases](../../releases) page.
2. Put it in its own folder (it creates a `data/` folder next to itself).
3. Open it. On first run it detects your `Need for Speed Heat\SaveGame` folder, backs up your original save, and saves it as `Profil Utama`.

### About EA App cloud saves & downloaded saves

*Need for Speed Heat* binds `savegame/1` to your EA Account **User ID**, and the **EA App** handles cloud syncing (there is currently no toggle in EA App's UI to turn it off).

- You can only load saves created by **your own EA account** — saves downloaded from other people will show up as corrupt.
- When switching between your own local profiles, if EA App asks about a **Local vs Cloud Save** conflict, pick **Local Save** (or set EA App to **Go offline**).
- The `REP` / `Bank` fields on profile cards are manual notes only; the `NFSS` save payload is encrypted, so the app doesn't read them automatically.

## Platform

**Windows only** (x86_64). Uses Windows process checks (`tasklist`), `explorer.exe`, native file/folder pickers, and embedded PE icons via `windres`.

## Building from source

Needs Rust (`stable`) on Windows. If you build with the `x86_64-pc-windows-gnu` target, `windres` (e.g. from `w64devkit` / MinGW) is used by `build.rs` to embed `app.rc`.

```powershell
cargo test
cargo build --release
```

The built binary is in `target/release/nfs-heat-save-manager.exe` (~4 MB).

## License

MIT — see [LICENSE](LICENSE).

Unofficial fan-made tool. Not affiliated with or endorsed by EA or Ghost Games.
