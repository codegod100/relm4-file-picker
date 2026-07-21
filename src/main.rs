//! Relm4 file picker using [`gtk::FileDialog`] (GTK ≥ 4.10).
//!
//! By default this uses the **in-process** GTK chooser (`GTK_USE_PORTAL=0`) so
//! dark mode matches the app. The portal chooser is a separate process and
//! follows the **system** color scheme, not `gtk-application-prefer-dark-theme`.
//!
//! Set `RELM4_FILE_PICKER_USE_PORTAL=1` to force xdg-desktop-portal instead.

use std::path::{Path, PathBuf};

use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use relm4::{
    ComponentParts, ComponentSender, RelmApp, RelmWidgetExt, SimpleComponent, gtk,
};

struct App {
    /// Parent for modal portal dialogs
    window: gtk::ApplicationWindow,
    paths: Vec<PathBuf>,
    status: String,
    dark: bool,
}

#[derive(Debug)]
enum Msg {
    PickFile,
    PickFolder,
    PickMultiple,
    SaveAs,
    Opened(Vec<PathBuf>),
    Cancelled,
    Error(String),
    Clear,
    /// Flip light/dark GTK preference
    ToggleDark,
}

#[relm4::component]
impl SimpleComponent for App {
    type Init = ();
    type Input = Msg;
    type Output = ();

    view! {
        root = gtk::ApplicationWindow {
            set_title: Some("Relm4 File Picker"),
            set_default_size: (560, 420),

            #[wrap(Some)]
            set_titlebar = &gtk::HeaderBar {
                pack_start = &gtk::Button {
                    set_label: "Open file",
                    set_tooltip_text: Some("Pick a single file (GTK FileDialog)"),
                    connect_clicked => Msg::PickFile,
                },
                pack_start = &gtk::Button {
                    set_label: "Open folder",
                    set_tooltip_text: Some("Pick a directory"),
                    connect_clicked => Msg::PickFolder,
                },
                pack_start = &gtk::Button {
                    set_label: "Open many",
                    set_tooltip_text: Some("Pick multiple files"),
                    connect_clicked => Msg::PickMultiple,
                },
                pack_end = &gtk::Button {
                    set_label: "Clear",
                    set_tooltip_text: Some("Clear selection"),
                    connect_clicked => Msg::Clear,
                    #[watch]
                    set_sensitive: !model.paths.is_empty(),
                },
                pack_end = &gtk::Button {
                    set_label: "Save as…",
                    set_tooltip_text: Some("Choose a save path"),
                    connect_clicked => Msg::SaveAs,
                },
                pack_end = &gtk::ToggleButton {
                    set_label: "Dark",
                    set_tooltip_text: Some(
                        "Dark GTK theme (in-process chooser follows this; portal follows system)",
                    ),
                    set_margin_start: 8,
                    #[watch]
                    set_active: model.dark,
                    connect_clicked => Msg::ToggleDark,
                },
            },

            gtk::Box {
                set_orientation: gtk::Orientation::Vertical,
                set_spacing: 12,
                set_margin_all: 16,

                gtk::Label {
                    set_halign: gtk::Align::Start,
                    set_markup: "<b>Selected path(s)</b>",
                },

                gtk::ScrolledWindow {
                    set_vexpand: true,
                    set_hexpand: true,
                    set_min_content_height: 240,
                    add_css_class: "card",

                    gtk::Label {
                        set_halign: gtk::Align::Start,
                        set_valign: gtk::Align::Start,
                        set_wrap: true,
                        set_selectable: true,
                        set_xalign: 0.0,
                        set_margin_all: 12,
                        #[watch]
                        set_label: &paths_label(&model.paths),
                    }
                },

                gtk::Label {
                    set_halign: gtk::Align::Start,
                    set_wrap: true,
                    add_css_class: "dim-label",
                    #[watch]
                    set_label: &model.status,
                },
            }
        }
    }

