use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub const DEFAULT_LAUNCH_URI: &str = "steam://rungameid/1222680";
pub const MAX_AUTO_BACKUPS: usize = 15;
pub const NFSS_MAGIC: &[u8; 4] = b"NFSS";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum Language {
    #[default]
    En,
    Id,
}

impl Language {
    pub fn tr<'a>(&self, en: &'a str, id: &'a str) -> &'a str {
        match self {
            Language::En => en,
            Language::Id => id,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ProfileIcon {
    Star,
    Lightning,
    Flame,
    Crown,
    Wheel,
    Heart,
}

impl ProfileIcon {
    pub fn all() -> &'static [ProfileIcon] {
        &[
            ProfileIcon::Star,
            ProfileIcon::Lightning,
            ProfileIcon::Flame,
            ProfileIcon::Crown,
            ProfileIcon::Wheel,
            ProfileIcon::Heart,
        ]
    }

    pub fn label(&self, lang: Language) -> &'static str {
        match (self, lang) {
            (ProfileIcon::Star, Language::En) => "Star",
            (ProfileIcon::Star, Language::Id) => "Bintang",
            (ProfileIcon::Lightning, Language::En) => "Lightning",
            (ProfileIcon::Lightning, Language::Id) => "Petir",
            (ProfileIcon::Flame, Language::En) => "Flame",
            (ProfileIcon::Flame, Language::Id) => "Api",
            (ProfileIcon::Crown, Language::En) => "Crown",
            (ProfileIcon::Crown, Language::Id) => "Mahkota",
            (ProfileIcon::Wheel, Language::En) => "Wheel",
            (ProfileIcon::Wheel, Language::Id) => "Roda",
            (ProfileIcon::Heart, Language::En) => "Heart",
            (ProfileIcon::Heart, Language::Id) => "Hati",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProfileEntry {
    pub id: String,
    pub name: String,
    pub color_index: usize,
    pub icon: ProfileIcon,
    pub note: String,
    #[serde(default)]
    pub rep_level: String,
    #[serde(default)]
    pub bank_amount: String,
    pub created_at: String,
    pub last_played: String,
    pub last_saved: String,
    pub has_save_file: bool,
    pub wrap_count: usize,
    pub save_size: u64,
    pub sha256_short: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub save_game_dir: PathBuf,
    pub launch_target: String,
    pub include_wraps: bool,
    #[serde(default)]
    pub language: Language,
    pub active_profile_id: Option<String>,
    pub profiles: Vec<ProfileEntry>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            save_game_dir: detect_save_game_dir(),
            launch_target: detect_launch_target(),
            include_wraps: true,
            language: Language::En,
            active_profile_id: None,
            profiles: Vec::new(),
        }
    }
}

fn write_bytes_durable(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension(
        format!(
            "{}.tmp",
            path.extension().and_then(|s| s.to_str()).unwrap_or("data")
        ),
    );
    let mut f = File::create(&tmp).map_err(|e| e.to_string())?;
    f.write_all(bytes).map_err(|e| e.to_string())?;
    f.sync_all().map_err(|e| e.to_string())?;
    drop(f);

    if path.exists() {
        let bak = path.with_extension(
            format!(
                "{}.bak",
                path.extension().and_then(|s| s.to_str()).unwrap_or("data")
            ),
        );
        if fs::copy(path, &bak).is_ok() {
            if let Ok(bf) = File::open(&bak) {
                let _ = bf.sync_all();
            }
        }
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn format_relative_time(iso: &str, lang: Language) -> String {
    if let Ok(dt) = DateTime::parse_from_rfc3339(iso) {
        let local = dt.with_timezone(&Local);
        let today = Local::now().date_naive();
        if local.date_naive() == today {
            return match lang {
                Language::En => format!("Last played today ({})", local.format("%H:%M")),
                Language::Id => format!("Terakhir main hari ini ({})", local.format("%H:%M")),
            };
        }
    }
    match lang {
        Language::En => format!("Last played {}", format_time(iso, lang)),
        Language::Id => format!("Terakhir main {}", format_time(iso, lang)),
    }
}

pub fn format_time(iso: &str, lang: Language) -> String {
    if let Ok(dt) = DateTime::parse_from_rfc3339(iso) {
        let local: DateTime<Local> = dt.with_timezone(&Local);
        let month = match (local.format("%m").to_string().as_str(), lang) {
            ("01", _) => "Jan",
            ("02", _) => "Feb",
            ("03", _) => "Mar",
            ("04", _) => "Apr",
            ("05", Language::En) => "May",
            ("05", Language::Id) => "Mei",
            ("06", _) => "Jun",
            ("07", _) => "Jul",
            ("08", Language::En) => "Aug",
            ("08", Language::Id) => "Agu",
            ("09", _) => "Sep",
            ("10", Language::En) => "Oct",
            ("10", Language::Id) => "Okt",
            ("11", _) => "Nov",
            ("12", Language::En) => "Dec",
            ("12", Language::Id) => "Des",
            _ => "",
        };
        format!(
            "{} {} {} • {}",
            local.format("%d"),
            month,
            local.format("%Y"),
            local.format("%H:%M")
        )
    } else if iso.is_empty() {
        lang.tr("Never", "Belum pernah").to_string()
    } else {
        iso.to_string()
    }
}

#[derive(Debug, Clone)]
pub struct SaveInspection {
    pub exists: bool,
    pub valid_nfss: bool,
    pub magic: String,
    pub version_hex: String,
    pub declared_payload_len: u32,
    pub actual_payload_len: u64,
    pub total_size: u64,
    pub entropy: f64,
    #[allow(dead_code)]
    pub sha256_full: String,
    pub sha256_short: String,
    #[allow(dead_code)]
    pub modified_label: String,
}

#[derive(Debug, Clone)]
pub struct BackupEntry {
    pub id: String,
    pub label: String,
    pub created_at: String,
    pub path: PathBuf,
    pub save_size: u64,
    pub wrap_count: usize,
    pub has_save_file: bool,
    pub valid_nfss: bool,
    pub is_initial: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct BackupMeta {
    label: String,
    created_at: String,
    is_initial: bool,
}

pub fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

pub fn format_id_time(iso: &str) -> String {
    if let Ok(dt) = DateTime::parse_from_rfc3339(iso) {
        let local: DateTime<Local> = dt.with_timezone(&Local);
        let month = match local.format("%m").to_string().as_str() {
            "01" => "Jan",
            "02" => "Feb",
            "03" => "Mar",
            "04" => "Apr",
            "05" => "Mei",
            "06" => "Jun",
            "07" => "Jul",
            "08" => "Agu",
            "09" => "Sep",
            "10" => "Okt",
            "11" => "Nov",
            "12" => "Des",
            _ => "",
        };
        format!(
            "{} {} {} • {}",
            local.format("%d"),
            month,
            local.format("%Y"),
            local.format("%H:%M")
        )
    } else if iso.is_empty() {
        "Belum pernah".to_string()
    } else {
        iso.to_string()
    }
}

pub fn data_root_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            // Put data cleanly beside the executable (or in project root when run from target/)
            let candidate = if dir.ends_with("release") || dir.ends_with("debug") {
                dir.parent()
                    .and_then(|p| p.parent())
                    .map(|p| p.to_path_buf())
                    .unwrap_or_else(|| dir.to_path_buf())
            } else {
                dir.to_path_buf()
            };
            return candidate.join("data");
        }
    }
    PathBuf::from("data")
}

pub fn detect_save_game_dir() -> PathBuf {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let base = PathBuf::from(profile);
        let candidates = [
            base.join("OneDrive")
                .join("Documents")
                .join("Need for Speed Heat")
                .join("SaveGame"),
            base.join("Documents")
                .join("Need for Speed Heat")
                .join("SaveGame"),
        ];
        for c in &candidates {
            if c.exists() {
                return c.clone();
            }
        }
        return candidates[0].clone();
    }
    PathBuf::from("SaveGame")
}

pub fn inspect_save_file(path: &Path) -> SaveInspection {
    if !path.exists() {
        return SaveInspection {
            exists: false,
            valid_nfss: false,
            magic: "-".to_string(),
            version_hex: "-".to_string(),
            declared_payload_len: 0,
            actual_payload_len: 0,
            total_size: 0,
            entropy: 0.0,
            sha256_full: "-".to_string(),
            sha256_short: "-".to_string(),
            modified_label: "-".to_string(),
        };
    }

    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(_) => {
            return SaveInspection {
                exists: true,
                valid_nfss: false,
                magic: "ERR".to_string(),
                version_hex: "-".to_string(),
                declared_payload_len: 0,
                actual_payload_len: 0,
                total_size: 0,
                entropy: 0.0,
                sha256_full: "-".to_string(),
                sha256_short: "-".to_string(),
                modified_label: "-".to_string(),
            };
        }
    };

