//! Attribute ownership separately from format. Descendant DLLs and assets inherit
//! the enclosing application or project even when their extensions differ.
use std::{
    collections::HashMap,
    fs::OpenOptions,
    io::Read,
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_FLAG_OPEN_NO_RECALL, FILE_FLAG_OPEN_REPARSE_POINT,
};

pub(crate) fn key(path: &str) -> String {
    path.replace('/', "\\")
        .trim_end_matches('\\')
        .to_lowercase()
}
pub(crate) fn under(path: &str, root: &str) -> bool {
    path == root || path.strip_prefix(root).is_some_and(|s| s.starts_with('\\'))
}

#[derive(Clone, Debug)]
pub(crate) struct Owner {
    pub category: String,
    pub name: String,
    pub confidence: i32,
    pub reason: String,
}
impl Owner {
    fn new(category: &str, name: &str, confidence: i32, reason: &str) -> Self {
        Self {
            category: category.into(),
            name: name.into(),
            confidence,
            reason: reason.into(),
        }
    }
}

#[derive(Default)]
pub(crate) struct Classifier {
    apps: HashMap<String, String>,
    steam: HashMap<String, String>,
    rules: Vec<(String, String)>,
}

fn registry() -> HashMap<String, String> {
    use winreg::{enums::*, RegKey};
    let mut apps = HashMap::new();
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        for view in [KEY_WOW64_64KEY, KEY_WOW64_32KEY] {
            let Ok(base) = RegKey::predef(hive).open_subkey_with_flags(
                r"Software\Microsoft\Windows\CurrentVersion\Uninstall",
                KEY_READ | view,
            ) else {
                continue;
            };
            for id in base.enum_keys().flatten() {
                let Ok(entry) = base.open_subkey(&id) else {
                    continue;
                };
                if let (Ok(path), Ok(name)) = (
                    entry.get_value::<String, _>("InstallLocation"),
                    entry.get_value::<String, _>("DisplayName"),
                ) {
                    let path = key(path.trim_matches('"'));
                    if path.len() > 3 && !name.is_empty() {
                        apps.insert(path, name);
                    }
                }
            }
        }
    }
    apps
}

// Only parse bounded local metadata. Never execute a manifest or follow links.
fn manifest(path: &Path) -> Option<String> {
    let entry = path.symlink_metadata().ok()?;
    if !entry.is_file() || entry.file_attributes() & super::scan::SKIP != 0 || entry.len() > 131072
    {
        return None;
    }
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_NO_RECALL | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .ok()?;
    let meta = file.metadata().ok()?;
    if meta.file_attributes() & super::scan::SKIP != 0 || meta.len() > 131072 {
        return None;
    }
    let mut text = String::new();
    file.take(131073).read_to_string(&mut text).ok()?;
    Some(text)
}

#[derive(Default)]
pub(crate) struct Markers {
    rank: u8,
    tech: &'static str,
    epic: bool,
    exe: bool,
}
impl Markers {
    pub fn observe(&mut self, name: &str) {
        self.epic |= name == ".egstore";
        self.exe |= name.ends_with(".exe");
        let (rank, tech) = match name {
            "cargo.toml" => (5, "Rust"),
            "package.json" => (4, "Node.js"),
            "next.config.js" | "next.config.mjs" | "next.config.ts" => (6, "Next.js"),
            "vue.config.js" | "vue.config.ts" => (6, "Vue"),
            "pyproject.toml" | "requirements.txt" | "pipfile" | "setup.py" => (4, "Python"),
            "composer.json" => (4, "PHP"),
            "artisan" => (5, "Laravel"),
            "go.mod" => (5, "Go"),
            "pom.xml" | "build.gradle" => (4, "Java / Gradle"),
            "build.gradle.kts" => (5, "Kotlin"),
            "androidmanifest.xml" => (6, "Android"),
            "pubspec.yaml" => (6, "Dart / Flutter"),
            "cmakelists.txt" => (4, "C++"),
            "projectsettings" => (7, "Unity"),
            "dockerfile" | "docker-compose.yml" | "compose.yaml" | "docker-compose.yaml" => {
                (2, "Docker")
            }
            ".git" => (1, "Git"),
            _ if name.ends_with(".uproject") => (7, "Unreal Engine"),
            _ if name.ends_with(".csproj") => (5, "C#"),
            _ if name.ends_with(".sln") || name.ends_with(".slnx") => (4, ".NET"),
            _ if name.ends_with(".vcxproj") => (5, "C++"),
            _ => return,
        };
        if rank > self.rank {
            self.rank = rank;
            self.tech = tech;
        }
    }
}

