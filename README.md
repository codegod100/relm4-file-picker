# relm4-file-picker

Small **Relm4** demo that opens files, folders, multi-select, and save-as using
**`gtk::FileDialog`** (GTK ≥ 4.10).

On Linux that API is implemented via **[xdg-desktop-portal](https://flatpak.github.io/xdg-desktop-portal/)**,
so you get the desktop’s native portal file chooser (works under Flatpak /
sandboxes, and on normal sessions too).

This intentionally does **not** use `relm4-components`’ `OpenDialog` /
`SaveDialog`, which still wrap the deprecated `GtkFileChooserNative`.

## Run

```bash
cd ~/code/relm4-file-picker
nix develop          # required on Nix — sets GSettings schemas
cargo run            # rebuild once so build.rs bakes schema paths into the binary
```

### Nix note (schemas, not static glibc)

`No GSettings schemas are installed` is a **data-path** problem, not something
static glibc can fix. GTK still needs `gschemas.compiled` on disk.

On Nix, `wrapGAppsHook` puts schema dirs into **`XDG_DATA_DIRS`** at runtime.
`GSETTINGS_SCHEMAS_PATH` is only a build-time collector. This app prefixes
the right data dirs onto `XDG_DATA_DIRS` before GTK starts (see `main` /
`build.rs`).

```bash
nix develop -c cargo run
```

### Portal vs dark mode

The **xdg-desktop-portal** file chooser is a separate process. It follows the
**system** color scheme, not this app’s Dark toggle. By default the app sets
`GTK_USE_PORTAL=0` so Open/Save use the **in-process** GTK dialog (dark works).

```bash
# optional: force real portal (system theme)
RELM4_FILE_PICKER_USE_PORTAL=1 cargo run
```

Portal stack (only if you force portal): `xdg-desktop-portal` plus a backend
such as `xdg-desktop-portal-gtk` or `xdg-desktop-portal-gnome`.

## Buttons

| Button | Portal API |
|--------|------------|
| Open file | `FileDialog::open` |
| Open folder | `FileDialog::select_folder` |
| Open many | `FileDialog::open_multiple` |
| Save as… | `FileDialog::save` |
