//! Cross-platform login autostart management without `unsafe` FFI:
//! - Windows: `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` via `reg.exe` (`CREATE_NO_WINDOW`)
//! - Linux / Unix: XDG `$XDG_CONFIG_HOME/autostart/stroka.desktop`

use std::path::Path;

use crate::logger;

/// CLI flag passed when launched automatically at user login so Stroka starts silently in the tray.
pub const MINIMIZED_ARG: &str = "--minimized";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum AutostartState {
    Enabled,
    #[default]
    Disabled,
    Updating {
        previous_enabled: bool,
    },
}

impl AutostartState {
    const fn is_enabled(self) -> bool {
        match self {
            Self::Enabled => true,
            Self::Disabled => false,
            Self::Updating { previous_enabled } => previous_enabled,
        }
    }

    const fn is_pending(self) -> bool {
        matches!(self, Self::Updating { .. })
    }

    const fn from_bool(enabled: bool) -> Self {
        if enabled {
            Self::Enabled
        } else {
            Self::Disabled
        }
    }
}

/// Manages optimistic toggle state and generation guards against stale async autostart queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AutostartCoordinator {
    state: AutostartState,
    generation: u64,
}

impl AutostartCoordinator {
    /// Creates an idle coordinator defaulted to disabled until the startup check resolves.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            state: AutostartState::Disabled,
            generation: 0,
        }
    }

    /// Whether autostart is currently enabled (falling back to prior status while updating).
    #[must_use]
    pub const fn is_enabled(self) -> bool {
        self.state.is_enabled()
    }

    /// Whether an async autostart toggle operation is in flight.
    #[must_use]
    pub const fn is_pending(self) -> bool {
        self.state.is_pending()
    }

    /// Current monotonic generation token used to reject stale status query responses.
    #[must_use]
    pub const fn generation(self) -> u64 {
        self.generation
    }

    /// Applies an async status query response if its `generation` still matches.
    pub const fn on_status_loaded(&mut self, generation: u64, enabled: bool) -> bool {
        if generation == self.generation {
            self.state = AutostartState::from_bool(enabled);
            true
        } else {
            false
        }
    }

    /// Begins a user-requested toggle unless one is already in flight, returning the target state.
    pub const fn begin_toggle(&mut self) -> Option<bool> {
        if self.state.is_pending() {
            return None;
        }
        let previous_enabled = self.state.is_enabled();
        let target = !previous_enabled;
        self.state = AutostartState::Updating { previous_enabled };
        self.generation = self.generation.wrapping_add(1);
        Some(target)
    }

    /// Completes an in-flight toggle, updating cached state and logging the outcome.
    pub fn finish_toggle(&mut self, result: Result<bool, String>) {
        self.generation = self.generation.wrapping_add(1);
        match result {
            Ok(enabled) => {
                self.state = AutostartState::from_bool(enabled);
                logger::info(
                    "autostart",
                    if self.state.is_enabled() {
                        "Login autostart enabled"
                    } else {
                        "Login autostart disabled"
                    },
                );
            }
            Err(err) => {
                self.state = AutostartState::from_bool(self.state.is_enabled());
                logger::warn("autostart", &format!("Failed to update autostart: {err}"));
            }
        }
    }
}

async fn run_worker<T: Send + 'static>(
    thread_name: &str,
    work: impl FnOnce() -> T + Send + 'static,
    on_spawn_err: impl FnOnce(std::io::Error) -> T,
    on_drop: impl FnOnce() -> T,
) -> T {
    let (tx, rx) = iced::futures::channel::oneshot::channel();
    if let Err(err) = std::thread::Builder::new()
        .name(thread_name.to_owned())
        .spawn(move || {
            let _ = tx.send(work());
        })
    {
        return on_spawn_err(err);
    }
    rx.await.unwrap_or_else(|_| on_drop())
}

/// Checks autostart registration on a dedicated background thread so OS registry/disk I/O never stalls UI rendering.
pub async fn check_enabled_async() -> bool {
    run_worker(
        "stroka-autostart-check",
        is_enabled,
        |err| {
            logger::warn(
                "autostart",
                &format!("failed to spawn autostart check thread: {err}"),
            );
            false
        },
        || {
            logger::warn("autostart", "autostart check worker exited unexpectedly");
            false
        },
    )
    .await
}