    fn init(
        _: Self::Init,
        root: Self::Root,
        _sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        // Default to dark; user can flip the header switch.
        set_prefer_dark_theme(true);

        let model = App {
            window: root.clone(),
            paths: Vec::new(),
            status: chooser_status_line(),
            dark: true,
        };
        let widgets = view_output!();
        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, sender: ComponentSender<Self>) {
        match msg {
            Msg::ToggleDark => {
                self.dark = !self.dark;
                set_prefer_dark_theme(self.dark);
            }
            Msg::PickFile => {
                let dialog = file_dialog("Open file");
                let window = self.window.clone();
                dialog.open(
                    Some(&window),
                    None::<&gio::Cancellable>,
                    move |result| sender.input(map_single(result)),
                );
            }
            Msg::PickFolder => {
                let dialog = file_dialog("Select folder");
                dialog.set_accept_label(Some("Select"));
                let window = self.window.clone();
                dialog.select_folder(
                    Some(&window),
                    None::<&gio::Cancellable>,
                    move |result| sender.input(map_single(result)),
                );
            }
            Msg::PickMultiple => {
                let dialog = file_dialog("Open files");
                let window = self.window.clone();
                dialog.open_multiple(
                    Some(&window),
                    None::<&gio::Cancellable>,
                    move |result| sender.input(map_multiple(result)),
                );
            }
            Msg::SaveAs => {
                let dialog = file_dialog("Save as");
                dialog.set_accept_label(Some("Save"));
                let suggested = self
                    .paths
                    .first()
                    .and_then(|p| p.file_name())
                    .and_then(|n| n.to_str())
                    .unwrap_or("untitled.txt");
                dialog.set_initial_name(Some(suggested));
                let window = self.window.clone();
                dialog.save(
                    Some(&window),
                    None::<&gio::Cancellable>,
                    move |result| sender.input(map_single(result)),
                );
            }
            Msg::Opened(paths) => {
                let n = paths.len();
                self.status = format!(
                    "Selected {n} path{}",
                    if n == 1 { "" } else { "s" }
                );
                self.paths = paths;
            }
            Msg::Cancelled => {
                self.status = "Cancelled.".into();
            }
            Msg::Error(err) => {
                self.status = format!("Error: {err}");
            }
            Msg::Clear => {
                self.paths.clear();
                self.status = "Selection cleared.".into();
            }
        }
    }
}

/// Prefer Adwaita/Yaru/etc. dark variant via GTK settings.
fn set_prefer_dark_theme(dark: bool) {
    if let Some(settings) = gtk::Settings::default() {
        settings.set_gtk_application_prefer_dark_theme(dark);
    }
}

/// Portal file dialogs run out-of-process and ignore this app's dark toggle.
/// Prefer the in-process GTK chooser so Open/Save match the window theme.
///
/// Must be set before GTK decides how to implement [`gtk::FileDialog`].
fn configure_file_chooser_backend() {
    // Explicit override wins (for testing real portal integration).
    if std::env::var_os("RELM4_FILE_PICKER_USE_PORTAL").is_some() {
        let use_portal = std::env::var("RELM4_FILE_PICKER_USE_PORTAL")
            .map(|v| matches!(v.as_str(), "1" | "true" | "yes"))
            .unwrap_or(false);
        // SAFETY: before GTK init / single-threaded startup.
        unsafe {
            std::env::set_var("GTK_USE_PORTAL", if use_portal { "1" } else { "0" });
        }
        return;
    }

    // Default: in-process chooser (respects gtk-application-prefer-dark-theme).
    if std::env::var_os("GTK_USE_PORTAL").is_none() {
        unsafe {
            std::env::set_var("GTK_USE_PORTAL", "0");
        }
    }
}

fn using_portal_chooser() -> bool {
    std::env::var("GTK_USE_PORTAL")
        .map(|v| !matches!(v.as_str(), "0" | "false" | "no"))
        .unwrap_or(false)
}

