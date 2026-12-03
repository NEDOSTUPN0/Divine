//! Divine's own settings plus the XDG paths it works with.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::known_fixes::Fix;
use crate::log::warn;
use crate::runtimes::Runtime;

const APP_DIR: &str = "divine";

pub fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("/"))
}

pub fn config_dir() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| home().join(".config"))
        .join(APP_DIR)
}

/// Where the log of a session lands. State rather than cache: it outlives the
/// run it describes, and it is the first thing to ask for once a launch has
/// gone wrong and the window is already closed.
pub fn state_dir() -> PathBuf {
    dirs::state_dir()
        .unwrap_or_else(|| home().join(".local/state"))
        .join(APP_DIR)
}

pub fn log_file() -> PathBuf {
    state_dir().join("divine.log")
}

/// The log of the last game started from a shortcut.
pub fn launch_log_file() -> PathBuf {
    state_dir().join("launch.log")
}

pub fn cache_dir() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| home().join(".cache"))
        .join(APP_DIR)
}

pub fn covers_dir() -> PathBuf {
    cache_dir().join("covers")
}

/// Epic's in-game overlay, downloaded once and shared by every prefix.
pub fn eos_overlay_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| home().join(".local/share"))
        .join(APP_DIR)
        .join("eos_overlay")
}

/// The Epic Games Launcher wrapper, when Divine had to fetch one because the
/// build did not ship it. A packaged copy under share/divine wins over this.
pub fn shim_file() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| home().join(".local/share"))
        .join(APP_DIR)
        .join(crate::shim::EXE)
}

/// Anti-cheat runtimes Divine downloads, one directory per runtime.
pub fn runtimes_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| home().join(".local/share"))
        .join(APP_DIR)
        .join("runtimes")
}

/// Divine keeps legendary's state to itself so a system-wide legendary install
/// (whose config.ini may even be read-only) is never touched. Heroic does the same.
/// Cached manifest sizes, one file per game build.
pub fn manifests_dir() -> PathBuf {
    cache_dir().join("manifests")
}

/// Cached store text, one file per game namespace.
pub fn store_dir() -> PathBuf {
    cache_dir().join("store")
}

/// Cached component lists, one file per game that has them.
pub fn sdl_dir() -> PathBuf {
    cache_dir().join("sdl")
}

/// The sessions of the signed-in accounts legendary is not using right now.
pub fn accounts_dir() -> PathBuf {
    config_dir().join("accounts")
}

pub fn legendary_config_dir() -> PathBuf {
    config_dir().join("legendaryConfig").join("legendary")
}

/// legendary/heroic config directories we can import already-installed games from.
pub fn foreign_legendary_dirs() -> Vec<PathBuf> {
    let base = dirs::config_dir().unwrap_or_else(|| home().join(".config"));
    vec![
        base.join("legendary"),
        base.join("heroic")
            .join("legendaryConfig")
            .join("legendary"),
    ]
}