/// Updates OS autostart registration on a dedicated background thread and returns the verified state.
pub async fn set_enabled_async(enable: bool) -> Result<bool, String> {
    run_worker(
        "stroka-autostart-set",
        move || set_enabled(enable).map(|()| is_enabled()),
        |err| Err(format!("failed to spawn autostart worker thread: {err}")),
        || Err("autostart worker exited unexpectedly".to_owned()),
    )
    .await
}

#[cfg(target_os = "windows")]
const WIN_RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(target_os = "windows")]
const WIN_STARTUP_APPROVED_KEY: &str =
    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
#[cfg(target_os = "windows")]
const WIN_VALUE_NAME: &str = "Stroka";
#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Returns `true` if process CLI arguments request silent background tray startup.
#[must_use]
pub fn should_start_minimized<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter()
        .skip(1)
        .any(|a| matches!(a.as_ref(), "--minimized" | "--hidden"))
}

/// Formats the Windows `Run` registry value with quoted executable path and `--minimized`.
#[must_use]
pub fn format_windows_run_value(exe: &Path) -> String {
    let cleaned = strip_verbatim_prefix(exe);
    format!("\"{}\" {MINIMIZED_ARG}", cleaned.display())
}

fn strip_verbatim_prefix(path: &Path) -> &Path {
    path.to_str()
        .and_then(|s| s.strip_prefix(r"\\?\"))
        .map_or(path, Path::new)
}

fn paths_match(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| -> String {
        let resolved = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let stripped = strip_verbatim_prefix(&resolved);
        let text = stripped.to_string_lossy();
        if cfg!(target_os = "windows") {
            text.to_ascii_lowercase()
        } else {
            text.into_owned()
        }
    };
    norm(a) == norm(b)
}

#[cfg(any(target_os = "windows", test))]
fn extract_reg_value_data<'a>(reg_stdout: &'a str, value_name: &str) -> Option<(&'a str, &'a str)> {
    for line in reg_stdout.lines() {
        let trimmed = line.trim();
        let Some(rest) = trimmed.strip_prefix(value_name) else {
            continue;
        };
        if !rest.starts_with(char::is_whitespace) {
            continue;
        }
        let after_name = rest.trim_start();
        let mut parts = after_name.splitn(2, char::is_whitespace);
        let val_type = parts.next()?.trim();
        let data = parts.next()?.trim();
        return Some((val_type, data));
    }
    None
}

#[cfg(any(target_os = "windows", test))]
fn parse_windows_run_exe(reg_stdout: &str) -> Option<std::path::PathBuf> {
    let (val_type, data) = extract_reg_value_data(reg_stdout, "Stroka")?;
    if !val_type.eq_ignore_ascii_case("REG_SZ") && !val_type.eq_ignore_ascii_case("REG_EXPAND_SZ") {
        return None;
    }
    let exe_str = if let Some(after_open_quote) = data.strip_prefix('"') {
        after_open_quote.split('"').next()?
    } else {
        data.split_whitespace().next()?
    };
    let exe_str = exe_str.trim();
    if exe_str.is_empty() {
        None
    } else {
        Some(std::path::PathBuf::from(exe_str))
    }
}

#[cfg(any(target_os = "windows", test))]
fn is_windows_startup_approved_disabled(reg_stdout: &str) -> bool {
    let Some((val_type, data)) = extract_reg_value_data(reg_stdout, "Stroka") else {
        return false;
    };
    if !val_type.eq_ignore_ascii_case("REG_BINARY") {
        return false;
    }
    let hex_prefix: String = data
        .chars()
        .filter(|c| !c.is_whitespace())
        .take(2)
        .collect();
    if hex_prefix.len() < 2 {
        return false;
    }
    u8::from_str_radix(&hex_prefix, 16).is_ok_and(|first_byte| (first_byte & 0x01) != 0)
}

/// Formats an XDG autostart `.desktop` entry launching `exe` silently in tray mode.
#[must_use]
pub fn format_linux_desktop_entry(exe: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nVersion=1.0\nName=Stroka\nComment=Phonetic Russian transliteration pad\nExec=\"{}\" {MINIMIZED_ARG}\nIcon=stroka\nTerminal=false\nCategories=Utility;\nX-GNOME-Autostart-enabled=true\n",
        exe.display()
    )
}

#[cfg(any(target_os = "windows", test))]
fn resolve_reg_exe_path(system_root: Option<&std::ffi::OsStr>) -> std::path::PathBuf {
    let root = system_root.filter(|v| !v.is_empty()).map_or_else(
        || std::path::PathBuf::from(r"C:\Windows"),
        std::path::PathBuf::from,
    );
    root.join("System32").join("reg.exe")
}

