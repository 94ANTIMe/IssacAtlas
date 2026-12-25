//! IsaacAtlas HUD Lua Mod 安装管理、存档进度单向同步与战绩文件采集桥接层。
//!
//! 隐私与安全红线：
//! - `sync_save_snapshot_to_mod` 仅写入通用游戏进度布尔值与中文目标名称，绝不写入任何 Steam ID、路径或个人标识；
//! - 安装与卸载仅操作 `<game_dir>/mods/isaac_atlas_hud/` 目录，严禁触碰玩家其他任何 Mod。

use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::analyzer::AnalysisReport;
use crate::log_radar::map_player_subtype_to_character_id;
use crate::model::{Catalog, MarkKind};
use crate::run_history::{
    format_unix_yyyy_mm_dd_hh_mm, merge_run_records, parse_lua_mod_save_payload, RunRecord,
};
use crate::save_parser::MarkCompletion;
use crate::steam_locator::{read_windows_reg_string, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

/// 本工具内置伴生 HUD Mod 的固定目录名。
pub const HUD_MOD_FOLDER_NAME: &str = "isaac_atlas_hud";

/// 同步到 Mod 目录内的只读 Lua 进度表文件名。
pub const HUD_SYNC_LUA_FILENAME: &str = "isaac_atlas_sync.lua";

/// 游戏目录及 HUD Mod 运行环境检测结果。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModEnvironmentStatus {
    pub game_dir: Option<PathBuf>,
    pub mods_dir: Option<PathBuf>,
    pub mod_installed: bool,
    pub mod_installed_version: Option<String>,
    #[serde(default)]
    pub bundled_mod_version: Option<String>,
    #[serde(default)]
    pub mod_update_available: bool,
    pub mcm_installed: bool,
    pub mods_enabled_in_options: Option<bool>,
    pub sync_file_path: Option<PathBuf>,
    pub last_sync_summary: String,
}

/// 解析 Steam `libraryfolders.vdf` 文本，提取全部 Steam 库目录路径。
pub fn parse_library_folders_vdf(content: &str) -> Vec<PathBuf> {
    let mut libs = Vec::new();
    let mut seen = HashSet::new();

    for line in content.lines() {
        let trimmed = line.trim();
        let tokens = extract_vdf_quoted_strings(trimmed);
        if tokens.len() >= 2 && tokens[0].eq_ignore_ascii_case("path") {
            let unescaped = tokens[1].replace("\\\\", "\\");
            let pb = PathBuf::from(&unescaped);
            let key = unescaped.to_ascii_lowercase();
            if !unescaped.is_empty() && seen.insert(key) {
                libs.push(pb);
            }
        }
    }
    libs
}

fn extract_vdf_quoted_strings(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            let mut buf = String::new();
            while let Some(ch) = chars.next() {
                if ch == '\\' {
                    if let Some(&next_ch) = chars.peek() {
                        if next_ch == '"' {
                            buf.push('"');
                            chars.next();
                            continue;
                        } else if next_ch == '\\' {
                            buf.push('\\');
                            buf.push('\\');
                            chars.next();
                            continue;
                        }
                    }
                    buf.push('\\');
                } else if ch == '"' {
                    break;
                } else {
                    buf.push(ch);
                }
            }
            out.push(buf);
        }
    }
    out
}

/// 在给定的 Steam 库目录列表中查找包含 `isaac-ng.exe` 的《以撒的结合：重生》游戏目录。
pub fn find_isaac_game_dir_in_libraries(libraries: &[PathBuf]) -> Option<PathBuf> {
    for lib in libraries {
        let candidates = [
            lib.join("steamapps")
                .join("common")
                .join("The Binding of Isaac Rebirth"),
            lib.join("common").join("The Binding of Isaac Rebirth"),
            lib.clone(),
        ];
        for cand in candidates {
            if cand.join("isaac-ng.exe").is_file() {
                return Some(cand);
            }
        }
    }
    None
}

static DETECTED_ISAAC_GAME_DIR: OnceLock<Option<PathBuf>> = OnceLock::new();

/// 自动探测本机《以撒的结合：重生》安装目录（进程内 `OnceLock` 缓存，避免重复扫盘）。
pub fn detect_isaac_game_dir() -> Option<PathBuf> {
    DETECTED_ISAAC_GAME_DIR
        .get_or_init(detect_isaac_game_dir_uncached)
        .clone()
}

