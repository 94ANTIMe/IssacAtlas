//! 平台辅助：exe 旁路径定位、PowerShell 文件选择框与 update.ps1 调用。

use std::path::{Path, PathBuf};
use std::process::Command;

use isaac_atlas_core::{MarkKind, DEFAULT_GITHUB_RELEASE_API_URL};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// 返回当前可执行文件所在目录（便携版一切资源均以 exe 旁路径为基准）。
pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// 本机持久化图标缓存目录（用于向后兼容旧版用户缓存 `%LOCALAPPDATA%\IsaacAtlas\icons`）。
pub fn local_cache_icons_dir() -> PathBuf {
    dirs::data_local_dir()
        .map(|d| d.join("IsaacAtlas").join("icons"))
        .unwrap_or_else(|| exe_dir().join("icons"))
}

/// 主图标目录：优先返回随便携包内置的 `exe 旁 icons/`，缺失时兼容回退至本机 `%LOCALAPPDATA%\IsaacAtlas\icons`。
pub fn icons_dir() -> PathBuf {
    let portable = exe_dir().join("icons");
    if portable.join("1.png").is_file() || portable.join("1.webp").is_file() {
        return portable;
    }
    local_cache_icons_dir()
}

/// 在指定目录中查找 `<item_id>.png` 或 `<item_id>.webp`（优先 PNG）。
fn resolve_item_icon_in_dir(dir: &Path, item_id: u32) -> Option<PathBuf> {
    let png = dir.join(format!("{item_id}.png"));
    if png.is_file() {
        return Some(png);
    }
    let webp = dir.join(format!("{item_id}.webp"));
    if webp.is_file() {
        return Some(webp);
    }
    None
}

/// 逐文件双层查找道具图标：优先包内 `exe/icons/<id>.png`，缺失时回退 `%LOCALAPPDATA%\IsaacAtlas\icons/<id>.png`。
pub fn resolve_item_icon_png(item_id: u32) -> Option<PathBuf> {
    let portable = exe_dir().join("icons");
    resolve_item_icon_in_dir(&portable, item_id)
        .or_else(|| resolve_item_icon_in_dir(&local_cache_icons_dir(), item_id))
}

/// 统计当前可用（包内内置 + 本机缓存）道具图标数。
pub fn count_existing_icon_pngs(item_ids: &[u32]) -> usize {
    item_ids
        .iter()
        .filter(|id| resolve_item_icon_png(**id).is_some())
        .count()
}

/// 在指定目录中查找 `<stem>.png` 或 `<stem>.webp`（优先 PNG）。
fn resolve_named_icon_in_dir(dir: &Path, stem: &str) -> Option<PathBuf> {
    let png = dir.join(format!("{stem}.png"));
    if png.is_file() {
        return Some(png);
    }
    let webp = dir.join(format!("{stem}.webp"));
    if webp.is_file() {
        return Some(webp);
    }
    None
}

/// 将 `MarkKind` 映射为 `icons/bosses/<key>.png` 文件名主干。
pub fn mark_icon_key(mark: MarkKind) -> &'static str {
    match mark {
        MarkKind::MomsHeart => "moms_heart",
        MarkKind::Isaac => "isaac",
        MarkKind::Satan => "satan",
        MarkKind::BossRush => "boss_rush",
        MarkKind::BlueBaby => "blue_baby",
        MarkKind::Lamb => "lamb",
        MarkKind::MegaSatan => "mega_satan",
        MarkKind::Greedier => "greedier",
        MarkKind::Hush => "hush",
        MarkKind::Delirium => "delirium",
        MarkKind::Mother => "mother",
        MarkKind::Beast => "beast",
        MarkKind::AllHard => "delirium",
    }
}

/// 逐文件双层查找角色图标：`exe/icons/chars/<id>.png` -> 本机缓存。
pub fn char_icon_path(char_id: u32) -> Option<PathBuf> {
    let key = char_id.to_string();
    resolve_named_icon_in_dir(&exe_dir().join("icons").join("chars"), &key)
        .or_else(|| resolve_named_icon_in_dir(&local_cache_icons_dir().join("chars"), &key))
}