/// How the window was left, so it comes back the same: its size, and the game
/// pages whose known fixes were folded away.
///
/// Only what the window manager cannot work out for itself: the position is
/// none of an application's business under Wayland, and asking for one is
/// ignored anyway.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowState {
    pub width: i32,
    pub height: i32,
    pub maximized: bool,
    /// App names. Folded once, a game's fixes stay folded until unfolded:
    /// the note is worth reading the first time, not every time.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub folded_fixes: BTreeSet<String>,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            width: 1150,
            height: 760,
            maximized: false,
            folded_fixes: BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub legendary: String,
    pub umu: String,
    pub install_dir: PathBuf,
    pub prefixes_dir: PathBuf,
    /// Where builds downloaded through Divine are unpacked.
    pub proton_dir: PathBuf,
    /// An entry in the applications menu for every installed game.
    pub shortcuts: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RunnerSettings {
    /// umu handles the prefix, protonfixes and the Steam Linux Runtime. With it
    /// off, Divine calls `proton run` directly, which is really only for
    /// debugging umu itself.
    pub use_umu: bool,
    /// Absolute path to a Proton directory, or the literal "GE-Proton" which
    /// tells umu to fetch and use the latest GE-Proton release.
    pub proton: String,
    pub gamemode: bool,
    pub mangohud: bool,
    /// Not alternatives: Proton turns all three on and Wine picks the best the
    /// kernel offers, so the environment only carries switches to turn them off.
    /// ntsync exists in GE-Proton and CachyOS builds only, and Valve's Proton
    /// ignores the variable.
    pub esync: bool,
    pub fsync: bool,
    pub ntsync: bool,
    /// Swap winex11.drv for winewayland.drv. GE-Proton and CachyOS builds only,
    /// and still experimental upstream.
    pub wayland: bool,
    /// Only reaches the game together with `wayland`: Proton drives HDR through
    /// winewayland, so on XWayland the variable does nothing. Heroic pairs them
    /// the same way.
    pub hdr: bool,
    /// Epic's in-game overlay, for the games that use Epic Online Services.
    pub eos_overlay: bool,
    /// Sync saves with Epic around every launch, for the games that support it.
    pub cloud_saves: bool,
    /// Name handed to games instead of the Epic display name. Empty leaves it
    /// alone. Only the one argument changes: the account id and the login code
    /// stay real, so this is a label, not a disguise.
    pub override_username: String,
    /// Report finished play sessions to Epic, so its counter matches Divine's.
    pub report_playtime: bool,
    /// Valve's own builds are hidden until asked for.
    pub show_steam_proton: bool,
}

/// Per-game overrides, keyed by Epic app name. Every field is optional: an empty
/// string means "use the global setting".
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GameSettings {
    /// umu game id, e.g. "umu-271590". Empty means Divine looks it up.
    pub umu_id: String,
    pub proton: String,
    /// A Steam style line, see [`crate::launch_options`]. Read from `args` too,
    /// which is what it was called while it held game arguments alone.
    #[serde(alias = "args")]
    pub launch_options: String,
    /// Two letter language code handed to legendary, e.g. "ru".
    pub language: String,
    /// Executable to start instead of the one the manifest names, relative to
    /// the game folder. legendary's own answer to a game that ships a launcher
    /// of its own, which is the case its warnings point at.
    pub override_exe: String,
    /// Overrides the global name games are told. Empty follows it.
    pub override_username: String,
    /// Start without asking Epic anything. Skips the update check too, since
    /// legendary only makes that while online.
    pub offline: bool,
    /// Start a build Epic has moved past. Without this legendary refuses: it
    /// exits rather than warning.
    pub skip_update_check: bool,
    /// Start the game through a wrapper named EpicGamesLauncher.exe. Rockstar
    /// titles refuse to see the game as owned without it. `None` follows the
    /// known fixes, like the two runtimes below.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fake_epic_launcher: Option<bool>,
    /// Anti-cheat runtimes Proton mounts into the prefix. Per game only: they
    /// are dead weight for the many titles that ship neither anti-cheat.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eac: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub battleye: Option<bool>,
    #[serde(flatten, skip_serializing)]
    pub old_switches: OldSwitches,
    /// Overrides of the matching global switches. `None` means "follow global";
    /// they are skipped when writing so an untouched game stays out of the file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub use_umu: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wayland: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hdr: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eos_overlay: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cloud_saves: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub esync: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fsync: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ntsync: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gamemode: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mangohud: Option<bool>,
    /// NVIDIA's Smooth Motion, a frame the driver makes up between every two
    /// the game renders. See src/nvidia.rs.
    pub smooth_motion: bool,
    /// Extra environment for the game. This and the tables below are kept
    /// last: TOML wants tables after values.
    pub env: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Gamescope::is_default")]
    pub gamescope: Gamescope,
    #[serde(skip_serializing_if = "Dlss::is_default")]
    pub dlss: Dlss,
    #[serde(skip_serializing_if = "Fsr::is_default")]
    pub fsr: Fsr,
    #[serde(skip_serializing_if = "Xess::is_default")]
    pub xess: Xess,
}