fn chooser_status_line() -> String {
    if using_portal_chooser() {
        "Chooser: xdg-desktop-portal (system theme — not app Dark toggle). \
         Unset RELM4_FILE_PICKER_USE_PORTAL / GTK_USE_PORTAL for in-app dark chooser."
            .into()
    } else {
        "Chooser: in-process GTK FileDialog (follows Dark toggle). \
         Set RELM4_FILE_PICKER_USE_PORTAL=1 for the desktop portal."
            .into()
    }
}

/// Build a modal [`gtk::FileDialog`] with common filters.
///
/// Backend is portal or in-process GTK depending on `GTK_USE_PORTAL`
/// (see [`configure_file_chooser_backend`]).
fn file_dialog(title: &str) -> gtk::FileDialog {
    let filters = gio::ListStore::new::<gtk::FileFilter>();
    for filter in default_filters() {
        filters.append(&filter);
    }

    gtk::FileDialog::builder()
        .title(title)
        .modal(true)
        .filters(&filters)
        .build()
}

fn default_filters() -> Vec<gtk::FileFilter> {
    let all = gtk::FileFilter::new();
    all.set_name(Some("All files"));
    all.add_pattern("*");

    let text = gtk::FileFilter::new();
    text.set_name(Some("Text files"));
    text.add_mime_type("text/*");
    text.add_pattern("*.txt");
    text.add_pattern("*.md");
    text.add_pattern("*.rs");
    text.add_pattern("*.toml");

    let images = gtk::FileFilter::new();
    images.set_name(Some("Images"));
    images.add_mime_type("image/*");

    vec![all, text, images]
}