/// 逐文件双层查找首领图标：`exe/icons/bosses/<mark>.png` -> 本机缓存。
pub fn boss_icon_path(mark: MarkKind) -> Option<PathBuf> {
    let key = mark_icon_key(mark);
    resolve_named_icon_in_dir(&exe_dir().join("icons").join("bosses"), key)
        .or_else(|| resolve_named_icon_in_dir(&local_cache_icons_dir().join("bosses"), key))
}

/// 逐文件双层查找饰品图标：`exe/icons/trinkets/<id>.png` -> 本机缓存。
pub fn trinket_icon_path(trinket_id: u32) -> Option<PathBuf> {
    let key = trinket_id.to_string();
    resolve_named_icon_in_dir(&exe_dir().join("icons").join("trinkets"), &key)
        .or_else(|| resolve_named_icon_in_dir(&local_cache_icons_dir().join("trinkets"), &key))
}

/// 查找 exe 旁 `update.ps1` 脚本路径。
pub fn update_script_path() -> PathBuf {
    exe_dir().join("update.ps1")
}

/// 查找 exe 旁候选公开资料库文件路径（仅当存在时优先使用，否则由 core 加载内置库）。
pub fn external_catalog_candidate_paths() -> Vec<PathBuf> {
    let base = exe_dir();
    vec![
        base.join("data").join("synced_catalog.json"),
        base.join("data").join("offline_catalog.json"),
        base.join("catalog.json"),
    ]
}

/// 本机命令行启动参数若拖入 `.dat` 文件，则返回该路径。
pub fn cli_dropped_dat_path() -> Option<PathBuf> {
    let path = std::env::args_os().nth(1).map(PathBuf::from)?;
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("dat"))
        && path.is_file()
    {
        return Some(path.canonicalize().unwrap_or(path));
    }
    None
}

/// 使用 Windows PowerShell `OpenFileDialog` 选择朋友或本机的 `.dat` 存档文件。
pub fn pick_dat_file_via_powershell() -> Result<Option<PathBuf>, String> {
    #[cfg(not(windows))]
    {
        return Err("当前系统非 Windows，请直接将 .dat 文件拖入窗口。".into());
    }

    #[cfg(windows)]
    {
        let script = r#"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName System.Windows.Forms
$dlg = New-Object System.Windows.Forms.OpenFileDialog
$dlg.Title = '选择以撒存档文件 (.dat)'
$dlg.Filter = '以撒存档 (*.dat)|*.dat|所有文件 (*.*)|*.*'
$dlg.Multiselect = $false
if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
    [Console]::Out.Write($dlg.FileName)
}
"#;
        let mut cmd = Command::new("powershell.exe");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-STA",
            "-WindowStyle",
            "Hidden",
            "-Command",
            script,
        ]);
        cmd.creation_flags(CREATE_NO_WINDOW);

        let output = cmd
            .output()
            .map_err(|e| format!("无法启动 PowerShell 文件选择器：{e}"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "文件选择器异常退出。".into()
            } else {
                format!("文件选择器失败：{stderr}")
            });
        }

        let picked = String::from_utf8_lossy(&output.stdout)
            .trim()
            .trim_start_matches('\u{feff}')
            .to_string();
        if picked.is_empty() {
            Ok(None)
        } else {
            Ok(Some(PathBuf::from(picked)))
        }
    }
}

/// 调用 exe 旁 `update.ps1 <catalog|icons>` 的执行结果。
#[derive(Debug, Clone)]
pub struct UpdateScriptOutcome {
    pub action: String,
    pub success: bool,
    pub exit_code: Option<i32>,
    pub summary: String,
    pub log: String,
}