/// 无缓存实时探测本机《以撒的结合：重生》安装目录（支持纯 Win32 FFI 注册表、C..G 常见盘符与 `libraryfolders.vdf`）。
pub fn detect_isaac_game_dir_uncached() -> Option<PathBuf> {
    let mut steam_roots: Vec<PathBuf> = Vec::new();
    let mut seen_roots: HashSet<String> = HashSet::new();

    let mut push_root = |p: PathBuf| {
        let key = p.to_string_lossy().to_ascii_lowercase();
        if !key.is_empty() && seen_roots.insert(key) {
            steam_roots.push(p);
        }
    };

    // 1. 纯 Win32 FFI 读取 Windows 注册表 SteamPath / InstallPath（零子进程、无 cmd 弹窗）
    for (hkey_root, subkey, reg_val) in [
        (HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath"),
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Valve\Steam",
            "InstallPath",
        ),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Valve\Steam", "InstallPath"),
    ] {
        if let Some(val) = read_windows_reg_string(hkey_root, subkey, reg_val) {
            let p = PathBuf::from(val.trim());
            if p.is_dir() {
                push_root(p);
            }
        }
    }

    // 2. 常见盘符 C..=G 下的 Steam 与 SteamLibrary 目录
    for drive in ['C', 'D', 'E', 'F', 'G'] {
        for rel in [
            r"Program Files (x86)\Steam",
            r"Program Files\Steam",
            r"Steam",
            r"SteamLibrary",
            r"Games\Steam",
            r"Games\SteamLibrary",
        ] {
            let p = PathBuf::from(format!(r"{drive}:\{rel}"));
            if p.is_dir() {
                push_root(p);
            }
        }
    }

    // 3. 展开所有 libraryfolders.vdf 中登记的库目录
    let mut all_libraries: Vec<PathBuf> = Vec::new();
    let mut seen_libs: HashSet<String> = HashSet::new();
    let mut push_lib = |p: PathBuf| {
        let key = p.to_string_lossy().to_ascii_lowercase();
        if !key.is_empty() && seen_libs.insert(key) {
            all_libraries.push(p);
        }
    };

    for root in &steam_roots {
        push_lib(root.clone());
        let vdf = root.join("steamapps").join("libraryfolders.vdf");
        if let Ok(content) = fs::read_to_string(&vdf) {
            for lib in parse_library_folders_vdf(&content) {
                push_lib(lib);
            }
        }
    }

    find_isaac_game_dir_in_libraries(&all_libraries)
}