#[cfg(target_os = "windows")]
fn silent_reg_command() -> std::process::Command {
    use std::os::windows::process::CommandExt;

    let root = std::env::var_os("SystemRoot")
        .filter(|v| !v.is_empty())
        .or_else(|| std::env::var_os("WINDIR").filter(|v| !v.is_empty()));
    let mut cmd = std::process::Command::new(resolve_reg_exe_path(root.as_deref()));
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// Queries the OS autostart configuration to report whether Stroka is currently registered
/// for this executable and not disabled by the OS.
#[must_use]
pub fn is_enabled() -> bool {
    #[cfg(target_os = "windows")]
    {
        let out = match silent_reg_command()
            .args(["query", WIN_RUN_KEY, "/v", WIN_VALUE_NAME])
            .output()
        {
            Ok(out) => out,
            Err(err) => {
                logger::warn(
                    "autostart",
                    &format!("failed to query Windows Run registry key: {err}"),
                );
                return false;
            }
        };
        if !out.status.success() {
            return false;
        }
        let stdout = String::from_utf8_lossy(&out.stdout);
        let Some(registered_exe) = parse_windows_run_exe(&stdout) else {
            logger::debug(
                "autostart",
                "Windows Run entry present but could not parse executable path",
            );
            return false;
        };
        if !registered_exe.is_file() {
            logger::debug(
                "autostart",
                &format!(
                    "Ignoring stale Windows Run autostart entry (missing file: {})",
                    registered_exe.display()
                ),
            );
            return false;
        }
        let Ok(current_exe) = std::env::current_exe() else {
            return false;
        };
        if !paths_match(&registered_exe, &current_exe) {
            logger::debug(
                "autostart",
                &format!(
                    "Windows Run autostart points to a different executable: {}",
                    registered_exe.display()
                ),
            );
            return false;
        }
        if let Ok(approved_out) = silent_reg_command()
            .args(["query", WIN_STARTUP_APPROVED_KEY, "/v", WIN_VALUE_NAME])
            .output()
        {
            if approved_out.status.success() {
                let approved_stdout = String::from_utf8_lossy(&approved_out.stdout);
                if is_windows_startup_approved_disabled(&approved_stdout) {
                    logger::debug(
                        "autostart",
                        "Windows Run autostart entry is disabled in StartupApproved",
                    );
                    return false;
                }
            }
        }
        true
    }
    #[cfg(not(target_os = "windows"))]
    {
        let Some(path) = linux_desktop_path() else {
            return false;
        };
        let raw = match std::fs::read_to_string(&path) {
            Ok(raw) => raw,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return false,
            Err(err) => {
                logger::warn(
                    "autostart",
                    &format!("failed to read {}: {err}", path.display()),
                );
                return false;
            }
        };
        let Ok(current_exe) = std::env::current_exe() else {
            return is_desktop_entry_active(&raw);
        };
        let expected_exe =
            resolve_linux_autostart_exe(std::env::var_os("APPIMAGE").as_deref(), current_exe);
        is_desktop_entry_active_for(&raw, &expected_exe)
    }
}

/// Enables or disables automatic startup at user login.
///
/// # Errors
///
/// Returns a diagnostic string if resolving the executable path or updating the OS autostart entry fails.
pub fn set_enabled(enable: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        if enable {
            let exe = std::env::current_exe()
                .map_err(|err| format!("failed to locate stroka executable: {err}"))?;
            let command_value = format_windows_run_value(&exe);
            let output = silent_reg_command()
                .args([
                    "add",
                    WIN_RUN_KEY,
                    "/v",
                    WIN_VALUE_NAME,
                    "/t",
                    "REG_SZ",
                    "/d",
                    &command_value,
                    "/f",
                ])
                .output()
                .map_err(|err| format!("failed to run reg add: {err}"))?;
            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                return Err(format!("reg add failed: {}", stderr.trim()));
            }
            // Clear any prior Task Manager / Settings "Disabled" override so Windows actually runs it.
            let _ = silent_reg_command()
                .args([
                    "delete",
                    WIN_STARTUP_APPROVED_KEY,
                    "/v",
                    WIN_VALUE_NAME,
                    "/f",
                ])
                .output();
        } else {
            let exists = silent_reg_command()
                .args(["query", WIN_RUN_KEY, "/v", WIN_VALUE_NAME])
                .output()
                .is_ok_and(|out| out.status.success());
            if exists {
                let output = silent_reg_command()
                    .args(["delete", WIN_RUN_KEY, "/v", WIN_VALUE_NAME, "/f"])
                    .output()
                    .map_err(|err| format!("failed to run reg delete: {err}"))?;
                if !output.status.success() {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    return Err(format!("reg delete failed: {}", stderr.trim()));
                }
            }
        }
        Ok(())
    }

    #[cfg(not(target_os = "windows"))]
    {
        let path = linux_desktop_path()
            .ok_or_else(|| "could not resolve XDG autostart directory".to_owned())?;
        if enable {
            let current_exe = std::env::current_exe()
                .map_err(|err| format!("failed to locate stroka executable: {err}"))?;
            let exe =
                resolve_linux_autostart_exe(std::env::var_os("APPIMAGE").as_deref(), current_exe);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|err| format!("failed to create autostart dir: {err}"))?;
            }
            std::fs::write(&path, format_linux_desktop_entry(&exe))
                .map_err(|err| format!("failed to write {}: {err}", path.display()))?;
        } else if path.exists() {
            std::fs::remove_file(&path)
                .map_err(|err| format!("failed to remove {}: {err}", path.display()))?;
        }
        Ok(())
    }
}