/// 在后台线程运行 exe 旁的 `update.ps1`，参数严格限定为 `"catalog"` 或 `"icons"`。
pub fn run_update_script(action: &str) -> UpdateScriptOutcome {
    let script_path = update_script_path();
    if action != "catalog" && action != "icons" {
        return UpdateScriptOutcome {
            action: action.to_string(),
            success: false,
            exit_code: None,
            summary: format!("无效的更新参数：{action}"),
            log: String::new(),
        };
    }
    if !script_path.is_file() {
        return UpdateScriptOutcome {
            action: action.to_string(),
            success: false,
            exit_code: None,
            summary: format!(
                "未找到 {}，请将 update.ps1 放置在可执行文件同级目录。",
                script_path.display()
            ),
            log: format!("期望路径：{}", script_path.display()),
        };
    }

    #[cfg(not(windows))]
    {
        return UpdateScriptOutcome {
            action: action.to_string(),
            success: false,
            exit_code: None,
            summary: "update.ps1 仅支持在 Windows 上运行。".into(),
            log: String::new(),
        };
    }

    #[cfg(windows)]
    {
        let mut cmd = Command::new("powershell.exe");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ]);
        cmd.arg(&script_path);
        cmd.arg(action);
        if action == "icons" {
            cmd.arg("-IconsOutDir");
            cmd.arg(icons_dir());
        }
        cmd.current_dir(exe_dir());
        cmd.creation_flags(CREATE_NO_WINDOW);

        match cmd.output() {
            Ok(out) => {
                let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                let mut log = String::new();
                if !stdout.is_empty() {
                    log.push_str(&stdout);
                }
                if !stderr.is_empty() {
                    if !log.is_empty() {
                        log.push_str("\n\n--- STDERR ---\n");
                    }
                    log.push_str(&stderr);
                }
                let success = out.status.success();
                let summary = match (success, action) {
                    (true, "catalog") => "资料库更新脚本执行完成，已尝试重新加载最新资料库。".into(),
                    (true, "icons") => "图标补全脚本执行完成，已刷新 exe 旁 icons/ 目录统计。".into(),
                    (false, "catalog") => "资料库更新失败，已继续保留上一版可用资料库。".into(),
                    _ => "图标补全脚本执行失败，缺图继续使用名称与编号占位。".into(),
                };
                UpdateScriptOutcome {
                    action: action.to_string(),
                    success,
                    exit_code: out.status.code(),
                    summary,
                    log: if log.is_empty() {
                        format!("脚本已结束（退出码：{:?}），无控制台输出。", out.status.code())
                    } else {
                        log
                    },
                }
            }
            Err(e) => UpdateScriptOutcome {
                action: action.to_string(),
                success: false,
                exit_code: None,
                summary: format!("无法启动 PowerShell 执行 update.ps1：{e}"),
                log: e.to_string(),
            },
        }
    }
}

/// 迷你伴侣置顶窗口标题（用于 Win32 `FindWindowW` 精确定位并切换 `HWND_TOPMOST`）。
pub const COMPANION_WINDOW_TITLE: &str = "IsaacAtlas · 迷你伴侣";

/// 本机存档自动备份目录：`%LOCALAPPDATA%\IsaacAtlas\backups`。
pub fn backups_dir() -> PathBuf {
    dirs::data_local_dir()
        .map(|d| d.join("IsaacAtlas").join("backups"))
        .unwrap_or_else(|| exe_dir().join("backups"))
}

/// 本机进度时间线记录文件：`%LOCALAPPDATA%\IsaacAtlas\history.json`。
pub fn history_file_path() -> PathBuf {
    dirs::data_local_dir()
        .map(|d| d.join("IsaacAtlas").join("history.json"))
        .unwrap_or_else(|| exe_dir().join("history.json"))
}

/// 本机热/冷更新暂存与回滚目录：`%LOCALAPPDATA%\IsaacAtlas\updates`。
pub fn updates_dir() -> PathBuf {
    dirs::data_local_dir()
        .map(|d| d.join("IsaacAtlas").join("updates"))
        .unwrap_or_else(|| exe_dir().join("updates"))
}

/// exe 旁热更新资料库默认落盘路径：`data/synced_catalog.json`。
pub fn synced_catalog_path() -> PathBuf {
    exe_dir().join("data").join("synced_catalog.json")
}