/// 读取 `metadata.xml` 中的 `<version>` 版本号。
pub fn read_mod_metadata_version(mod_dir: &Path) -> Option<String> {
    let xml = fs::read_to_string(mod_dir.join("metadata.xml")).ok()?;
    let doc = roxmltree::Document::parse(&xml).ok()?;
    doc.descendants()
        .find(|n| n.has_tag_name("version"))
        .and_then(|n| n.text())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// 读取游戏 `options.ini` 中的 `EnableMods=` 开关状态。
pub fn read_enable_mods_option_from_docs(docs_dir: Option<&Path>) -> Option<bool> {
    let docs = docs_dir?;
    let my_games = docs.join("My Games");
    let candidates = [
        my_games
            .join("Binding of Isaac Repentance+")
            .join("options.ini"),
        my_games
            .join("Binding of Isaac Repentance")
            .join("options.ini"),
    ];
    for ini_path in candidates {
        if let Ok(text) = fs::read_to_string(&ini_path) {
            for line in text.lines() {
                let trimmed = line.trim();
                if let Some((k, v)) = trimmed.split_once('=') {
                    if k.trim().eq_ignore_ascii_case("EnableMods") {
                        return match v.trim() {
                            "1" | "true" | "True" => Some(true),
                            "0" | "false" | "False" => Some(false),
                            _ => None,
                        };
                    }
                }
            }
        }
    }
    None
}

/// 检查指定游戏目录下的 Mod 运行环境状态（便于测试和自定义游戏目录场景调用）。
pub fn inspect_mod_environment_for_game_dir(
    game_dir: Option<&Path>,
    bundled_mod_dir: Option<&Path>,
    docs_dir: Option<&Path>,
) -> ModEnvironmentStatus {
    let mods_enabled_in_options = read_enable_mods_option_from_docs(docs_dir);
    let bundled_mod_version = bundled_mod_dir.and_then(read_mod_metadata_version);
    let Some(gdir) = game_dir.filter(|p| p.is_dir()) else {
        return ModEnvironmentStatus {
            bundled_mod_version,
            mods_enabled_in_options,
            last_sync_summary: "未检测到《以撒的结合》游戏目录，请手动指定安装路径".to_string(),
            ..Default::default()
        };
    };

    let mods_dir = gdir.join("mods");
    let hud_dir = mods_dir.join(HUD_MOD_FOLDER_NAME);
    let mod_installed = hud_dir.join("main.lua").is_file();
    let mod_installed_version = if mod_installed {
        read_mod_metadata_version(&hud_dir)
    } else {
        None
    };

    let mod_update_available = mod_installed
        && bundled_mod_version.is_some()
        && mod_installed_version != bundled_mod_version;

    let mcm_installed = detect_mcm_in_mods_dir(&mods_dir);
    let sync_candidate = hud_dir.join(HUD_SYNC_LUA_FILENAME);
    let sync_file_path = if sync_candidate.is_file() {
        Some(sync_candidate)
    } else {
        None
    };

    let last_sync_summary = build_sync_summary(
        mod_installed,
        mod_installed_version.as_deref(),
        bundled_mod_version.as_deref(),
        sync_file_path.as_deref(),
    );

    ModEnvironmentStatus {
        game_dir: Some(gdir.to_path_buf()),
        mods_dir: Some(mods_dir),
        mod_installed,
        mod_installed_version,
        bundled_mod_version,
        mod_update_available,
        mcm_installed,
        mods_enabled_in_options,
        sync_file_path,
        last_sync_summary,
    }
}

/// 检查本机游戏目录及 HUD Mod 环境状态。
pub fn inspect_mod_environment(bundled_mod_dir: Option<&Path>) -> ModEnvironmentStatus {
    if std::env::var_os("ISAAC_ATLAS_TEST_HOME").is_some(){return ModEnvironmentStatus::default();}
    let game_dir = detect_isaac_game_dir();
    let docs_dir = dirs::document_dir();
    inspect_mod_environment_for_game_dir(
        game_dir.as_deref(),
        bundled_mod_dir,
        docs_dir.as_deref(),
    )
}

fn detect_mcm_in_mods_dir(mods_dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(mods_dir) else {
        return false;
    };
    for entry in entries.flatten() {
        if !entry.path().is_dir() {
            continue;
        }
        let lower = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if lower.starts_with("mod_config_menu")
            || lower.contains("mod config menu")
            || lower.contains("2494192799")
            || lower.contains("2681875787")
        {
            return true;
        }
    }
    false
}

fn build_sync_summary(
    mod_installed: bool,
    installed_ver: Option<&str>,
    bundled_ver: Option<&str>,
    sync_file: Option<&Path>,
) -> String {
    if !mod_installed {
        return "尚未安装 IsaacAtlas HUD Mod".to_string();
    }
    let ver_note = match (installed_ver, bundled_ver) {
        (Some(iv), Some(bv)) if iv != bv => format!("已安装 v{iv}（可更新至 v{bv}）"),
        (Some(iv), _) => format!("已安装 v{iv}"),
        (None, _) => "已安装 HUD Mod".to_string(),
    };
    let Some(sf) = sync_file else {
        return format!("{ver_note}，尚未同步存档快照");
    };
    if let Ok(content) = fs::read_to_string(sf) {
        for line in content.lines().take(12) {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("updated_at") {
                if let Some((_, val)) = rest.split_once('=') {
                    let ts = val.trim().trim_end_matches(',').trim_matches('"');
                    if !ts.is_empty() {
                        return format!("{ver_note} · 上次同步：{ts}");
                    }
                }
            }
        }
    }
    format!("{ver_note} · 已同步存档快照")
}

/// 将内置 HUD Mod（`metadata.xml`、`main.lua` 及附带字体/资源）安全安装或更新至 `<game_dir>/mods/isaac_atlas_hud/`。
///
/// 不会触碰任何其他 Mod，且保留已生成的 `isaac_atlas_sync.lua`。
pub fn install_or_update_hud_mod(
    bundled_mod_dir: &Path,
    game_dir: &Path,
) -> Result<PathBuf, String> {
    if !bundled_mod_dir.is_dir() {
        return Err(format!(
            "内置 HUD Mod 源目录不存在：{}",
            bundled_mod_dir.display()
        ));
    }
    if !bundled_mod_dir.join("main.lua").is_file()
        || !bundled_mod_dir.join("metadata.xml").is_file()
    {
        return Err(format!(
            "内置 HUD Mod 目录缺少 main.lua 或 metadata.xml：{}",
            bundled_mod_dir.display()
        ));
    }
    if !game_dir.is_dir() {
        return Err(format!("游戏目录不存在：{}", game_dir.display()));
    }

    let target_dir = game_dir.join("mods").join(HUD_MOD_FOLDER_NAME);
    fs::create_dir_all(&target_dir)
        .map_err(|e| format!("无法创建 Mod 目录 {}：{e}", target_dir.display()))?;

    copy_dir_recursive(bundled_mod_dir, &target_dir)?;
    Ok(target_dir)
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("无法创建目录 {}：{e}", dst.display()))?;
    let entries = fs::read_dir(src)
        .map_err(|e| format!("无法读取源目录 {}：{e}", src.display()))?;

    for entry in entries {
        let entry = entry.map_err(|e| format!("遍历目录失败：{e}"))?;
        let src_path = entry.path();
        let file_name = entry.file_name();
        // 严禁覆盖玩家目录中已同步生成的 isaac_atlas_sync.lua
        if file_name
            .to_string_lossy()
            .eq_ignore_ascii_case(HUD_SYNC_LUA_FILENAME)
        {
            continue;
        }
        let dst_path = dst.join(&file_name);
        if src_path.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else if src_path.is_file() {
            fs::copy(&src_path, &dst_path).map_err(|e| {
                format!(
                    "复制文件 {} -> {} 失败：{e}",
                    src_path.display(),
                    dst_path.display()
                )
            })?;
        }
    }
    Ok(())
}