#[cfg(any(not(target_os = "windows"), test))]
fn resolve_linux_autostart_exe(
    appimage_env: Option<&std::ffi::OsStr>,
    current_exe: std::path::PathBuf,
) -> std::path::PathBuf {
    appimage_env
        .filter(|v| !v.is_empty())
        .map_or(current_exe, std::path::PathBuf::from)
}

#[cfg(any(not(target_os = "windows"), test))]
fn parse_linux_desktop_exec(raw: &str) -> Option<std::path::PathBuf> {
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(cmd) = trimmed.strip_prefix("Exec=") {
            let cmd = cmd.trim();
            let exe_str = if let Some(after_quote) = cmd.strip_prefix('"') {
                after_quote.split('"').next()?
            } else {
                cmd.split_whitespace().next()?
            };
            if !exe_str.is_empty() {
                return Some(std::path::PathBuf::from(exe_str));
            }
        }
    }
    None
}

#[cfg(any(not(target_os = "windows"), test))]
fn is_desktop_entry_active(raw: &str) -> bool {
    let mut disabled = false;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("Hidden=true")
            || trimmed.eq_ignore_ascii_case("X-GNOME-Autostart-enabled=false")
        {
            disabled = true;
        }
    }
    !disabled && parse_linux_desktop_exec(raw).is_some()
}

#[cfg(any(not(target_os = "windows"), test))]
fn is_desktop_entry_active_for(raw: &str, expected_exe: &Path) -> bool {
    if !is_desktop_entry_active(raw) {
        return false;
    }
    let Some(exec_exe) = parse_linux_desktop_exec(raw) else {
        return false;
    };
    exec_exe.is_file() && paths_match(&exec_exe, expected_exe)
}