/// 通用 Windows 文件选择框（支持自定义标题与扩展名过滤，用于导入热更新 .json 或冷更新 .zip）。
pub fn pick_file_with_filter_via_powershell(
    title: &str,
    filter: &str,
) -> Result<Option<PathBuf>, String> {
    #[cfg(not(windows))]
    {
        let _ = (title, filter);
        return Err("当前系统非 Windows，不支持系统文件选择器。".into());
    }
    #[cfg(windows)]
    {
        let safe_title = title.replace('\'', "");
        let safe_filter = filter.replace('\'', "");
        let script = format!(
            r#"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName System.Windows.Forms
$dlg = New-Object System.Windows.Forms.OpenFileDialog
$dlg.Title = '{safe_title}'
$dlg.Filter = '{safe_filter}'
$dlg.Multiselect = $false
if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{
    [Console]::Out.Write($dlg.FileName)
}}
"#
        );
        let mut cmd = Command::new("powershell.exe");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-STA",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &script,
        ]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        let output = cmd
            .output()
            .map_err(|e| format!("无法启动文件选择器：{e}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "文件选择器异常退出。".into()
            } else {
                format!("文件选择器失败：{stderr}")
            });
        }
        let picked = String::from_utf8_lossy(&output.stdout)
            .trim()
            .trim_start_matches('\u{feff}')
            .to_string();
        if picked.is_empty() {
            Ok(None)
        } else {
            Ok(Some(PathBuf::from(picked)))
        }
    }
}

/// 调用 `update.ps1 app-check` 拉取内置 GitHub Releases 最新清单（无需用户手填链接）。
pub fn run_app_check_script(manifest_url: &str) -> Result<String, String> {
    let script = update_script_path();
    if !script.is_file() {
        return Err(format!("未找到 {}，无法检查软件更新。", script.display()));
    }
    let effective_url = if manifest_url.trim().is_empty() {
        DEFAULT_GITHUB_RELEASE_API_URL
    } else {
        manifest_url.trim()
    };
    #[cfg(not(windows))]
    {
        let _ = effective_url;
        return Err("软件更新检查脚本仅支持 Windows。".into());
    }
    #[cfg(windows)]
    {
        let mut cmd = Command::new("powershell.exe");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ]);
        cmd.arg(&script);
        cmd.arg("app-check");
        cmd.arg("-ManifestUrl");
        cmd.arg(effective_url);
        cmd.current_dir(exe_dir());
        cmd.creation_flags(CREATE_NO_WINDOW);
        let out = cmd
            .output()
            .map_err(|e| format!("启动更新检查失败：{e}"))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                format!("检查更新失败（退出码 {:?}）", out.status.code())
            } else {
                stderr
            });
        }
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    }
}

/// 启动独立的冷更新进程（复制 update.ps1 至 updates/runner_update.ps1 解除自身锁，等待主程序退出后校验替换并重启）。
pub fn launch_cold_update_apply(
    package_zip: &str,
    expected_sha256: Option<&str>,
    from_ver: &str,
    to_ver: &str,
) -> Result<(), String> {
    let src_script = update_script_path();
    if !src_script.is_file() {
        return Err(format!("未找到 {}，无法执行冷更新。", src_script.display()));
    }
    #[cfg(not(windows))]
    {
        let _ = (package_zip, expected_sha256, from_ver, to_ver);
        return Err("冷更新自替换仅支持 Windows。".into());
    }
    #[cfg(windows)]
    {
        let upd_dir = updates_dir();
        std::fs::create_dir_all(&upd_dir)
            .map_err(|e| format!("创建 updates 目录失败：{e}"))?;
        let runner = upd_dir.join("runner_update.ps1");
        std::fs::copy(&src_script, &runner)
            .map_err(|e| format!("准备外部更新脚本失败：{e}"))?;

        let cur_exe = std::env::current_exe()
            .unwrap_or_else(|_| exe_dir().join("isaac-atlas-desktop.exe"));
        let pid = std::process::id().to_string();

        let mut cmd = Command::new("powershell.exe");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-File",
        ]);
        cmd.arg(&runner);
        cmd.arg("app-apply");
        cmd.arg("-BaseDir");
        cmd.arg(exe_dir());
        cmd.arg("-PackageZip");
        cmd.arg(package_zip);
        if let Some(sha) = expected_sha256.map(str::trim).filter(|s| !s.is_empty()) {
            cmd.arg("-ExpectedSha256");
            cmd.arg(sha);
        }
        cmd.arg("-UpdatesDir");
        cmd.arg(&upd_dir);
        cmd.arg("-FromVersion");
        cmd.arg(from_ver);
        cmd.arg("-ToVersion");
        cmd.arg(to_ver);
        cmd.arg("-TargetPid");
        cmd.arg(&pid);
        cmd.arg("-RestartExe");
        cmd.arg(&cur_exe);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.spawn()
            .map_err(|e| format!("无法启动冷更新进程：{e}"))?;
        Ok(())
    }
}