/// 仅卸载 `<game_dir>/mods/isaac_atlas_hud/`，保留游戏 `data/isaac_atlas_hud/` 中的战绩数据与其他所有 Mod。
pub fn uninstall_hud_mod(game_dir: &Path) -> Result<(), String> {
    let target_dir = game_dir.join("mods").join(HUD_MOD_FOLDER_NAME);
    if target_dir.file_name().and_then(|s| s.to_str()) != Some(HUD_MOD_FOLDER_NAME) {
        return Err("安全校验失败：拒绝删除非 isac_atlas_hud 目录".to_string());
    }
    if target_dir.exists() {
        fs::remove_dir_all(&target_dir)
            .map_err(|e| format!("卸载 HUD Mod 目录失败 ({})：{e}", target_dir.display()))?;
    }
    Ok(())
}

/// 将任意 UTF-8 字符串安全转义为 Lua 双引号字面量内部内容。
pub fn escape_lua_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            c if c.is_control() => {
                // 其他控制字符转为十进制转义（Lua 5.3/5.4 兼容）
                let code = c as u32;
                out.push_str(&format!("\\{code:03}"));
            }
            c => out.push(c),
        }
    }
    out
}

/// 将存档通用进度快照同步写入 `<game_dir>/mods/isaac_atlas_hud/isaac_atlas_sync.lua`。
///
/// 隐私保证：仅写入通用道具收集布尔值、角色缺失困难标记中文名与置顶目标文案，
/// 严禁写入 Steam ID、本地文件路径、存档哈希或任何个人标识。
pub fn sync_save_snapshot_to_mod(
    game_dir: &Path,
    analysis: &AnalysisReport,
    catalog: &Catalog,
    pinned_goals: &[String],
) -> Result<PathBuf, String> {
    let mod_dir = game_dir.join("mods").join(HUD_MOD_FOLDER_NAME);
    fs::create_dir_all(&mod_dir)
        .map_err(|e| format!("无法创建 HUD Mod 目录 {}：{e}", mod_dir.display()))?;

    let sync_path = mod_dir.join(HUD_SYNC_LUA_FILENAME);
    let now_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let updated_at = format_unix_yyyy_mm_dd_hh_mm(now_unix);

    let lua_body = render_sync_lua_table(&updated_at, analysis, catalog, pinned_goals);

    let pid = std::process::id();
    let tmp_path = mod_dir.join(format!(".{HUD_SYNC_LUA_FILENAME}.tmp.{pid}"));
    {
        let mut f = fs::File::create(&tmp_path)
            .map_err(|e| format!("无法创建临时同步文件 {}：{e}", tmp_path.display()))?;
        f.write_all(lua_body.as_bytes())
            .map_err(|e| format!("写入同步文件失败：{e}"))?;
        let _ = f.sync_all();
    }

    if let Err(err) = fs::rename(&tmp_path, &sync_path) {
        if sync_path.exists() {
            let _ = fs::remove_file(&sync_path);
            fs::rename(&tmp_path, &sync_path).map_err(|e| {
                let _ = fs::remove_file(&tmp_path);
                format!("原子替换同步文件失败：{e}")
            })?;
        } else {
            let _ = fs::remove_file(&tmp_path);
            return Err(format!("替换同步文件失败：{err}"));
        }
    }

    Ok(sync_path)
}