    let total_size = bytes.len() as u64;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let sha_full = format!("{:x}", hasher.finalize());
    let sha_short = sha_full.chars().take(12).collect::<String>();

    let (magic, version_hex, declared_len, actual_len, valid_nfss) = if bytes.len() >= 32 {
        let m = String::from_utf8_lossy(&bytes[0..4]).to_string();
        let ver = format!(
            "{:02X} {:02X} {:02X} {:02X}",
            bytes[4], bytes[5], bytes[6], bytes[7]
        );
        let d_len = u32::from_le_bytes([bytes[28], bytes[29], bytes[30], bytes[31]]);
        let a_len = (bytes.len() - 32) as u64;
        let ok = &bytes[0..4] == NFSS_MAGIC && d_len as u64 == a_len;
        (m, ver, d_len, a_len, ok)
    } else {
        ("Pendek".to_string(), "-".to_string(), 0, 0, false)
    };

    let entropy = calc_entropy(&bytes);
    let modified_label = fs::metadata(path)
        .and_then(|m| m.modified())
        .map(|t| {
            let dt: DateTime<Local> = t.into();
            format_id_time(&dt.to_rfc3339())
        })
        .unwrap_or_else(|_| "-".to_string());

    SaveInspection {
        exists: true,
        valid_nfss,
        magic,
        version_hex,
        declared_payload_len: declared_len,
        actual_payload_len: actual_len,
        total_size,
        entropy,
        sha256_full: sha_full,
        sha256_short: sha_short,
        modified_label,
    }
}