/// 启动独立的冷回滚进程，将程序恢复至指定旧版回滚快照并重启。
pub fn launch_cold_update_rollback(
    rollback_dir: &Path,
    from_ver: &str,
    to_ver: &str,
) -> Result<(), String> {
    let src_script = update_script_path();
    if !src_script.is_file() {
        return Err(format!("未找到 {}，无法执行冷回滚。", src_script.display()));
    }
    #[cfg(not(windows))]
    {
        let _ = (rollback_dir, from_ver, to_ver);
        return Err("冷回滚仅支持 Windows。".into());
    }
    #[cfg(windows)]
    {
        let upd_dir = updates_dir();
        std::fs::create_dir_all(&upd_dir)
            .map_err(|e| format!("创建 updates 目录失败：{e}"))?;
        let runner = upd_dir.join("runner_update.ps1");
        std::fs::copy(&src_script, &runner)
            .map_err(|e| format!("准备外部回滚脚本失败：{e}"))?;

        let cur_exe = std::env::current_exe()
            .unwrap_or_else(|_| exe_dir().join("isaac-atlas-desktop.exe"));
        let pid = std::process::id().to_string();

        let mut cmd = Command::new("powershell.exe");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
            "-File",
        ]);
        cmd.arg(&runner);
        cmd.arg("app-rollback");
        cmd.arg("-BaseDir");
        cmd.arg(exe_dir());
        cmd.arg("-RollbackDir");
        cmd.arg(rollback_dir);
        cmd.arg("-UpdatesDir");
        cmd.arg(&upd_dir);
        cmd.arg("-FromVersion");
        cmd.arg(from_ver);
        cmd.arg("-ToVersion");
        cmd.arg(to_ver);
        cmd.arg("-TargetPid");
        cmd.arg(&pid);
        cmd.arg("-RestartExe");
        cmd.arg(&cur_exe);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd.spawn()
            .map_err(|e| format!("无法启动冷回滚进程：{e}"))?;
        Ok(())
    }
}

/// 检测《以撒的结合》主程序 `isaac-ng.exe` 是否正在运行（静默无弹窗）。
pub fn is_isaac_process_running() -> bool {
    #[cfg(not(windows))]
    {
        false
    }
    #[cfg(windows)]
    {
        let mut cmd = Command::new("tasklist.exe");
        cmd.args(["/FI", "IMAGENAME eq isaac-ng.exe", "/NH", "/FO", "CSV"]);
        cmd.creation_flags(CREATE_NO_WINDOW);
        match cmd.output() {
            Ok(out) => {
                let text = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
                text.contains("isaac-ng.exe")
            }
            Err(_) => false,
        }
    }
}