const LAUNCHERS: &[(&str, &str)] = &[
    ("steamapps\\common", "Steam"),
    ("epic games", "Epic Games"),
    ("xboxgames", "Xbox Game Pass"),
    ("riot games", "Riot Games"),
    ("ubisoft game launcher\\games", "Ubisoft Connect"),
    ("ea games", "EA App"),
    ("origin games", "Origin"),
    ("gog galaxy\\games", "GOG"),
    ("gog games", "GOG"),
    ("rockstar games", "Rockstar Games"),
    ("battle.net\\games", "Battle.net"),
    ("emulators", "Emulators"),
    ("games", "Standalone"),
    ("steamapps\\shadercache", "Steam shader cache"),
    ("steamapps\\downloading", "Steam update"),
    ("steamapps\\workshop\\content", "Steam Workshop"),
];

impl Classifier {
    pub fn new(rules: &str) -> Self {
        let mut rules: Vec<_> = rules
            .lines()
            .filter_map(|s| {
                let (p, c) = s.rsplit_once('=')?;
                let p = key(p.trim());
                (!p.is_empty() && !c.trim().is_empty()).then(|| (p, c.trim().to_owned()))
            })
            .collect();
        rules.sort_by_key(|r| std::cmp::Reverse(r.0.len()));
        Self {
            apps: registry(),
            rules,
            ..Default::default()
        }
    }
    pub fn remember_steam(&mut self, path: &Path, parent: &str) {
        let Some(text) = manifest(path) else { return };
        let value = |key: &str| {
            text.lines().find_map(|l| {
                let mut items = l.split('"');
                (items.nth(1)? == key).then(|| items.nth(1)).flatten()
            })
        };
        if let (Some(dir), Some(name)) = (value("installdir"), value("name")) {
            if !dir.contains(['\\', '/']) {
                self.steam.insert(
                    format!("{parent}\\common\\{}", dir.to_lowercase()),
                    name.to_owned(),
                );
            }
        }
    }
    pub fn override_for(&self, path: &str, name: &str) -> Option<Owner> {
        self.rules
            .iter()
            .find(|(p, _)| under(path, p))
            .map(|(p, c)| Owner::new(c, name, 100, &format!("User rule: {p}")))
    }
    pub fn folder(
        &self,
        full: &Path,
        path: &str,
        name: &str,
        inherited: Option<&Owner>,
        m: &Markers,
        deep: bool,
    ) -> Option<Owner> {
        if let Some(rule) = self.override_for(path, name) {
            if let Some(parent) = inherited.filter(|p| p.reason == rule.reason) {
                return Some(parent.clone());
            }
            return Some(rule);
        }
        if let Some(game) = self.steam.get(path) {
            return Some(Owner::new("Games", game, 99, "Steam appmanifest"));
        }
        if inherited.is_some_and(|p| {
            p.category == "Games" || p.category == "Projects" || p.category == "System"
        }) {
            return inherited.cloned();
        }
        if m.epic {
            return Some(Owner::new("Games", name, 96, "Epic Games .egstore"));
        }
        let (parent, leaf) = path.rsplit_once('\\').unwrap_or(("", path));
        if let Some((_, launcher)) = LAUNCHERS.iter().find(|(p, _)| {
            parent
                .strip_suffix(*p)
                .is_some_and(|s| s.is_empty() || s.ends_with('\\'))
        }) {
            return Some(Owner::new(
                "Games",
                name,
                if *launcher == "Standalone" { 55 } else { 88 },
                &format!("{launcher} library path"),
            ));
        }
        match leaf {
            "windows"
            | "windows.old"
            | "$recycle.bin"
            | "system volume information"
            | "recovery"
                if parent.len() == 2 =>
            {
                return Some(Owner::new("System", name, 98, "Windows volume folder"))
            }
            ".minecraft" | "minecraft launcher" => {
                return Some(Owner::new("Games", "Minecraft", 90, "Minecraft folder"))
            }
            "docker" | "dockerdesktop" | "wsl" | "hyper-v" | "virtualbox vms" | "vmware" => {
                return Some(Owner::new(
                    "Virtual Machines",
                    name,
                    75,
                    "Virtualization data folder",
                ))
            }
            _ => {}
        }
        if let Some(app) = self.apps.get(path) {
            return Some(Owner::new(
                "Programs",
                app,
                96,
                "Windows uninstall registry InstallLocation",
            ));
        }
        if m.rank > 0 && !matches!(part(path, ""), "Dependencies" | "Cache" | "Build") {
            let mut tech = m.tech;
            if deep && tech == "Node.js" {
                if let Some(pkg) = manifest(&full.join("package.json"))
                    .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
                {
                    for (id, label) in [("next", "Next.js"), ("react", "React"), ("vue", "Vue")] {
                        if pkg["dependencies"][id].is_string()
                            || pkg["devDependencies"][id].is_string()
                        {
                            tech = label;
                            break;
                        }
                    }
                }
            }
            return Some(Owner::new(
                "Projects",
                name,
                92,
                &format!("{tech} project marker"),
            ));
        }
        if [
            "program files",
            "program files (x86)",
            "windowsapps",
            "appdata\\local",
            "appdata\\roaming",
            "programdata",
            "portableapps",
            "appdata\\local\\packages",
        ]
        .iter()
        .any(|p| parent.ends_with(p))
        {
            return Some(Owner::new(
                "Programs",
                name,
                72,
                "Application data or installation path",
            ));
        }
        if leaf == "dropbox"
            || leaf == "google drive"
            || leaf == "icloud drive"
            || leaf == "onedrive"
            || leaf.starts_with("onedrive - ")
        {
            return Some(Owner::new("Cloud", name, 76, "Sync folder name"));
        }
        if inherited.is_none() && m.exe && matches!(leaf, "bin" | "app" | "portable") {
            return Some(Owner::new(
                "Programs",
                name,
                45,
                "Possible portable application",
            ));
        }
        inherited.cloned()
    }
}