/// AMD's upscaling for one game; see src/upscalers.rs. Versions are named as
/// Proton's list names them, and empty leaves the pick to Proton.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fsr {
    /// FSR 4 in games that ship FSR 3.1, through AMD's driver library.
    pub fsr4: bool,
    pub fsr4_version: String,
    /// AMD's machine learning frame generation, which comes with FSR 4.
    pub ml_frame_generation: bool,
    /// FSR 4's watermarks, one for upscaling and one for frame generation.
    pub indicator: bool,
    /// Newer FidelityFX SDK libraries in place of the game's FSR 3.1 ones.
    pub sdk: bool,
    pub sdk_version: String,
}

impl Fsr {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Intel's upscaling for one game: newer XeSS libraries in place of the
/// game's.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Xess {
    pub upgrade: bool,
    pub version: String,
}

impl Xess {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// What a game's DLSS is told to do instead of what it asks for; see
/// src/nvidia.rs. Per game only, like gamescope: a preset is a choice about
/// one game. `None` and zero leave a setting to the game.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Dlss {
    /// Newer DLSS libraries in place of the ones the game shipped with.
    pub upgrade: bool,
    /// The version to upgrade to, as Proton's list names it. Empty takes the
    /// newest.
    pub version: String,
    /// A newer Streamline in place of the game's, for games whose own is too
    /// old to take the frame generation overrides.
    pub streamline: bool,
    /// Empty takes the newest, as with `version`.
    pub streamline_version: String,
    /// The labels the driver draws in a corner while DLSS runs.
    pub indicator: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sr_preset: Option<DlssPreset>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sr_mode: Option<DlssMode>,
    /// Render scale in percent, read only with [`DlssMode::Custom`].
    pub sr_scale: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rr_preset: Option<DlssPreset>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rr_mode: Option<DlssMode>,
    pub rr_scale: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fg_preset: Option<DlssPreset>,
    /// Frames shown per frame rendered, 2 to 6. Ignored while `fg_dynamic`.
    pub fg_multiplier: u8,
    /// Frame generation that picks its multiplier as it goes, to hold
    /// `fg_target_fps`.
    pub fg_dynamic: bool,
    /// Zero lets the driver aim for the display's refresh rate.
    pub fg_target_fps: u32,
    /// The most a dynamic multiplier may reach, 2 to 6.
    pub fg_dynamic_max: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nr_preset: Option<DlssPreset>,
}

impl Dlss {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// A DLSS model, by the letter NVIDIA gives it. Which letters mean anything
/// depends on the feature; see [`crate::nvidia`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DlssPreset {
    /// Whatever the driver currently recommends.
    Latest,
    A,
    B,
    C,
    D,
    E,
    F,
    J,
    K,
    L,
    M,
}

/// How far below the output resolution DLSS renders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DlssMode {
    Dlaa,
    Quality,
    Balanced,
    Performance,
    UltraPerformance,
    Custom,
}

/// Running a game inside gamescope; see src/gamescope.rs. Per game only, like
/// the launch options: a resolution is a choice about one game.
///
/// Zero and `None` leave a setting to gamescope, so Divine never passes a
/// value nobody picked.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gamescope {
    pub enabled: bool,
    /// What the game renders at.
    pub game_width: u32,
    pub game_height: u32,
    /// The window gamescope opens, and what the game is scaled up to.
    pub output_width: u32,
    pub output_height: u32,
    pub refresh_rate: u32,
    pub window: GamescopeWindow,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scaler: Option<GamescopeScaler>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filter: Option<GamescopeFilter>,
    /// 0 is the sharpest and 20 the softest, as gamescope counts it. Only
    /// read with a filter that sharpens.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sharpness: Option<u8>,
    /// `--hdr-enabled`, and DXVK told to output HDR. Separate from the
    /// global HDR switch, which goes through Wine Wayland and has no effect in
    /// here.
    pub hdr: bool,
    pub grab_keyboard: bool,
    /// Relative mouse movement all the time, for games whose camera spins
    /// away when gamescope switches modes on them.
    pub force_grab_cursor: bool,
    /// Anything else gamescope takes, as one shell-style line.
    pub extra_args: String,
}

impl Gamescope {
    fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GamescopeWindow {
    #[default]
    Windowed,
    Borderless,
    Fullscreen,
}

/// How the game's frame is fitted into the window. The names are gamescope's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GamescopeScaler {
    Auto,
    Integer,
    Fit,
    Fill,
    Stretch,
}