/// 使用 Windows PowerShell `SaveFileDialog` 选择另存为 `.dat` 的目标路径。
pub fn save_dat_file_via_powershell(default_name: &str) -> Result<Option<PathBuf>, String> {
    #[cfg(not(windows))]
    {
        let _ = default_name;
        return Err("当前系统非 Windows，暂不支持另存为对话框。".into());
    }

    #[cfg(windows)]
    {
        let safe_name = default_name.replace('\'', "");
        let script = format!(
            r#"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName System.Windows.Forms
$dlg = New-Object System.Windows.Forms.SaveFileDialog
$dlg.Title = '另存修改后的以撒存档 (.dat)'
$dlg.Filter = '以撒存档 (*.dat)|*.dat|所有文件 (*.*)|*.*'
$dlg.FileName = '{safe_name}'
$dlg.OverwritePrompt = $true
if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{
    [Console]::Out.Write($dlg.FileName)
}}
"#
        );
        let mut cmd = Command::new("powershell.exe");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-STA",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &script,
        ]);
        cmd.creation_flags(CREATE_NO_WINDOW);

        let output = cmd
            .output()
            .map_err(|e| format!("无法启动 PowerShell 保存对话框：{e}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "保存对话框异常退出。".into()
            } else {
                format!("保存对话框失败：{stderr}")
            });
        }
        let picked = String::from_utf8_lossy(&output.stdout)
            .trim()
            .trim_start_matches('\u{feff}')
            .to_string();
        if picked.is_empty() {
            Ok(None)
        } else {
            Ok(Some(PathBuf::from(picked)))
        }
    }
}

/// 通过 Win32 `FindWindowW` + `SetWindowPos` 将指定标题窗口设为置顶 / 取消置顶（零额外依赖）。
pub fn set_window_topmost_by_title(title: &str, topmost: bool) -> bool {
    #[cfg(not(windows))]
    {
        let _ = (title, topmost);
        false
    }
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn FindWindowW(lpClassName: *const u16, lpWindowName: *const u16) -> isize;
            fn SetWindowPos(
                hWnd: isize,
                hWndInsertAfter: isize,
                X: i32,
                Y: i32,
                cx: i32,
                cy: i32,
                uFlags: u32,
            ) -> i32;
        }
        const HWND_TOPMOST: isize = -1;
        const HWND_NOTOPMOST: isize = -2;
        const SWP_NOMOVE: u32 = 0x0002;
        const SWP_NOSIZE: u32 = 0x0001;
        const SWP_NOACTIVATE: u32 = 0x0010;

        let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
        unsafe {
            let hwnd = FindWindowW(std::ptr::null(), wide.as_ptr());
            if hwnd == 0 {
                return false;
            }
            let insert_after = if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
            SetWindowPos(
                hwnd,
                insert_after,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            ) != 0
        }
    }
}

/// 使用 Windows PowerShell `SaveFileDialog` 选择导出战绩卡 `.png` 的目标路径。
pub fn save_png_file_via_powershell(default_name: &str) -> Result<Option<PathBuf>, String> {
    #[cfg(not(windows))]
    {
        let _ = default_name;
        return Err("当前系统非 Windows，暂不支持另存为对话框。".into());
    }

    #[cfg(windows)]
    {
        let safe_name = default_name.replace('\'', "");
        let script = format!(
            r#"
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName System.Windows.Forms
$dlg = New-Object System.Windows.Forms.SaveFileDialog
$dlg.Title = '导出 IsaacAtlas 战绩进度卡 (.png)'
$dlg.Filter = 'PNG 图片 (*.png)|*.png|所有文件 (*.*)|*.*'
$dlg.FileName = '{safe_name}'
$dlg.OverwritePrompt = $true
if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {{
    [Console]::Out.Write($dlg.FileName)
}}
"#
        );
        let mut cmd = Command::new("powershell.exe");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-STA",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &script,
        ]);
        cmd.creation_flags(CREATE_NO_WINDOW);

        let output = cmd
            .output()
            .map_err(|e| format!("无法启动 PowerShell 保存对话框：{e}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "保存对话框异常退出。".into()
            } else {
                format!("保存对话框失败：{stderr}")
            });
        }
        let picked = String::from_utf8_lossy(&output.stdout)
            .trim()
            .trim_start_matches('\u{feff}')
            .to_string();
        if picked.is_empty() {
            Ok(None)
        } else {
            Ok(Some(PathBuf::from(picked)))
        }
    }
}

/// 打开指定路径或 URL（仅响应用户主动点击）。
pub fn open_external(target: &str) {
    #[cfg(windows)]
    {
        if !target.starts_with("https://") && !Path::new(target).is_dir() {return;}
        let mut cmd=Command::new("explorer.exe"); cmd.arg(target);
        cmd.creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = target;
    }
}