pub(crate) fn kind(ext: &str) -> &'static str {
    match ext {
        "mp4" | "mkv" | "avi" | "mov" | "m4v" | "wmv" | "webm" | "flv" | "mpeg" | "mpg" | "mts"
        | "m2ts" | "3gp" | "prproj" | "drp" => "Videos",
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "aiff" | "opus" | "wma" | "mid" => "Audio",
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "avif" | "ico" | "svg" | "heic"
        | "tiff" | "tif" | "psd" | "ai" | "raw" | "cr2" | "cr3" | "nef" | "dng" | "arw"
        | "blend" | "fbx" | "stl" | "obj" | "glb" | "gltf" => "Images",
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "csv" | "md"
        | "epub" | "mobi" | "odt" | "ods" | "rtf" | "azw3" | "pages" | "xps" => "Documents",
        "zip" | "rar" | "7z" | "tar" | "gz" | "gzip" | "zst" | "xz" | "bz2" | "tgz" | "iso"
        | "cab" | "lzma" | "zstd" | "wim" | "esd" | "001" | "r00" | "z01" => "Archives",
        "db" | "sqlite" | "sqlite3" | "mdf" | "ldf" | "accdb" | "mdb" | "sql" | "dump" | "ibd"
        | "frm" | "wal" | "myd" => "Databases",
        "vhd" | "vhdx" | "vmdk" | "vdi" | "vbox" | "vmx" | "avhdx" | "qcow2" => "Virtual Machines",
        "dll" | "exe" | "msi" | "appx" | "msix" | "msixbundle" | "apk" | "jar" | "com" => {
            "Programs"
        }
        "sys" | "dmp" | "etl" | "evtx" => "System",
        "bak" | "backup" | "bkp" | "tib" => "Backups",
        "rs" | "js" | "ts" | "jsx" | "tsx" | "mjs" | "py" | "php" | "go" | "java" | "kt" | "cs"
        | "cpp" | "c" | "hpp" | "h" | "vue" | "dart" | "css" | "html" | "rb" | "swift" | "ps1"
        | "sh" => "Source",
        _ => "Other",
    }
}