/// How the game's frame is resampled on the way up. The names are gamescope's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GamescopeFilter {
    Linear,
    Nearest,
    Fsr,
    Nis,
    Pixel,
    Sgsr,
}

/// The wrapper and the two runtimes as plain switches, the way Divine wrote
/// them before the known fixes. Read once, carried over by
/// [`GameSettings::carry_over_switches`], and never written again.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct OldSwitches {
    use_fake_epic_exe: bool,
    eac_runtime: bool,
    battleye_runtime: bool,
}

impl GameSettings {
    /// Whether the game starts through the wrapper: the override if there is
    /// one, otherwise whatever the known fixes say about this game.
    pub fn fake_epic_launcher(&self, fix: Option<&Fix>) -> bool {
        self.fake_epic_launcher
            .unwrap_or_else(|| fix.is_some_and(|fix| fix.fake_epic_launcher))
    }

    /// Same rule as [`Self::fake_epic_launcher`], for one anti-cheat runtime.
    /// The one exception to "an override always wins": the EAC runtime is the
    /// old Linux build of EAC, and a game on Easy Anti-Cheat for Linux never
    /// loads it, so a switch left on from before only gets in the way.
    pub fn runtime_enabled(&self, runtime: Runtime, fix: Option<&Fix>) -> bool {
        if runtime == Runtime::Eac && fix.is_some_and(|fix| fix.eac_linux_v2) {
            return false;
        }
        self.runtime_override(runtime)
            .unwrap_or_else(|| fix.is_some_and(|fix| fix.runtime(runtime)))
    }

    pub fn runtime_override(&self, runtime: Runtime) -> Option<bool> {
        match runtime {
            Runtime::Eac => self.eac,
            Runtime::BattlEye => self.battleye,
        }
    }

    pub fn set_runtime_override(&mut self, runtime: Runtime, value: Option<bool>) {
        match runtime {
            Runtime::Eac => self.eac = value,
            Runtime::BattlEye => self.battleye = value,
        }
    }

    /// A switch an older Divine wrote as on stays on: as an override, unless
    /// the known fix for the game turns it on anyway, in which case the game
    /// simply follows the fix. One written as off is left to the fix too: back
    /// then off was where every switch started, not something anybody chose.
    fn carry_over_switches(&mut self, fix: Option<&Fix>) {
        let old = std::mem::take(&mut self.old_switches);
        if old.use_fake_epic_exe && self.fake_epic_launcher.is_none() {
            let fixed = fix.is_some_and(|fix| fix.fake_epic_launcher);
            self.fake_epic_launcher = crate::known_fixes::departure(true, fixed);
        }
        for (was_on, runtime) in [
            (old.eac_runtime, Runtime::Eac),
            (old.battleye_runtime, Runtime::BattlEye),
        ] {
            if was_on && self.runtime_override(runtime).is_none() {
                let carried = crate::known_fixes::departure(
                    true,
                    fix.is_some_and(|fix| fix.runtime(runtime)),
                );
                self.set_runtime_override(runtime, carried);
            }
        }
    }