/// 局内 HUD 缺失困难标记用的 2 字符紧凑灰机简称，防止半透明矩形卡片横向溢出。
fn mark_kind_hud_short_zh(mk: MarkKind) -> &'static str {
    match mk {
        MarkKind::MomsHeart => "妈心",
        MarkKind::Isaac => "以撒",
        MarkKind::Satan => "撒但",
        MarkKind::BossRush => "BR",
        MarkKind::BlueBaby => "蓝人",
        MarkKind::Lamb => "羔羊",
        MarkKind::MegaSatan => "超撒",
        MarkKind::Greedier => "贪婪",
        MarkKind::Hush => "死寂",
        MarkKind::Delirium => "百变",
        MarkKind::Mother => "母亲",
        MarkKind::Beast => "祸兽",
        MarkKind::AllHard => "全标",
    }
}

fn render_sync_lua_table(
    updated_at: &str,
    analysis: &AnalysisReport,
    catalog: &Catalog,
    pinned_goals: &[String],
) -> String {
    let mut out = String::with_capacity(8192);
    out.push_str(
        "-- IsaacAtlas 自动生成的存档进度快照（仅含通用图鉴/标记进度，不含任何账号或路径信息）\n",
    );
    out.push_str("return {\n");
    out.push_str("  schema_version = 1,\n");
    out.push_str(&format!(
        "  updated_at = \"{}\",\n",
        escape_lua_string(updated_at)
    ));

    // 已收集道具集合（按编号排序，输出稳定）
    let mut collected_ids: Vec<u32> = analysis
        .items
        .iter()
        .filter(|it| it.collected)
        .map(|it| it.id)
        .collect();
    collected_ids.sort_unstable();
    collected_ids.dedup();

    out.push_str("  collected = {\n");
    for chunk in collected_ids.chunks(8) {
        out.push_str("    ");
        for id in chunk {
            out.push_str(&format!("[{id}] = true, "));
        }
        out.push('\n');
    }
    out.push_str("  },\n");

    // 各角色剩余未拿的困难通关标记紧凑简称（按游戏原生 PlayerType 0..=40 索引，直接匹配 player:GetPlayerType()）
    out.push_str("  missing_marks = {\n");
    for ptype in 0..=40u32 {
        let Some(cid) = map_player_subtype_to_character_id(ptype) else {
            continue;
        };
        let missing: Vec<&str> = match analysis.characters.iter().find(|c| c.id == cid) {
            Some(ch) => MarkKind::ALL_POST_IT
                .iter()
                .filter(|mk| {
                    ch.marks.get(mk).copied().unwrap_or(MarkCompletion::NotBeaten)
                        != MarkCompletion::Hard
                })
                .map(|mk| mark_kind_hud_short_zh(*mk))
                .collect(),
            None => MarkKind::ALL_POST_IT
                .iter()
                .map(|mk| mark_kind_hud_short_zh(*mk))
                .collect(),
        };
        out.push_str(&format!("    [{ptype}] = {{ "));
        for (idx, label) in missing.iter().enumerate() {
            if idx > 0 {
                out.push_str(", ");
            }
            out.push('"');
            out.push_str(&escape_lua_string(label));
            out.push('"');
        }
        out.push_str(" },\n");
    }
    out.push_str("  },\n");

    // 道具编号 -> 灰机规范中文名映射（供局内“图鉴首亮”飘字显示准确中文道具名）
    let mut item_names: Vec<(u32, &str)> = catalog
        .items
        .iter()
        .filter(|it| !it.name_zh.trim().is_empty())
        .map(|it| (it.id, it.name_zh.as_str()))
        .collect();
    item_names.sort_unstable_by_key(|(id, _)| *id);
    out.push_str("  item_names = {\n");
    for (id, name_zh) in item_names {
        out.push_str(&format!(
            "    [{id}] = \"{}\",\n",
            escape_lua_string(name_zh)
        ));
    }
    out.push_str("  },\n");

    // 用户置顶的通用路线/目标提示
    out.push_str("  pinned = {\n");
    for goal in pinned_goals {
        let trimmed = goal.trim();
        if trimmed.is_empty() {
            continue;
        }
        out.push_str(&format!("    \"{}\",\n", escape_lua_string(trimmed)));
    }
    out.push_str("  },\n");
    out.push_str("}\n");
    out
}