fn paths_label(paths: &[PathBuf]) -> String {
    if paths.is_empty() {
        "(none)".into()
    } else {
        paths
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

fn map_single(result: Result<gio::File, glib::Error>) -> Msg {
    match result {
        Ok(file) => match file.path() {
            Some(path) => Msg::Opened(vec![path]),
            None => Msg::Error("Selected file has no local path".into()),
        },
        Err(err) if err.matches(gio::IOErrorEnum::Cancelled) => Msg::Cancelled,
        Err(err) => Msg::Error(err.to_string()),
    }
}

fn map_multiple(result: Result<gio::ListModel, glib::Error>) -> Msg {
    match result {
        Ok(list) => {
            let paths: Vec<PathBuf> = (0..list.n_items())
                .filter_map(|i| list.item(i))
                .filter_map(|obj| obj.downcast::<gio::File>().ok())
                .filter_map(|file| file.path())
                .collect();
            if paths.is_empty() {
                Msg::Cancelled
            } else {
                Msg::Opened(paths)
            }
        }
        Err(err) if err.matches(gio::IOErrorEnum::Cancelled) => Msg::Cancelled,
        Err(err) => Msg::Error(err.to_string()),
    }
}

fn is_valid_schema_data_dir(p: &Path) -> bool {
    // GLib looks up: $XDG_DATA_DIR/glib-2.0/schemas/gschemas.compiled
    p.join("glib-2.0/schemas/gschemas.compiled").is_file()
}

fn push_data_dir(out: &mut Vec<String>, p: &Path) {
    if is_valid_schema_data_dir(p) {
        let s = p.display().to_string();
        if !out.iter().any(|x| x == &s) {
            out.push(s);
        }
    }
}

fn collect_under_prefix(prefix: &Path, out: &mut Vec<String>) {
    let schemas = prefix.join("share/gsettings-schemas");
    let Ok(rd) = std::fs::read_dir(schemas) else {
        return;
    };
    for entry in rd.flatten() {
        push_data_dir(out, &entry.path());
    }
}

/// Schema data dirs next to mapped libgtk / libgio (Nix store paths).
fn data_dirs_from_proc_maps() -> Vec<String> {
    let Ok(maps) = std::fs::read_to_string("/proc/self/maps") else {
        return Vec::new();
    };

    let mut dirs: Vec<String> = Vec::new();
    let mut seen_roots: Vec<PathBuf> = Vec::new();

    for line in maps.lines() {
        if !(line.contains("libgtk-4.so")
            || line.contains("libgio-2.0.so")
            || line.contains("libglib-2.0.so"))
        {
            continue;
        }
        let Some(path) = line.split_whitespace().last() else {
            continue;
        };
        let path = path.trim_end_matches(" (deleted)");
        let Some(libdir) = Path::new(path).parent() else {
            continue;
        };
        let Some(root) = libdir.parent() else {
            continue;
        };
        if seen_roots.iter().any(|r| r.as_path() == root) {
            continue;
        }
        seen_roots.push(root.to_path_buf());
        collect_under_prefix(root, &mut dirs);
    }

    dirs
}

/// Make GSettings work for unwrapped `cargo run` on Nix.
///
/// **Not** static glibc — GTK still needs schema *data* on disk.
///
/// Nix's wrapGAppsHook turns build-time `GSETTINGS_SCHEMAS_PATH` into a
/// runtime **`XDG_DATA_DIRS` prefix**. Setting only `GSETTINGS_SCHEMAS_PATH`
/// does nothing useful for Nix-patched GLib (we verified with `gsettings`).
fn ensure_nix_gio_env() {
    let mut data_dirs: Vec<String> = Vec::new();

    for d in data_dirs_from_proc_maps() {
        if !data_dirs.contains(&d) {
            data_dirs.push(d);
        }
    }

    if let Some(baked) = option_env!("NIX_GSETTINGS_DATA_DIRS") {
        for p in baked.split(':').filter(|s| !s.is_empty()) {
            push_data_dir(&mut data_dirs, Path::new(p));
        }
    }

    // wrapGApps uses this name at *build* time as a list of data dirs.
    if let Ok(cur) = std::env::var("GSETTINGS_SCHEMAS_PATH") {
        for p in cur.split(':').filter(|s| !s.is_empty()) {
            push_data_dir(&mut data_dirs, Path::new(p));
        }
    }

    if let Ok(cur) = std::env::var("XDG_DATA_DIRS") {
        for p in cur.split(':').filter(|s| !s.is_empty()) {
            push_data_dir(&mut data_dirs, Path::new(p));
        }
    }

    if data_dirs.is_empty() {
        eprintln!(
            "error: no GSettings schema data dirs found.\n\
             On NixOS: nix develop -c cargo run"
        );
        return;
    }

    // Prefer gtk/gsettings-desktop-schemas first; drop noisy profile-only dirs
    // that aren't needed to avoid "no schemas" (they confused earlier debugging).
    data_dirs.sort_by_key(|d| {
        let score = if d.contains("gtk4") {
            0
        } else if d.contains("gsettings-desktop-schemas") {
            1
        } else {
            2
        };
        (score, d.clone())
    });
    data_dirs.dedup();

    let prefix = data_dirs.join(":");
    let rest = std::env::var("XDG_DATA_DIRS").unwrap_or_default();
    let xdg = if rest.is_empty() {
        prefix.clone()
    } else {
        format!("{prefix}:{rest}")
    };

    eprintln!("note: prefixing XDG_DATA_DIRS with schema data dirs:\n  {prefix}");

    // SAFETY: before GTK/GIO settings init; single-threaded.
    unsafe {
        std::env::set_var("XDG_DATA_DIRS", &xdg);
        // Optional single-dir hint (gtk FileChooser schemas live here).
        if let Some(first) = data_dirs.first() {
            let schema_dir = format!("{first}/glib-2.0/schemas");
            if Path::new(&schema_dir).join("gschemas.compiled").is_file() {
                std::env::set_var("GSETTINGS_SCHEMA_DIR", schema_dir);
            }
        }
    }
}

fn main() {
    ensure_nix_gio_env();
    // Before RelmApp/GTK init so FileDialog picks the right backend.
    configure_file_chooser_backend();

    let app = RelmApp::new("dev.example.relm4-file-picker");
    app.run::<App>(());
}