    /// True when nothing has been overridden, so the entry can be dropped.
    fn is_default(&self) -> bool {
        self.umu_id.is_empty()
            && self.proton.is_empty()
            && self.launch_options.is_empty()
            && self.language.is_empty()
            && self.override_exe.is_empty()
            && self.override_username.is_empty()
            && !self.offline
            && !self.skip_update_check
            && !self.smooth_motion
            && self.env.is_empty()
            && self.gamescope.is_default()
            && self.dlss.is_default()
            && self.fsr.is_default()
            && self.xess.is_default()
            && [
                self.use_umu,
                self.wayland,
                self.hdr,
                self.eos_overlay,
                self.cloud_saves,
                self.esync,
                self.fsync,
                self.ntsync,
                self.gamemode,
                self.mangohud,
                self.fake_epic_launcher,
                self.eac,
                self.battleye,
            ]
            .iter()
            .all(Option::is_none)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DownloadSettings {
    /// Ceiling for downloads in KiB/s, zero for none. legendary has no
    /// bandwidth setting, so Divine proxies its downloads to hold this; see
    /// src/relay.rs. One ceiling covers every download at once, which is
    /// the only reading that makes sense with several of them running.
    pub limit: u64,
    /// Name a new install's folder the way Discord expects; see src/discord.rs.
    pub discord_folders: bool,
}

impl Default for DownloadSettings {
    fn default() -> Self {
        Self {
            limit: 0,
            discord_folders: true,
        }
    }
}

impl DownloadSettings {
    pub fn limit_bytes(&self) -> u64 {
        self.limit.saturating_mul(1024)
    }
}

/// How a trailer on a game page sounds.
///
/// Silent to begin with, because a page that starts talking the moment it is
/// opened is a nasty surprise, and because the library is browsed a page at a
/// time. Whoever turns the sound up is only asked once.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TrailerSettings {
    pub muted: bool,
    /// Between 0 and 1, as GStreamer counts it.
    pub volume: f64,
}

impl Default for TrailerSettings {
    fn default() -> Self {
        Self {
            muted: true,
            volume: 1.0,
        }
    }
}

/// The icon in the system tray, and when the window goes there instead of
/// closing.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TraySettings {
    pub enabled: bool,
    /// Closing the window hides it, and Divine carries on in the tray.
    pub hide_on_close: bool,
    /// Starting a game hides the window until the game is over.
    pub hide_on_launch: bool,
}

impl Default for TraySettings {
    fn default() -> Self {
        Self {
            enabled: true,
            hide_on_close: false,
            hide_on_launch: false,
        }
    }
}

/// A proxy for everything Divine, legendary, umu and the games send; see
/// src/proxy.rs.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProxySettings {
    pub enabled: bool,
    pub kind: ProxyKind,
    pub host: String,
    pub port: u16,
    /// Empty for a proxy that asks nobody to sign in.
    pub username: String,
    pub password: String,
}

impl Default for ProxySettings {
    fn default() -> Self {
        // Most of the proxies people reach for are a client running on the
        // same machine.
        Self {
            enabled: false,
            kind: ProxyKind::Socks5,
            host: "127.0.0.1".into(),
            port: 1080,
            username: String::new(),
            password: String::new(),
        }
    }
}

impl ProxySettings {
    /// Switched on, and with somewhere to go.
    pub fn is_set(&self) -> bool {
        self.enabled && !self.host.trim().is_empty() && self.port != 0
    }
}

/// Written by hand so the password never lands in a log by way of `{:?}`.
impl fmt::Debug for ProxySettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProxySettings")
            .field("enabled", &self.enabled)
            .field("kind", &self.kind)
            .field("host", &self.host)
            .field("port", &self.port)
            .field("username", &self.username)
            .field("password", &"<hidden>")
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProxyKind {
    Http,
    Socks5,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub window: WindowState,
    pub runner: RunnerSettings,
    pub downloads: DownloadSettings,
    pub trailers: TrailerSettings,
    pub proxy: ProxySettings,
    pub tray: TraySettings,
    pub games: BTreeMap<String, GameSettings>,
}

impl Config {
    pub fn game(&self, app_name: &str) -> GameSettings {
        self.games.get(app_name).cloned().unwrap_or_default()
    }

    pub fn set_game(&mut self, app_name: &str, settings: GameSettings) {
        if settings.is_default() {
            self.games.remove(app_name);
        } else {
            self.games.insert(app_name.to_string(), settings);
        }
    }
}

/// What umu takes to mean "the latest GE-Proton, and keep it that way".
///
/// `GE-Latest` rather than `GE-Proton`: both fetch the newest release, but only
/// this one is updated by binary patch into a single directory (`umu_proton.py`
/// skips the patch path for anything that is not a `*-Latest` token). The other
/// downloads a fresh 1.5 GB build per release and leaves every old one on disk.
pub const LATEST_GE_PROTON: &str = "GE-Latest";

/// What the same thing used to be called here. A config written before the
/// change still works — umu understands both — but it would download whole
/// builds forever, and the Proton page would have nothing to select.
const LATEST_GE_PROTON_WAS: &str = "GE-Proton";

impl Default for General {
    fn default() -> Self {
        Self {
            legendary: "legendary".into(),
            umu: "umu-run".into(),
            install_dir: home().join("Games").join("Divine"),
            prefixes_dir: home().join("Games").join("Prefixes"),
            proton_dir: default_proton_dir(),
            shortcuts: true,
        }
    }
}