fn calc_entropy(bytes: &[u8]) -> f64 {
    if bytes.is_empty() {
        return 0.0;
    }
    let mut freq = [0u64; 256];
    for &b in bytes {
        freq[b as usize] += 1;
    }
    let n = bytes.len() as f64;
    let mut ent = 0.0;
    for &c in &freq {
        if c > 0 {
            let p = c as f64 / n;
            ent -= p * p.log2();
        }
    }
    ent
}

pub fn count_files_in_dir(dir: &Path) -> usize {
    if !dir.exists() {
        return 0;
    }
    fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .filter(|e| e.path().is_file())
                .count()
        })
        .unwrap_or(0)
}

fn copy_dir_files(src: &Path, dst: &Path) -> io::Result<usize> {
    if dst.exists() {
        fs::remove_dir_all(dst)?;
    }
    fs::create_dir_all(dst)?;
    let mut count = 0usize;
    if src.exists() {
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file() {
                if let Some(name) = path.file_name() {
                    fs::copy(&path, dst.join(name))?;
                    count += 1;
                }
            }
        }
    }
    Ok(count)
}

fn clear_dir_files(dir: &Path) -> io::Result<()> {
    if dir.exists() {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file() {
                fs::remove_file(path)?;
            }
        }
    }
    Ok(())
}

fn slug_id(name: &str) -> String {
    let clean: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let trimmed = clean.trim_matches('_');
    let base = if trimmed.is_empty() {
        "profil"
    } else {
        trimmed
    };
    let short_base: String = base.chars().take(18).collect();
    let ts = Utc::now().format("%Y%m%d_%H%M%S_%3f");
    format!("{}_{}", short_base, ts)
}

pub fn detect_launch_target() -> String {
    #[cfg(target_os = "windows")]
    {
        // 1. Check Steam library manifest for AppID 1222680 first
        let ps = r#"
$ErrorActionPreference = 'SilentlyContinue'
# Check Steam InstallPath via registry
$steamPath = (Get-ItemProperty 'HKCU:\SOFTWARE\Valve\Steam').SteamPath
if ($steamPath) {
    $m = Join-Path $steamPath 'steamapps\appmanifest_1222680.acf'
    if (Test-Path $m) { Write-Output 'steam://rungameid/1222680'; exit 0 }
    $vdf = Join-Path $steamPath 'steamapps\libraryfolders.vdf'
    if (Test-Path $vdf) {
        $text = Get-Content $vdf -Raw
        foreach ($match in [regex]::Matches($text, '"path"\s+"([^"]+)"')) {
            $lib = $match.Groups[1].Value -replace '\\\\', '\'
            if (Test-Path (Join-Path $lib 'steamapps\appmanifest_1222680.acf')) {
                Write-Output 'steam://rungameid/1222680'
                exit 0
            }
        }
    }
}
# 2. Check Windows Uninstall Registry for EA App / Origin / custom NFS Heat install
$regRoots = @(
    'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*',
    'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*',
    'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*'
)
$entries = Get-ItemProperty $regRoots | Where-Object {
    $_.DisplayName -match 'Need for Speed.*Heat' -and $_.InstallLocation
}
foreach ($e in $entries) {
    $exe = Join-Path $e.InstallLocation 'NeedForSpeedHeat.exe'
    if (Test-Path $exe) { Write-Output $exe; exit 0 }
}
# 3. Probe common install paths across drives C..G
foreach ($drv in @('C', 'D', 'E', 'F', 'G')) {
    $cands = @(
        "${drv}:\Program Files\EA Games\Need for Speed Heat\NeedForSpeedHeat.exe",
        "${drv}:\EA Games\Need for Speed Heat\NeedForSpeedHeat.exe",
        "${drv}:\Games\Need for Speed Heat\NeedForSpeedHeat.exe",
        "${drv}:\Program Files (x86)\Origin Games\Need for Speed Heat\NeedForSpeedHeat.exe",
        "${drv}:\Origin Games\Need for Speed Heat\NeedForSpeedHeat.exe",
        "${drv}:\Program Files (x86)\Steam\steamapps\common\Need for Speed Heat\NeedForSpeedHeat.exe",
        "${drv}:\SteamLibrary\steamapps\common\Need for Speed Heat\NeedForSpeedHeat.exe",
        "${drv}:\Games\Steam\steamapps\common\Need for Speed Heat\NeedForSpeedHeat.exe"
    )
    foreach ($c in $cands) {
        if (Test-Path $c) { Write-Output $c; exit 0 }
    }
}
"#;
        if let Ok(output) = Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", ps])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
        {
            let found = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !found.is_empty() {
                return found;
            }
        }
    }
    DEFAULT_LAUNCH_URI.to_string()
}