#[cfg(not(target_os = "windows"))]
fn linux_desktop_path() -> Option<std::path::PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.trim().is_empty() {
            return Some(
                std::path::PathBuf::from(xdg)
                    .join("autostart")
                    .join("stroka.desktop"),
            );
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.trim().is_empty() {
            return Some(
                std::path::PathBuf::from(home)
                    .join(".config")
                    .join("autostart")
                    .join("stroka.desktop"),
            );
        }
    }
    directories::BaseDirs::new().map(|d| d.config_dir().join("autostart").join("stroka.desktop"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_minimized_cli_flags() {
        assert!(!should_start_minimized(["stroka.exe"]));
        assert!(should_start_minimized(["stroka.exe", "--minimized"]));
        assert!(should_start_minimized(["stroka", "--hidden"]));
        assert!(!should_start_minimized(["stroka", "--other"]));
    }

    #[test]
    fn formats_windows_and_linux_autostart_entries() {
        let win_exe = Path::new(r"C:\Program Files\Stroka\stroka.exe");
        assert_eq!(
            format_windows_run_value(win_exe),
            r#""C:\Program Files\Stroka\stroka.exe" --minimized"#
        );

        let linux_exe = Path::new("/usr/local/bin/stroka");
        let desktop = format_linux_desktop_entry(linux_exe);
        assert!(desktop.contains("Exec=\"/usr/local/bin/stroka\" --minimized"));
        assert!(is_desktop_entry_active(&desktop));
        assert!(!is_desktop_entry_active(
            "[Desktop Entry]\nExec=stroka\nHidden=true\n"
        ));
    }

    #[test]
    fn resolves_system_reg_exe_from_system_root_with_fallback() {
        assert_eq!(
            resolve_reg_exe_path(Some(std::ffi::OsStr::new(r"D:\Windows"))),
            Path::new(r"D:\Windows").join("System32").join("reg.exe")
        );
        assert_eq!(
            resolve_reg_exe_path(Some(std::ffi::OsStr::new(""))),
            Path::new(r"C:\Windows").join("System32").join("reg.exe")
        );
        assert_eq!(
            resolve_reg_exe_path(None),
            Path::new(r"C:\Windows").join("System32").join("reg.exe")
        );
    }

    #[test]
    fn prefers_appimage_env_path_for_linux_autostart() {
        let mount_exe = std::path::PathBuf::from("/tmp/.mount_Stroka123/usr/bin/stroka");
        assert_eq!(
            resolve_linux_autostart_exe(
                Some(std::ffi::OsStr::new("/home/user/Apps/Stroka.AppImage")),
                mount_exe.clone()
            ),
            Path::new("/home/user/Apps/Stroka.AppImage")
        );
        assert_eq!(
            resolve_linux_autostart_exe(Some(std::ffi::OsStr::new("")), mount_exe.clone()),
            mount_exe
        );
        assert_eq!(
            resolve_linux_autostart_exe(None, mount_exe.clone()),
            mount_exe
        );
    }

    #[test]
    fn coordinator_guards_double_toggles_and_stale_generations() {
        let mut coord = AutostartCoordinator::new();
        assert!(!coord.is_enabled());
        assert!(!coord.is_pending());

        assert_eq!(coord.begin_toggle(), Some(true));
        let pending_gen = coord.generation();
        assert!(coord.is_pending());
        assert_eq!(coord.begin_toggle(), None);
        assert_eq!(coord.generation(), pending_gen);

        assert!(!coord.on_status_loaded(0, true));
        assert!(!coord.is_enabled());
        assert!(coord.on_status_loaded(pending_gen, true));
        assert!(coord.is_enabled());
        assert!(!coord.is_pending());

        coord.finish_toggle(Ok(false));
        assert!(!coord.is_pending());
        assert!(!coord.is_enabled());
    }

    #[test]
    fn parses_windows_run_entry_and_startup_approved_state() {
        let sample = "\r\nHKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Run\r\n    Stroka    REG_SZ    \"C:\\Users\\Levi\\Desktop\\Stroka.exe\" --minimized\r\n\r\n";
        assert_eq!(
            parse_windows_run_exe(sample).as_deref(),
            Some(Path::new(r"C:\Users\Levi\Desktop\Stroka.exe"))
        );

        let unquoted = "    Stroka    REG_EXPAND_SZ    C:\\Stroka\\stroka.exe --minimized\n";
        assert_eq!(
            parse_windows_run_exe(unquoted).as_deref(),
            Some(Path::new(r"C:\Stroka\stroka.exe"))
        );
        assert_eq!(
            parse_windows_run_exe("    Other    REG_SZ    foo.exe"),
            None
        );

        let disabled = "    Stroka    REG_BINARY    030000005AD903F457F5DC01\n";
        let enabled_02 = "    Stroka    REG_BINARY    020000000000000000000000\n";
        let enabled_06 = "    Stroka    REG_BINARY    060000000000000000000000\n";
        assert!(is_windows_startup_approved_disabled(disabled));
        assert!(!is_windows_startup_approved_disabled(enabled_02));
        assert!(!is_windows_startup_approved_disabled(enabled_06));
        assert!(!is_windows_startup_approved_disabled(""));
    }

    #[test]
    fn matches_paths_across_verbatim_prefix_and_validates_linux_exec_target() {
        assert!(paths_match(
            Path::new(r"\\?\E:\projects\repos\stroka\Cargo.toml"),
            Path::new(r"E:\projects\repos\stroka\Cargo.toml"),
        ));
        if cfg!(target_os = "windows") {
            assert!(paths_match(
                Path::new(r"e:\projects\repos\stroka\Cargo.toml"),
                Path::new(r"E:\PROJECTS\REPOS\STROKA\Cargo.toml"),
            ));
        }

        let self_exe = std::env::current_exe().ok();
        if let Some(exe) = self_exe {
            let entry = format_linux_desktop_entry(&exe);
            assert!(is_desktop_entry_active_for(&entry, &exe));
            assert!(!is_desktop_entry_active_for(
                &entry,
                Path::new("/nonexistent/stroka")
            ));
        }
    }
}