/// Divine's own tool directory by default: `~/.steam/root/compatibilitytools.d`
/// is often managed by the distro (on NixOS it holds read-only store symlinks),
/// so we stay out of it unless the user points us there.
pub fn default_proton_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| home().join(".local/share"))
        .join(APP_DIR)
        .join("compatibilitytools")
}

impl Default for RunnerSettings {
    fn default() -> Self {
        Self {
            use_umu: true,
            proton: LATEST_GE_PROTON.into(),
            gamemode: false,
            mangohud: false,
            esync: true,
            fsync: true,
            ntsync: true,
            wayland: false,
            hdr: false,
            eos_overlay: false,
            cloud_saves: true,
            override_username: String::new(),
            report_playtime: true,
            show_steam_proton: false,
        }
    }
}

impl Config {
    pub fn path() -> PathBuf {
        config_dir().join("config.toml")
    }

    /// Never fails: a missing or broken config falls back to defaults.
    pub fn load() -> Self {
        let cfg: Self = fs::read_to_string(Self::path())
            .ok()
            .and_then(|s| match toml::from_str(&s) {
                Ok(cfg) => Some(cfg),
                Err(e) => {
                    warn!("ignoring broken config.toml: {e:#}");
                    None
                }
            })
            .unwrap_or_default();
        cfg.upgraded(crate::known_fixes::for_game)
    }

    /// Brings a config written by an older Divine up to what this one reads.
    fn upgraded(mut self, fixes: impl Fn(&str) -> Option<Fix>) -> Self {
        if self.runner.proton == LATEST_GE_PROTON_WAS {
            self.runner.proton = LATEST_GE_PROTON.into();
        }
        for (app_name, settings) in self.games.iter_mut() {
            if settings.proton == LATEST_GE_PROTON_WAS {
                settings.proton = LATEST_GE_PROTON.into();
            }
            settings.carry_over_switches(fixes(app_name).as_ref());
        }
        self
    }

    pub fn save(&self) -> Result<()> {
        fs::create_dir_all(config_dir())?;
        let text = toml::to_string_pretty(self)?;
        // Readable by its owner alone, since it can hold the proxy's password.
        // The mode only applies to a file being created, so an older one is
        // narrowed down as well.
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(Self::path())
            .context("opening config.toml")?;
        file.set_permissions(fs::Permissions::from_mode(0o600))
            .context("restricting config.toml to its owner")?;
        file.write_all(text.as_bytes())
            .context("writing config.toml")
    }
}