pub(crate) fn part(path: &str, ext: &str) -> &'static str {
    // Prioritize outer generated trees over nested build or source names.
    let mut fallback = "";
    for s in path.split('\\') {
        match s {
            ".git" => return "Git",
            "node_modules" | ".venv" | "venv" | "vendor" | "site-packages" => {
                return "Dependencies"
            }
            ".next" | ".nuxt" | "target" | "dist" | "build" | "obj" | "bin" | "coverage" => {
                return "Build"
            }
            ".cache" | "cache" | "caches" | "code cache" | "gpucache" | "__pycache__"
            | ".gradle" | ".turbo" | ".parcel-cache" | ".nuget" | "npm-cache" | ".npm" | "yarn"
            | "pnpm-store" | ".m2" | ".vs" | ".vscode" | ".cargo" | "cache_storage"
            | "inetcache" => return "Cache",
            "temp" | "tmp" => fallback = "Temp",
            "downloads" => fallback = "Downloads",
            "shadercache" | "shadercache2" => return "Shader cache",
            "mods" | "workshop" => return "Mods",
            "dlc" => return "DLC",
            "savegames" | "saved games" | "saves" => return "Saved games",
            "recordings" | "captures" | "screenshots" => return "Captures",
            "downloading" => return "Updates",
            "$recycle.bin" => return "Recycle Bin",
            "windows.old" => return "Previous Windows",
            "softwaredistribution" => return "Windows Update",
            "drivers" | "driverstore" => return "Drivers",
            "pagefile.sys" | "hiberfil.sys" | "swapfile.sys" => return "System files",
            _ if s.starts_with("thumbcache_") => return "Cache",
            _ => (),
        }
    }
    if !fallback.is_empty() {
        return fallback;
    }
    match ext {
        "log" | "etl" => "Logs",
        "tmp" | "temp" => "Temp",
        "dmp" | "mdmp" => "Crash dumps",
        "msi" | "msix" => "Installers",
        _ if kind(ext) == "Source" => "Source",
        _ => "Other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boundaries() {
        let c = Classifier::new("C:\\Apps=Programs\nC:\\Apps\\G=Games");
        assert_eq!(
            c.override_for("c:\\apps\\g\\a", "a").unwrap().category,
            "Games"
        );
        assert!(c.override_for("c:\\appstore", "").is_none());
    }
    #[test]
    fn ownership_and_type_are_independent() {
        let c = Classifier::default();
        let mut m = Markers::default();
        m.observe("cargo.toml");
        let app = c
            .folder(
                Path::new(""),
                "d:\\steamapps\\common\\sample",
                "Sample",
                None,
                &m,
                false,
            )
            .unwrap();
        assert_eq!(app.category, "Games");
        assert_eq!(kind("mp4"), "Videos");
        assert_eq!(
            part("d:\\code\\node_modules\\pack\\dist\\a.js", "js"),
            "Dependencies"
        );
    }
}