pub fn pick_folder_dialog(title: &str) -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        let safe_title = title.replace('\'', "''");
        let ps = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $d = New-Object System.Windows.Forms.FolderBrowserDialog; \
             $d.Description = '{}'; \
             if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.SelectedPath }}",
            safe_title
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-STA", "-WindowStyle", "Hidden", "-Command", &ps])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if path.is_empty() {
            None
        } else {
            Some(PathBuf::from(path))
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = title;
        None
    }
}

pub fn pick_exe_dialog(title: &str) -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        let safe_title = title.replace('\'', "''");
        let ps = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $d = New-Object System.Windows.Forms.OpenFileDialog; \
             $d.Title = '{}'; \
             $d.Filter = 'Executable (*.exe)|*.exe|All Files (*.*)|*.*'; \
             if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.FileName }}",
            safe_title
        );
        let out = Command::new("powershell")
            .args(["-NoProfile", "-STA", "-WindowStyle", "Hidden", "-Command", &ps])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if path.is_empty() {
            None
        } else {
            Some(PathBuf::from(path))
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = title;
        None
    }
}

pub fn is_nfs_heat_running() -> bool {
    #[cfg(target_os = "windows")]
    {
        let out = Command::new("tasklist")
            .args(["/FI", "IMAGENAME eq NeedForSpeedHeat.exe", "/NH"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        if let Ok(output) = out {
            let text = String::from_utf8_lossy(&output.stdout).to_lowercase();
            return text.contains("needforspeedheat.exe");
        }
        false
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

pub fn launch_game(target: &str) -> Result<(), String> {
    let trimmed = target.trim();
    if trimmed.is_empty() {
        return Err("Alamat/path peluncur NFS Heat masih kosong.".to_string());
    }

    #[cfg(target_os = "windows")]
    {
        let res = if trimmed.contains("://") {
            Command::new("cmd")
                .args(["/C", "start", "", trimmed])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn()
        } else {
            let p = Path::new(trimmed);
            if !p.exists() {
                return Err(format!("File tidak ditemukan:\n{}", trimmed));
            }
            let mut cmd = Command::new(p);
            if let Some(parent) = p.parent() {
                cmd.current_dir(parent);
            }
            cmd.spawn()
        };
        res.map(|_| ())
            .map_err(|e| format!("Gagal membuka NFS Heat: {}", e))
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err(format!("Launcher Windows tidak aktif untuk: {}", trimmed))
    }
}

pub fn open_in_explorer(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let _ = fs::create_dir_all(path);
        Command::new("explorer.exe")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Gagal membuka folder: {}", e))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = path;
        Ok(())
    }
}

pub struct SaveManager {
    pub root: PathBuf,
    pub config: AppConfig,
}

impl SaveManager {
    pub fn new(root: PathBuf) -> Self {
        let mut mgr = Self {
            root,
            config: AppConfig::default(),
        };
        let _ = fs::create_dir_all(mgr.profiles_dir());
        let _ = fs::create_dir_all(mgr.backups_dir());
        let _ = fs::create_dir_all(mgr.trash_dir());
        mgr.load_config();
        mgr.bootstrap_first_run();
        mgr.refresh_metadata();
        mgr
    }

    pub fn config_path(&self) -> PathBuf {
        self.root.join("config.json")
    }

    pub fn profiles_dir(&self) -> PathBuf {
        self.root.join("profiles")
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.root.join("backups")
    }

    pub fn trash_dir(&self) -> PathBuf {
        self.root.join("trash")
    }

    pub fn live_save_file(&self) -> PathBuf {
        self.config.save_game_dir.join("savegame").join("1")
    }

    pub fn live_wraps_dir(&self) -> PathBuf {
        self.config.save_game_dir.join("wraps")
    }

    pub fn profile_dir(&self, id: &str) -> PathBuf {
        self.profiles_dir().join(id)
    }

    pub fn load_config(&mut self) {
        let path = self.config_path();
        let bak = self.root.join("config.json.bak");
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&raw) {
                self.config = cfg;
                return;
            }
        }
        // Fallback to .bak if config.json was corrupted (e.g. power outage)
        if let Ok(raw) = fs::read_to_string(&bak) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&raw) {
                self.config = cfg;
                let _ = self.save_config();
            }
        }
    }

    pub fn save_config(&self) -> Result<(), String> {
        let json = serde_json::to_string_pretty(&self.config).map_err(|e| e.to_string())?;
        write_bytes_durable(&self.config_path(), json.as_bytes())
    }

    fn bootstrap_first_run(&mut self) {
        if !self.config.profiles.is_empty() {
            return;
        }
        let live_file = self.live_save_file();
        if !live_file.exists() {
            return;
        }

        // Permanent initial safety backup
        let _ = self.create_backup("Backup Asli Awal (Otomatis)", true);

        let id = "profil_utama".to_string();
        let slot = self.profile_dir(&id);
        let _ = self.copy_live_to_slot(&slot);
        let insp = inspect_save_file(&slot.join("savegame").join("1"));
        let wrap_count = count_files_in_dir(&slot.join("wraps"));
        let now = now_iso();
        self.config.profiles.push(ProfileEntry {
            id: id.clone(),
            name: "Profil Utama".to_string(),
            color_index: 0,
            icon: ProfileIcon::Crown,
            note: "Save asli yang otomatis disimpan saat pertama dibuka.".to_string(),
            rep_level: String::new(),
            bank_amount: String::new(),
            created_at: now.clone(),
            last_played: now.clone(),
            last_saved: now,
            has_save_file: insp.exists,
            wrap_count,
            save_size: insp.total_size,
            sha256_short: insp.sha256_short,
        });
        self.config.active_profile_id = Some(id);
        let _ = self.save_config();
    }

    fn copy_live_to_slot(&self, slot_dir: &Path) -> Result<(), String> {
        let sg_dst = slot_dir.join("savegame");
        fs::create_dir_all(&sg_dst).map_err(|e| e.to_string())?;
        let live_file = self.live_save_file();
        let dst_file = sg_dst.join("1");
        if live_file.exists() {
            fs::copy(&live_file, &dst_file)
                .map_err(|e| format!("Gagal menyalin file save: {}", e))?;
        } else if dst_file.exists() {
            let _ = fs::remove_file(&dst_file);
        }

        if self.config.include_wraps {
            copy_dir_files(&self.live_wraps_dir(), &slot_dir.join("wraps"))
                .map_err(|e| format!("Gagal menyalin wrap mobil: {}", e))?;
        }
        Ok(())
    }

    fn copy_slot_to_live(&self, slot_dir: &Path) -> Result<(), String> {
        let sg_dir = self.config.save_game_dir.join("savegame");
        fs::create_dir_all(&sg_dir).map_err(|e| e.to_string())?;
        let src_file = slot_dir.join("savegame").join("1");
        let live_file = self.live_save_file();

        if src_file.exists() {
            let insp = inspect_save_file(&src_file);
            if !insp.valid_nfss {
                return Err(format!(
                    "File save di profil ini tidak valid (header '{}', bukan NFSS).",
                    insp.magic
                ));
            }
            // Write to temp file first, then rename for atomic safety
            let tmp = sg_dir.join("1.tmp_swap");
            fs::copy(&src_file, &tmp).map_err(|e| format!("Gagal menulis save baru: {}", e))?;
            if live_file.exists() {
                fs::remove_file(&live_file)
                    .map_err(|e| format!("Gagal mengganti save lama: {}", e))?;
            }
            fs::rename(&tmp, &live_file).map_err(|e| format!("Gagal finalisasi save: {}", e))?;
        } else if live_file.exists() {
            fs::remove_file(&live_file)
                .map_err(|e| format!("Gagal mengosongkan save untuk profil baru: {}", e))?;
        }

        if self.config.include_wraps {
            let src_wraps = slot_dir.join("wraps");
            let live_wraps = self.live_wraps_dir();
            if src_wraps.exists() {
                copy_dir_files(&src_wraps, &live_wraps)
                    .map_err(|e| format!("Gagal memulihkan wrap mobil: {}", e))?;
            } else {
                fs::create_dir_all(&live_wraps).map_err(|e| e.to_string())?;
                clear_dir_files(&live_wraps)
                    .map_err(|e| format!("Gagal membersihkan wrap mobil: {}", e))?;
            }
        }
        Ok(())
    }

    pub fn refresh_metadata(&mut self) {
        let profiles_dir = self.profiles_dir();
        for p in &mut self.config.profiles {
            let slot = profiles_dir.join(&p.id);
            let save_path = slot.join("savegame").join("1");
            let insp = inspect_save_file(&save_path);
            p.has_save_file = insp.exists;
            p.save_size = insp.total_size;
            p.sha256_short = insp.sha256_short;
            p.wrap_count = count_files_in_dir(&slot.join("wraps"));
        }
    }

    pub fn active_profile(&self) -> Option<&ProfileEntry> {
        let id = self.config.active_profile_id.as_deref()?;
        self.config.profiles.iter().find(|p| p.id == id)
    }

    pub fn inspect_live_save(&self) -> SaveInspection {
        inspect_save_file(&self.live_save_file())
    }

    pub fn live_wrap_count(&self) -> usize {
        count_files_in_dir(&self.live_wraps_dir())
    }

    pub fn create_backup(&self, label: &str, is_initial: bool) -> Result<BackupEntry, String> {
        let ts = Utc::now().format("%Y%m%d_%H%M%S_%3f");
        let id = if is_initial {
            "initial_original_backup".to_string()
        } else {
            format!("bak_{}", ts)
        };
        let bdir = self.backups_dir().join(&id);
        fs::create_dir_all(&bdir).map_err(|e| e.to_string())?;
        self.copy_live_to_slot(&bdir)?;
        let now = now_iso();
        let meta = BackupMeta {
            label: label.to_string(),
            created_at: now.clone(),
            is_initial,
        };
        let meta_json = serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?;
        write_bytes_durable(&bdir.join("meta.json"), meta_json.as_bytes())?;

        self.prune_old_backups();

        let insp = inspect_save_file(&bdir.join("savegame").join("1"));
        let wrap_count = count_files_in_dir(&bdir.join("wraps"));
        Ok(BackupEntry {
            id,
            label: label.to_string(),
            created_at: now,
            path: bdir,
            save_size: insp.total_size,
            wrap_count,
            has_save_file: insp.exists,
            valid_nfss: insp.valid_nfss,
            is_initial,
        })
    }

    fn prune_old_backups(&self) {
        let mut auto_list = self
            .list_backups()
            .into_iter()
            .filter(|b| !b.is_initial)
            .collect::<Vec<_>>();
        if auto_list.len() > MAX_AUTO_BACKUPS {
            // list_backups returns newest first
            for old in auto_list.drain(MAX_AUTO_BACKUPS..) {
                let _ = fs::remove_dir_all(old.path);
            }
        }
    }

    pub fn list_backups(&self) -> Vec<BackupEntry> {
        let mut out = Vec::new();
        let Ok(rd) = fs::read_dir(self.backups_dir()) else {
            return out;
        };
        for entry in rd.filter_map(|e| e.ok()) {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let id = entry.file_name().to_string_lossy().to_string();
            let meta = fs::read_to_string(path.join("meta.json"))
                .ok()
                .and_then(|s| serde_json::from_str::<BackupMeta>(&s).ok())
                .unwrap_or(BackupMeta {
                    label: id.clone(),
                    created_at: String::new(),
                    is_initial: id == "initial_original_backup",
                });
            let insp = inspect_save_file(&path.join("savegame").join("1"));
            let wrap_count = count_files_in_dir(&path.join("wraps"));
            out.push(BackupEntry {
                id,
                label: meta.label,
                created_at: meta.created_at,
                path,
                save_size: insp.total_size,
                wrap_count,
                has_save_file: insp.exists,
                valid_nfss: insp.valid_nfss,
                is_initial: meta.is_initial,
            });
        }
        out.sort_by(|a, b| {
            b.is_initial
                .cmp(&a.is_initial)
                .then_with(|| b.created_at.cmp(&a.created_at))
        });
        out
    }

    pub fn sync_active_profile(&mut self) -> Result<String, String> {
        let Some(active_id) = self.config.active_profile_id.clone() else {
            return Err("Belum ada profil aktif.".to_string());
        };
        let slot = self.profile_dir(&active_id);
        self.copy_live_to_slot(&slot)?;
        let insp = inspect_save_file(&slot.join("savegame").join("1"));
        let wrap_count = count_files_in_dir(&slot.join("wraps"));
        let now = now_iso();
        let mut name = active_id.clone();
        if let Some(p) = self.config.profiles.iter_mut().find(|p| p.id == active_id) {
            p.last_saved = now;
            p.has_save_file = insp.exists;
            p.save_size = insp.total_size;
            p.sha256_short = insp.sha256_short;
            p.wrap_count = wrap_count;
            name = p.name.clone();
        }
        self.save_config()?;
        Ok(name)
    }

    pub fn create_profile(
        &mut self,
        name: &str,
        color_index: usize,
        icon: ProfileIcon,
        note: &str,
        rep_level: &str,
        bank_amount: &str,
        source: NewProfileSource,
    ) -> Result<String, String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("Nama profil tidak boleh kosong ya!".to_string());
        }
        let id = slug_id(trimmed);
        let slot = self.profile_dir(&id);
        fs::create_dir_all(slot.join("savegame")).map_err(|e| e.to_string())?;
        fs::create_dir_all(slot.join("wraps")).map_err(|e| e.to_string())?;

        match source {
            NewProfileSource::CopyLive => {
                self.copy_live_to_slot(&slot)?;
            }
            NewProfileSource::CopyProfile(ref src_id) => {
                let src_slot = self.profile_dir(src_id);
                let src_file = src_slot.join("savegame").join("1");
                if src_file.exists() {
                    fs::copy(&src_file, slot.join("savegame").join("1"))
                        .map_err(|e| format!("Gagal menyalin profil sumber: {}", e))?;
                }
                if self.config.include_wraps && src_slot.join("wraps").exists() {
                    copy_dir_files(&src_slot.join("wraps"), &slot.join("wraps"))
                        .map_err(|e| format!("Gagal menyalin wrap sumber: {}", e))?;
                }
            }
            NewProfileSource::FreshEmpty => {
                // Leave savegame/1 absent so NFS Heat creates a fresh save on next launch
            }
        }

        let insp = inspect_save_file(&slot.join("savegame").join("1"));
        let wrap_count = count_files_in_dir(&slot.join("wraps"));
        let now = now_iso();
        self.config.profiles.push(ProfileEntry {
            id: id.clone(),
            name: trimmed.to_string(),
            color_index,
            icon,
            note: note.trim().to_string(),
            rep_level: rep_level.trim().to_string(),
            bank_amount: bank_amount.trim().to_string(),
            created_at: now.clone(),
            last_played: String::new(),
            last_saved: now,
            has_save_file: insp.exists,
            wrap_count,
            save_size: insp.total_size,
            sha256_short: insp.sha256_short,
        });
        self.save_config()?;
        Ok(id)
    }

    pub fn update_profile(
        &mut self,
        id: &str,
        name: &str,
        color_index: usize,
        icon: ProfileIcon,
        note: &str,
        rep_level: &str,
        bank_amount: &str,
    ) -> Result<(), String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("Nama profil tidak boleh kosong ya!".to_string());
        }
        let Some(p) = self.config.profiles.iter_mut().find(|p| p.id == id) else {
            return Err("Profil tidak ditemukan.".to_string());
        };
        p.name = trimmed.to_string();
        p.color_index = color_index;
        p.icon = icon;
        p.note = note.trim().to_string();
        p.rep_level = rep_level.trim().to_string();
        p.bank_amount = bank_amount.trim().to_string();
        self.save_config()
    }

    pub fn switch_to_profile(&mut self, target_id: &str, check_running: bool) -> Result<String, String> {
        if check_running && is_nfs_heat_running() {
            return Err("Tutup dulu NFS Heat sebelum ganti profil ya!".to_string());
        }
        let Some(target) = self.config.profiles.iter().find(|p| p.id == target_id).cloned() else {
            return Err("Profil tujuan tidak ditemukan.".to_string());
        };

        // Always take a rolling backup before touching the live save
        let backup_label = match self.active_profile() {
            Some(cur) => format!("Otomatis sebelum ganti dari '{}'", cur.name),
            None => "Otomatis sebelum ganti profil".to_string(),
        };
        let _ = self.create_backup(&backup_label, false);

        // Sync live progress back into currently active profile
        if let Some(cur_id) = self.config.active_profile_id.clone() {
            if cur_id != target_id {
                let _ = self.sync_active_profile();
            }
        }

        // Load target slot into live SaveGame directory
        let target_slot = self.profile_dir(target_id);
        self.copy_slot_to_live(&target_slot)?;

        self.config.active_profile_id = Some(target_id.to_string());
        let now = now_iso();
        if let Some(p) = self.config.profiles.iter_mut().find(|p| p.id == target_id) {
            p.last_played = now;
        }
        self.save_config()?;
        self.refresh_metadata();
        Ok(target.name)
    }

    pub fn restore_backup(&mut self, backup: &BackupEntry, check_running: bool) -> Result<(), String> {
        if check_running && is_nfs_heat_running() {
            return Err("Tutup dulu NFS Heat sebelum memulihkan backup ya!".to_string());
        }
        let _ = self.create_backup("Otomatis sebelum restore backup", false);
        self.copy_slot_to_live(&backup.path)?;
        if self.config.active_profile_id.is_some() {
            let _ = self.sync_active_profile();
        }
        self.refresh_metadata();
        Ok(())
    }

    pub fn delete_profile(&mut self, id: &str) -> Result<String, String> {
        if self.config.active_profile_id.as_deref() == Some(id) {
            return Err("Profil yang sedang aktif tidak bisa dihapus. Pindah dulu ke profil lain.".to_string());
        }
        let idx = self
            .config
            .profiles
            .iter()
            .position(|p| p.id == id)
            .ok_or_else(|| "Profil tidak ditemukan.".to_string())?;
        let removed = self.config.profiles.remove(idx);

        // Safe delete: move to trash/ instead of permanent wipe
        let src = self.profile_dir(id);
        if src.exists() {
            let dst = self
                .trash_dir()
                .join(format!("{}_{}", id, Utc::now().format("%Y%m%d_%H%M%S")));
            let _ = fs::rename(&src, &dst);
        }
        self.save_config()?;
        Ok(removed.name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewProfileSource {
    CopyLive,
    CopyProfile(String),
    FreshEmpty,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_fake_nfss(payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(32 + payload.len());
        out.extend_from_slice(b"NFSS");
        out.extend_from_slice(&[0x04, 0x01, 0x03, 0x00]);
        out.extend_from_slice(&[0xAA; 20]);
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn test_inspect_valid_and_invalid_nfss() {
        let tmp = std::env::temp_dir().join("nfs_heat_mgr_test_inspect");
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();

        let valid_path = tmp.join("valid");
        fs::write(&valid_path, make_fake_nfss(b"hello_world_save_data")).unwrap();
        let insp = inspect_save_file(&valid_path);
        assert!(insp.exists);
        assert!(insp.valid_nfss);
        assert_eq!(insp.magic, "NFSS");
        assert_eq!(insp.declared_payload_len, 21);
        assert_eq!(insp.actual_payload_len, 21);

        let bad_path = tmp.join("bad");
        fs::write(&bad_path, b"NOT_A_VALID_SAVE_FILE_1234567890_EXTRA").unwrap();
        let bad_insp = inspect_save_file(&bad_path);
        assert!(bad_insp.exists);
        assert!(!bad_insp.valid_nfss);

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_profile_switch_preserves_progress_and_wraps() {
        let tmp = std::env::temp_dir().join("nfs_heat_mgr_test_switch");
        let _ = fs::remove_dir_all(&tmp);
        let save_dir = tmp.join("SaveGame");
        let mgr_dir = tmp.join("mgr_data");
        fs::create_dir_all(save_dir.join("savegame")).unwrap();
        fs::create_dir_all(save_dir.join("wraps")).unwrap();

        let data_a_v1 = make_fake_nfss(b"SAVE_A_VERSION_1");
        let data_a_v2 = make_fake_nfss(b"SAVE_A_VERSION_2_PROGRESS");
        fs::write(save_dir.join("savegame").join("1"), &data_a_v1).unwrap();
        fs::write(save_dir.join("wraps").join("wrap_a"), b"WRAP_A").unwrap();

        let mut mgr = SaveManager {
            root: mgr_dir.clone(),
            config: AppConfig {
                save_game_dir: save_dir.clone(),
                launch_target: DEFAULT_LAUNCH_URI.to_string(),
                include_wraps: true,
                language: Language::En,
                active_profile_id: None,
                profiles: Vec::new(),
            },
        };
        fs::create_dir_all(mgr.profiles_dir()).unwrap();
        fs::create_dir_all(mgr.backups_dir()).unwrap();
        fs::create_dir_all(mgr.trash_dir()).unwrap();
        mgr.bootstrap_first_run();
        assert_eq!(mgr.config.profiles.len(), 1);
        let id_a = mgr.config.profiles[0].id.clone();

        // Create profile B fresh
        let id_b = mgr
            .create_profile("Adik", 1, ProfileIcon::Star, "Mulai baru", "", "", NewProfileSource::FreshEmpty)
            .unwrap();

        // Simulate Kid A playing more before switching to Kid B
        fs::write(save_dir.join("savegame").join("1"), &data_a_v2).unwrap();
        fs::write(save_dir.join("wraps").join("wrap_a2"), b"WRAP_A2").unwrap();

        // Switch to Kid B (should sync Kid A's v2 progress first, then clear live for fresh B)
        mgr.switch_to_profile(&id_b, false).unwrap();
        assert!(!save_dir.join("savegame").join("1").exists());
        assert_eq!(count_files_in_dir(&save_dir.join("wraps")), 0);

        // Simulate Kid B generating a new save
        let data_b = make_fake_nfss(b"SAVE_B_NEW_CAR");
        fs::write(save_dir.join("savegame").join("1"), &data_b).unwrap();
        fs::write(save_dir.join("wraps").join("wrap_b"), b"WRAP_B").unwrap();

        // Switch back to Kid A -> must get v2 progress + 2 wraps!
        mgr.switch_to_profile(&id_a, false).unwrap();
        assert_eq!(fs::read(save_dir.join("savegame").join("1")).unwrap(), data_a_v2);
        assert_eq!(count_files_in_dir(&save_dir.join("wraps")), 2);

        // Switch back to Kid B -> must still have Kid B's save + 1 wrap!
        mgr.switch_to_profile(&id_b, false).unwrap();
        assert_eq!(fs::read(save_dir.join("savegame").join("1")).unwrap(), data_b);
        assert_eq!(count_files_in_dir(&save_dir.join("wraps")), 1);

        // Initial backup must exist
        let backups = mgr.list_backups();
        assert!(backups.iter().any(|b| b.is_initial));

        let _ = fs::remove_dir_all(&tmp);
    }
}