/// Creates the directories Divine owns and seeds legendary's config.ini once.
pub fn ensure_dirs() -> Result<()> {
    fs::create_dir_all(config_dir())?;
    fs::create_dir_all(covers_dir())?;
    fs::create_dir_all(state_dir())?;
    let lgd = legendary_config_dir();
    fs::create_dir_all(&lgd)?;

    let ini = lgd.join("config.ini");
    if !ini.exists() {
        // Only the update nagging; everything else is passed per invocation so
        // the config file can never silently override what the UI shows.
        fs::write(
            &ini,
            "[Legendary]\ndisable_update_check = true\ndisable_update_notice = true\n",
        )
        .context("seeding legendary config.ini")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Settings that say nothing are not written down. Otherwise every game
    /// ever opened would leave an empty table behind in config.toml.
    #[test]
    fn a_game_with_nothing_to_say_is_not_kept() {
        let mut cfg = Config::default();
        cfg.set_game("Fowl", GameSettings::default());
        assert!(cfg.games.is_empty());

        cfg.set_game(
            "Fowl",
            GameSettings {
                launch_options: "-windowed".into(),
                ..GameSettings::default()
            },
        );
        assert_eq!(cfg.games.len(), 1);

        // And clearing the last override takes the entry away again.
        cfg.set_game("Fowl", GameSettings::default());
        assert!(cfg.games.is_empty());
    }

    #[test]
    fn an_unknown_game_reads_as_the_defaults() {
        let cfg = Config::default();
        let settings = cfg.game("never-seen");
        assert!(settings.proton.is_empty());
        // None, not false: "no opinion" has to stay distinguishable from "off",
        // or every game would silently override the global setting.
        assert_eq!(settings.use_umu, None);
        assert_eq!(settings.hdr, None);
    }

    /// The round trip config.toml actually makes on disk.
    #[test]
    fn settings_survive_being_written_and_read_back() {
        let mut cfg = Config::default();
        cfg.runner.proton = "/proton/GE-Proton10".into();
        cfg.downloads.limit = 2048;
        cfg.window = WindowState {
            width: 1280,
            height: 900,
            maximized: false,
            folded_fixes: ["Heather".to_string()].into_iter().collect(),
        };
        cfg.proxy = ProxySettings {
            enabled: true,
            kind: ProxyKind::Http,
            host: "proxy.lan".into(),
            port: 3128,
            username: "nedo".into(),
            password: "p@ss word".into(),
        };
        cfg.set_game(
            "Fowl",
            GameSettings {
                launch_options: "gamemoderun %command% -windowed".into(),
                hdr: Some(false),
                env: [("DXVK_HUD".to_string(), "fps".to_string())]
                    .into_iter()
                    .collect(),
                ..GameSettings::default()
            },
        );

        let text = toml::to_string(&cfg).expect("writing config.toml");
        let read: Config = toml::from_str(&text).expect("reading config.toml");

        assert_eq!(read.runner.proton, "/proton/GE-Proton10");
        assert_eq!(read.downloads.limit, 2048);
        assert_eq!((read.window.width, read.window.height), (1280, 900));
        assert!(read.window.folded_fixes.contains("Heather"));
        assert_eq!(read.proxy, cfg.proxy);
        let fowl = read.game("Fowl");
        assert_eq!(fowl.launch_options, "gamemoderun %command% -windowed");
        assert_eq!(fowl.hdr, Some(false));
        assert_eq!(fowl.env.get("DXVK_HUD").map(String::as_str), Some("fps"));
    }

    /// Game arguments written before the field took wrappers too. They are
    /// still a valid line, and are written back under the new name.
    #[test]
    fn arguments_from_before_launch_options_are_kept() {
        let cfg: Config = toml::from_str("[games.Fowl]\nargs = \"-dx11 -windowed\"\n")
            .expect("reading an old config.toml");
        assert_eq!(cfg.game("Fowl").launch_options, "-dx11 -windowed");

        let written = toml::to_string_pretty(&cfg).expect("writing it back");
        assert!(written.contains("launch_options = \"-dx11 -windowed\""));
        assert!(!written.contains("args ="));
    }

    /// gamescope settings live in a table of their own inside the game's, and
    /// one switched off with its values kept must come back with them.
    #[test]
    fn gamescope_settings_survive_the_round_trip() {
        let mut cfg = Config::default();
        let gamescope = Gamescope {
            enabled: false,
            game_width: 1280,
            game_height: 720,
            window: GamescopeWindow::Borderless,
            filter: Some(GamescopeFilter::Fsr),
            sharpness: Some(0),
            extra_args: "--adaptive-sync".into(),
            ..Gamescope::default()
        };
        cfg.set_game(
            "Fowl",
            GameSettings {
                env: [("DXVK_HUD".to_string(), "fps".to_string())]
                    .into_iter()
                    .collect(),
                gamescope: gamescope.clone(),
                ..GameSettings::default()
            },
        );
        let text = toml::to_string_pretty(&cfg).expect("writing config.toml");
        let read: Config = toml::from_str(&text).expect("reading config.toml");
        assert_eq!(read.game("Fowl").gamescope, gamescope);

        // Untouched, it writes nothing, and the game stays out of the file.
        cfg.set_game("Fowl", GameSettings::default());
        assert!(!toml::to_string_pretty(&cfg)
            .expect("writing config.toml")
            .contains("gamescope"));
    }

    #[test]
    fn the_proxy_password_never_shows_in_debug_output() {
        let mut cfg = Config::default();
        cfg.proxy.password = "hunter2".into();
        assert!(!format!("{cfg:?}").contains("hunter2"));
    }

    /// A config written by an older build knows nothing about settings added
    /// since, and must still load with the rest of it intact.
    #[test]
    fn a_config_missing_whole_sections_still_loads() {
        let cfg: Config = toml::from_str("[runner]\nproton = \"/proton/CachyOS\"\n")
            .expect("reading a partial config.toml");
        assert_eq!(cfg.runner.proton, "/proton/CachyOS");
        assert_eq!(cfg.downloads.limit, DownloadSettings::default().limit);
        assert!(cfg.games.is_empty());
        // A size nobody wrote down is the default one, never zero: a window
        // opened at 0 by 0 is a window nobody can get hold of.
        assert_eq!(cfg.window.width, WindowState::default().width);
        assert_eq!(cfg.window.height, WindowState::default().height);

        // Empty is the extreme of the same case.
        assert!(toml::from_str::<Config>("").is_ok());
    }

    /// Trimmed from a real config.toml written before the known fixes: GTA V
    /// with the wrapper and BattlEye switched on by hand, EAC left as it was.
    /// The fix here covers the wrapper and not BattlEye, to see both paths.
    #[test]
    fn switches_from_before_the_known_fixes_keep_what_was_chosen() {
        let gta = "8769e24080ea413b8ebca3f1b8c50951";
        let cfg = toml::from_str::<Config>(&format!(
            "[games.{gta}]\n\
             language = \"ru\"\n\
             use_fake_epic_exe = true\n\
             eac_runtime = false\n\
             battleye_runtime = true\n"
        ))
        .expect("reading an old config.toml")
        .upgraded(|app_name| {
            (app_name == gta).then(|| Fix {
                fake_epic_launcher: true,
                ..Fix::default()
            })
        });
        let fix = Fix {
            fake_epic_launcher: true,
            ..Fix::default()
        };
        let settings = cfg.game(gta);

        // On, and the fix agrees: the game follows the fix from here on.
        assert_eq!(settings.fake_epic_launcher, None);
        assert!(settings.fake_epic_launcher(Some(&fix)));
        // On, and the fix has nothing to say: kept as a choice.
        assert_eq!(settings.battleye, Some(true));
        // Off was only ever the starting point, so it is left to the fixes.
        assert_eq!(settings.eac, None);

        let written = toml::to_string_pretty(&cfg).expect("writing it back");
        assert!(written.contains("battleye = true"));
        assert!(!written.contains("use_fake_epic_exe"));
        assert!(!written.contains("eac_runtime"));
    }

    #[test]
    fn a_choice_in_the_game_settings_beats_a_known_fix() {
        let fix = Fix {
            fake_epic_launcher: true,
            battleye_runtime: true,
            ..Fix::default()
        };
        let untouched = GameSettings::default();
        assert!(untouched.fake_epic_launcher(Some(&fix)));
        assert!(untouched.runtime_enabled(Runtime::BattlEye, Some(&fix)));
        assert!(!untouched.runtime_enabled(Runtime::Eac, Some(&fix)));
        assert!(!untouched.fake_epic_launcher(None));

        let refused = GameSettings {
            fake_epic_launcher: Some(false),
            battleye: Some(false),
            ..GameSettings::default()
        };
        assert!(!refused.fake_epic_launcher(Some(&fix)));
        assert!(!refused.runtime_enabled(Runtime::BattlEye, Some(&fix)));
    }

    #[test]
    fn a_game_on_eac_for_linux_never_gets_the_old_runtime() {
        let fix = Fix {
            eac_linux_v2: true,
            ..Fix::default()
        };
        let forced = GameSettings {
            eac: Some(true),
            ..GameSettings::default()
        };
        assert!(!forced.runtime_enabled(Runtime::Eac, Some(&fix)));
        assert!(forced.runtime_enabled(Runtime::Eac, None));
    }

    #[test]
    fn the_download_limit_is_written_in_kib_and_used_in_bytes() {
        let limit_bytes = |limit| {
            DownloadSettings {
                limit,
                ..Default::default()
            }
            .limit_bytes()
        };
        assert_eq!(limit_bytes(0), 0);
        assert_eq!(limit_bytes(1024), 1024 * 1024);
        // Nonsense from a hand-edited file must not wrap around to a tiny limit.
        assert_eq!(limit_bytes(u64::MAX), u64::MAX);
    }
}