/// 从指定目录列表中采集 `save1.dat` / `save2.dat` / `save3.dat` 战绩并去重合并。
pub fn collect_mod_saved_runs_from_dirs(
    data_dirs: &[PathBuf],
    catalog: &Catalog,
    analysis: Option<&AnalysisReport>,
) -> Vec<RunRecord> {
    let mut merged: Vec<RunRecord> = Vec::new();
    for dir in data_dirs {
        if !dir.is_dir() {
            continue;
        }
        for slot in 1..=3u8 {
            let dat_path = dir.join(format!("save{slot}.dat"));
            if !dat_path.is_file() {
                continue;
            }
            if let Ok(content) = fs::read_to_string(&dat_path) {
                if let Ok(parsed) = parse_lua_mod_save_payload(&content, catalog, analysis) {
                    merge_run_records(&mut merged, parsed);
                }
            }
        }
    }
    merged
}

/// 采集 `<game_dir>/data/isaac_atlas_hud/save{1..3}.dat` 及文档目录可能存在的战绩存档。
pub fn collect_mod_saved_runs(
    game_dir: &Path,
    catalog: &Catalog,
    analysis: Option<&AnalysisReport>,
) -> Vec<RunRecord> {
    let mut candidate_dirs = vec![game_dir.join("data").join(HUD_MOD_FOLDER_NAME)];

    if let Some(docs) = dirs::document_dir() {
        let my_games = docs.join("My Games");
        for game_folder in [
            "Binding of Isaac Repentance+",
            "Binding of Isaac Repentance",
        ] {
            let base = my_games.join(game_folder);
            candidate_dirs.push(base.join("data").join(HUD_MOD_FOLDER_NAME));
            candidate_dirs.push(base.join(HUD_MOD_FOLDER_NAME));
        }
    }

    collect_mod_saved_runs_from_dirs(&candidate_dirs, catalog, analysis)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analyzer::analyze_save;
    use crate::catalog_store::load_embedded_catalog;
    use crate::model::{GameVersion, SaveSource};
    use crate::save_parser::{
        build_synthetic_save, parse_save_bytes, ChecklistLayout, SyntheticSaveSpec,
    };

    #[test]
    fn escapes_lua_strings_safely() {
        assert_eq!(escape_lua_string(r#"a"b\c"#), r#"a\"b\\c"#);
        assert_eq!(escape_lua_string("第一行\n第二行\t\r"), r"第一行\n第二行\t\r");
        assert_eq!(escape_lua_string("中文\"引号\"与斜杠\\"), r#"中文\"引号\"与斜杠\\"#);
    }

    #[test]
    fn parses_steam_library_folders_vdf() {
        let vdf = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
	}
	"1"
	{
		"path"		"E:\\SteamLibrary"
	}
}
"#;
        let libs = parse_library_folders_vdf(vdf);
        assert_eq!(libs.len(), 2);
        assert_eq!(libs[0], PathBuf::from(r"C:\Program Files (x86)\Steam"));
        assert_eq!(libs[1], PathBuf::from(r"E:\SteamLibrary"));
    }

    #[test]
    fn syncs_save_snapshot_to_valid_lua_without_sensitive_info() {
        let tmp = tempfile::tempdir().unwrap();
        let game_dir = tmp.path().join("The Binding of Isaac Rebirth");
        fs::create_dir_all(&game_dir).unwrap();

        let catalog = load_embedded_catalog().unwrap();
        let mut spec = SyntheticSaveSpec::default();
        spec.collected_items = vec![1, 105, 562];
        let snap = parse_save_bytes(
            &build_synthetic_save(&spec),
            SaveSource::SteamCloudLocalCopy,
            &ChecklistLayout::default(),
        )
        .unwrap();
        let report = analyze_save(&snap, &catalog, GameVersion::RepentancePlus);

        let pinned = vec![
            "解锁 \"谷底石\" (Q4)".to_string(),
            "回溯线\\祸兽".to_string(),
        ];
        let sync_path =
            sync_save_snapshot_to_mod(&game_dir, &report, &catalog, &pinned).unwrap();
        assert!(sync_path.is_file());

        let lua = fs::read_to_string(&sync_path).unwrap();
        assert!(lua.contains("return {"));
        assert!(lua.contains("schema_version = 1,"));
        assert!(lua.contains("[1] = true"));
        assert!(lua.contains("[105] = true"));
        assert!(lua.contains("[562] = true"));
        assert!(lua.contains("missing_marks = {"));
        assert!(lua.contains("[0] = {"));
        assert!(lua.contains("[31] = {")); // 堕化游魂 PlayerType 31
        // 验证紧凑 2 字灰机简称，绝不输出超长全称
        for short in [
            "妈心", "以撒", "撒但", "BR", "蓝人", "羔羊", "超撒", "贪婪", "死寂", "百变", "母亲",
            "祸兽",
        ] {
            assert!(
                lua.contains(&format!("\"{short}\"")),
                "缺少紧凑标记简称: {short}"
            );
        }
        assert!(!lua.contains("妈妈的心脏 / 它还活着！"));
        assert!(lua.contains("item_names = {"));
        assert!(lua.contains("[105] = \""));
        assert!(lua.contains(r#"解锁 \"谷底石\" (Q4)"#));
        assert!(lua.contains(r"回溯线\\祸兽"));

        // 隐私断言：绝不包含存档 SHA-256、账号标识或任何本地路径信息
        assert!(!lua.contains(&report.save_sha256));
        assert!(!lua.contains("Steam 账号"));
        assert!(!lua.contains("userdata"));
        assert!(!lua.contains("persistentgamedata"));
    }

    #[test]
    fn installs_inspects_and_uninstalls_only_hud_mod_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let bundled = tmp.path().join("bundled_mod");
        fs::create_dir_all(bundled.join("resources").join("gfx").join("ui")).unwrap();
        fs::write(
            bundled.join("metadata.xml"),
            "<metadata><name>IsaacAtlas HUD</name><version>0.5.0</version></metadata>",
        )
        .unwrap();
        fs::write(bundled.join("main.lua"), "-- main lua v0.5.0").unwrap();
        fs::write(
            bundled
                .join("resources")
                .join("gfx")
                .join("ui")
                .join("atlas_box.anm2"),
            "<AnimatedActor/>",
        )
        .unwrap();
        fs::write(
            bundled
                .join("resources")
                .join("gfx")
                .join("ui")
                .join("atlas_pixel.png"),
            b"PNGDATA",
        )
        .unwrap();
        // 即使源目录误含同步文件，安装更新也绝不能覆盖目标目录的 isaac_atlas_sync.lua
        fs::write(bundled.join(HUD_SYNC_LUA_FILENAME), "return { stale = true }").unwrap();

        let game_dir = tmp.path().join("game");
        let existing_hud = game_dir.join("mods").join(HUD_MOD_FOLDER_NAME);
        let other_mod = game_dir.join("mods").join("external_item_descriptions_836319872");
        let mcm_mod = game_dir.join("mods").join("mod_config_menu_pure_2681875787");
        fs::create_dir_all(&existing_hud).unwrap();
        fs::create_dir_all(&other_mod).unwrap();
        fs::create_dir_all(&mcm_mod).unwrap();
        fs::write(
            existing_hud.join("metadata.xml"),
            "<metadata><name>IsaacAtlas HUD</name><version>0.4.0</version></metadata>",
        )
        .unwrap();
        fs::write(existing_hud.join("main.lua"), "-- old main lua").unwrap();
        fs::write(
            existing_hud.join(HUD_SYNC_LUA_FILENAME),
            "return { updated_at = \"2026-01-01 00:00\" }",
        )
        .unwrap();
        fs::write(other_mod.join("main.lua"), "-- other mod").unwrap();

        let docs_dir = tmp.path().join("docs");
        let rep_plus_docs = docs_dir.join("My Games").join("Binding of Isaac Repentance+");
        fs::create_dir_all(&rep_plus_docs).unwrap();
        fs::write(rep_plus_docs.join("options.ini"), "[Options]\nEnableMods=1\n").unwrap();

        // 更新前应检测到 mod_update_available = true
        let before =
            inspect_mod_environment_for_game_dir(Some(&game_dir), Some(&bundled), Some(&docs_dir));
        assert!(before.mod_installed);
        assert_eq!(before.mod_installed_version.as_deref(), Some("0.4.0"));
        assert_eq!(before.bundled_mod_version.as_deref(), Some("0.5.0"));
        assert!(before.mod_update_available);

        let installed_dir = install_or_update_hud_mod(&bundled, &game_dir).unwrap();
        assert!(installed_dir.join("main.lua").is_file());
        assert!(installed_dir
            .join("resources")
            .join("gfx")
            .join("ui")
            .join("atlas_box.anm2")
            .is_file());
        assert!(installed_dir
            .join("resources")
            .join("gfx")
            .join("ui")
            .join("atlas_pixel.png")
            .is_file());
        // 玩家同步快照文件必须保持原样
        assert_eq!(
            fs::read_to_string(installed_dir.join(HUD_SYNC_LUA_FILENAME)).unwrap(),
            "return { updated_at = \"2026-01-01 00:00\" }"
        );

        // 更新后版本一致，mod_update_available 应为 false
        let status =
            inspect_mod_environment_for_game_dir(Some(&game_dir), Some(&bundled), Some(&docs_dir));
        assert!(status.mod_installed);
        assert_eq!(status.mod_installed_version.as_deref(), Some("0.5.0"));
        assert_eq!(status.bundled_mod_version.as_deref(), Some("0.5.0"));
        assert!(!status.mod_update_available);
        assert!(status.mcm_installed);
        assert_eq!(status.mods_enabled_in_options, Some(true));

        uninstall_hud_mod(&game_dir).unwrap();
        assert!(!installed_dir.exists());
        // 其他 Mod 必须完好无损
        assert!(other_mod.join("main.lua").is_file());
        assert!(mcm_mod.exists());
    }

    #[test]
    fn collects_and_dedupes_mod_saved_runs_from_save_dats() {
        let tmp = tempfile::tempdir().unwrap();
        let data_dir = tmp.path().join("data").join(HUD_MOD_FOLDER_NAME);
        fs::create_dir_all(&data_dir).unwrap();

        let save1 = r#"{
            "version": 1,
            "runs": [
                {
                    "timestamp": 1735000100,
                    "seed": "AAAA 1111",
                    "player_type": 0,
                    "difficulty": 1,
                    "outcome": "victory",
                    "ending": "以撒",
                    "duration_secs": 1230,
                    "items": [105, 562]
                }
            ]
        }"#;
        let save2 = r#"{
            "version": 1,
            "runs": [
                {
                    "timestamp": 1735000100,
                    "seed": "AAAA 1111",
                    "player_type": 0,
                    "difficulty": 1,
                    "outcome": "victory",
                    "ending": "以撒",
                    "duration_secs": 1230,
                    "items": [105, 562]
                },
                {
                    "timestamp": 1735005000,
                    "seed": "BBBB 2222",
                    "player_type": 21,
                    "difficulty": 3,
                    "outcome": "defeat",
                    "killed_by_type": 406,
                    "killed_by_variant": 1,
                    "duration_secs": 980,
                    "items": [331]
                }
            ]
        }"#;
        fs::write(data_dir.join("save1.dat"), save1).unwrap();
        fs::write(data_dir.join("save2.dat"), save2).unwrap();

        let catalog = load_embedded_catalog().unwrap();
        let runs = collect_mod_saved_runs_from_dirs(&[data_dir], &catalog, None);
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].seed, "BBBB 2222");
        assert_eq!(runs[0].character_name_zh, "堕化以撒");
        assert_eq!(runs[0].difficulty_zh, "困难贪婪");
        assert_eq!(
            runs[0].outcome,
            crate::run_history::RunOutcome::Defeat {
                killed_by: "超级贪婪者".to_string()
            }
        );
        assert_eq!(runs[1].seed, "AAAA 1111");
    }
}
