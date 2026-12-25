//! 平台辅助：exe 旁路径定位、零子进程 Win32 进程检测、一次性目录扫描图标缓存、PowerShell 文件选择框与 update.ps1 调用。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use gpui_kit::{Image, ImageFormat};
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
    app_data_root()
        .map(|d| d.join("IsaacAtlas").join("icons"))
        .unwrap_or_else(|| exe_dir().join("icons"))
}

/// 定位随包内置的 `isaac_atlas_hud` Lua Mod 源目录：
/// 优先 `<exe_dir>/mods/isaac_atlas_hud`（便携 ZIP 发布包），
/// 其次回退至开发工作区路径（`exe_dir` 祖先目录及 `CARGO_MANIFEST_DIR/../../mods/isaac_atlas_hud`）。
pub fn bundled_mod_source_dir() -> Option<PathBuf> {
    let mut candidates = Vec::new();
    let exe = exe_dir();
    candidates.push(exe.join("mods").join("isaac_atlas_hud"));
    for ancestor in exe.ancestors().skip(1).take(4) {
        candidates.push(ancestor.join("mods").join("isaac_atlas_hud"));
    }
    let manifest_workspace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("mods")
        .join("isaac_atlas_hud");
    candidates.push(manifest_workspace);

    if let Some(found) = candidates.iter().find(|p| p.join("main.lua").is_file()) {
        return Some(found.canonicalize().unwrap_or_else(|_| found.clone()));
    }
    candidates
        .into_iter()
        .find(|p| p.is_dir())
        .map(|p| p.canonicalize().unwrap_or(p))
}

/// 主图标目录：优先返回随便携包内置的 `exe 旁 icons/`，缺失时兼容回退至本机 `%LOCALAPPDATA%\IsaacAtlas\icons`。
pub fn icons_dir() -> PathBuf {
    let portable = exe_dir().join("icons");
    if portable.join("1.png").is_file() || portable.join("1.webp").is_file() {
        return portable;
    }
    local_cache_icons_dir()
}

/// 一次性 `read_dir()` 扫描构建的全量图标索引（毫秒级，避免启动/刷新时产生数千次 `is_file()` 系统调用）。
#[derive(Debug, Clone, Default)]
pub struct IconCache {
    pub items: HashMap<u32, PathBuf>,
    pub chars: HashMap<u32, PathBuf>,
    pub bosses: HashMap<MarkKind, PathBuf>,
    pub trinkets: HashMap<u32, PathBuf>,
    pub unlockables: HashMap<String, PathBuf>,
    pub themes: HashMap<String, PathBuf>,
}

impl IconCache {
    /// 复用已扫描的图标索引统计指定道具列表中已存在的图标数量（零磁盘 I/O）。
    pub fn count_existing_items(&self, item_ids: &[u32]) -> usize {
        item_ids
            .iter()
            .filter(|id| self.items.contains_key(id))
            .count()
    }
}

/// 将单张 PNG / WebP / JPEG 文件读入内存为 `Arc<Image>`（供首帧零闪烁预加载缓存与主题纹理复用）。
pub fn load_image_from_path(path: &Path) -> Option<Arc<Image>> {
    let ext = path.extension()?.to_str()?;
    let format = if ext.eq_ignore_ascii_case("png") {
        ImageFormat::Png
    } else if ext.eq_ignore_ascii_case("webp") {
        ImageFormat::Webp
    } else if ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("jpeg") {
        ImageFormat::Jpeg
    } else {
        return None;
    };
    let bytes = std::fs::read(path).ok()?;
    if bytes.is_empty() {
        return None;
    }
    Some(Arc::new(Image::from_bytes(format, bytes)))
}

/// 全量预加载进内存的 `Arc<Image>` 图标库（约 1050 张小图仅占 ~2.3 MB 内存）。
///
/// 传给 `img(arc_img)` 后首帧即可同步上屏，彻底消除空白占位闪烁与 24–96× 异步 `cx.notify()` 重绘风暴。
#[derive(Clone, Default)]
pub struct DecodedIconBank {
    pub items: HashMap<u32, Arc<Image>>,
    pub chars: HashMap<u32, Arc<Image>>,
    pub bosses: HashMap<MarkKind, Arc<Image>>,
    pub trinkets: HashMap<u32, Arc<Image>>,
    pub unlockables: HashMap<String, Arc<Image>>,
}

impl std::fmt::Debug for DecodedIconBank {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DecodedIconBank")
            .field("items", &self.items.len())
            .field("chars", &self.chars.len())
            .field("bosses", &self.bosses.len())
            .field("trinkets", &self.trinkets.len())
            .field("unlockables", &self.unlockables.len())
            .finish()
    }
}

impl DecodedIconBank {
    /// 一次性将 `IconCache` 索引到的全部图标字节读入内存为 `Arc<Image>`（适合在后台线程启动预热）。
    pub fn load_from_icon_cache(cache: &IconCache) -> Self {
        let mut items = HashMap::with_capacity(cache.items.len());
        for (&id, path) in &cache.items {
            if let Some(image) = load_image_from_path(path) {
                items.insert(id, image);
            }
        }

        let mut chars = HashMap::with_capacity(cache.chars.len());
        for (&id, path) in &cache.chars {
            if let Some(image) = load_image_from_path(path) {
                chars.insert(id, image);
            }
        }

        let mut bosses = HashMap::with_capacity(cache.bosses.len());
        for (&mark, path) in &cache.bosses {
            if let Some(image) = load_image_from_path(path) {
                bosses.insert(mark, image);
            }
        }

        let mut trinkets = HashMap::with_capacity(cache.trinkets.len());
        for (&id, path) in &cache.trinkets {
            if let Some(image) = load_image_from_path(path) {
                trinkets.insert(id, image);
            }
        }

        let mut unlockables = HashMap::with_capacity(cache.unlockables.len());
        for (key, path) in &cache.unlockables {
            if let Some(image) = load_image_from_path(path) {
                unlockables.insert(key.clone(), image);
            }
        }

        Self {
            items,
            chars,
            bosses,
            trinkets,
            unlockables,
        }
    }

    #[allow(dead_code)]
    pub fn item(&self, id: u32) -> Option<Arc<Image>> {
        self.items.get(&id).cloned()
    }

    #[allow(dead_code)]
    pub fn char_icon(&self, id: u32) -> Option<Arc<Image>> {
        self.chars.get(&id).cloned()
    }

    #[allow(dead_code)]
    pub fn boss(&self, mark: MarkKind) -> Option<Arc<Image>> {
        self.bosses.get(&mark).cloned()
    }

    #[allow(dead_code)]
    pub fn trinket(&self, id: u32) -> Option<Arc<Image>> {
        self.trinkets.get(&id).cloned()
    }

    #[allow(dead_code)]
    pub fn unlockable(&self, key: &str) -> Option<Arc<Image>> {
        self.unlockables
            .get(key)
            .or_else(|| self.unlockables.get(&key.to_ascii_lowercase()))
            .cloned()
    }

    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
            && self.chars.is_empty()
            && self.bosses.is_empty()
            && self.trinkets.is_empty()
            && self.unlockables.is_empty()
    }

    #[allow(dead_code)]
    pub fn total_loaded(&self) -> usize {
        self.items.len()
            + self.chars.len()
            + self.bosses.len()
            + self.trinkets.len()
            + self.unlockables.len()
    }
}

/// 将指定目录内所有 `<stem>.png` / `<stem>.webp` 一次性扫描为 stem -> PathBuf（同目录内 `.png` 严格优先于 `.webp`）。
fn scan_icon_dir_once(dir: &Path) -> HashMap<String, PathBuf> {
    let mut map: HashMap<String, PathBuf> = HashMap::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return map;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
            continue;
        };
        let is_png = ext.eq_ignore_ascii_case("png");
        let is_webp = !is_png && ext.eq_ignore_ascii_case("webp");
        if !is_png && !is_webp {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let key = stem.to_ascii_lowercase();
        if is_png {
            map.insert(key, path);
        } else {
            map.entry(key).or_insert(path);
        }
    }
    map
}

/// 将主题材质目录内 `<stem>.png` / `<stem>.webp` / `<stem>.jpg` 扫描为 stem -> PathBuf（优先级：PNG > WebP > JPEG）。
fn scan_theme_dir_once(dir: &Path) -> HashMap<String, PathBuf> {
    let mut ranked: HashMap<String, (u8, PathBuf)> = HashMap::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return HashMap::new();
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
            continue;
        };
        let rank = if ext.eq_ignore_ascii_case("png") {
            3u8
        } else if ext.eq_ignore_ascii_case("webp") {
            2u8
        } else if ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("jpeg") {
            1u8
        } else {
            continue;
        };
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let key = stem.to_ascii_lowercase();
        match ranked.get(&key) {
            Some((existing_rank, _)) if *existing_rank >= rank => {}
            _ => {
                ranked.insert(key, (rank, path));
            }
        }
    }
    ranked.into_iter().map(|(k, (_, p))| (k, p)).collect()
}

fn merge_numeric_icon_dir(target: &mut HashMap<u32, PathBuf>, dir: &Path) {
    for (stem, path) in scan_icon_dir_once(dir) {
        if let Ok(id) = stem.parse::<u32>() {
            target.entry(id).or_insert(path);
        }
    }
}

fn merge_named_icon_dir(target: &mut HashMap<String, PathBuf>, dir: &Path) {
    for (stem, path) in scan_icon_dir_once(dir) {
        target.entry(stem).or_insert(path);
    }
}

fn merge_theme_dir(target: &mut HashMap<String, PathBuf>, dir: &Path) {
    for (stem, path) in scan_theme_dir_once(dir) {
        target.entry(stem).or_insert(path);
    }
}

/// 按优先级合并多个候选图标根目录构建完整 `IconCache`（靠前目录严格优先于靠后目录）。
pub fn build_icon_cache_from_root_list(roots: &[PathBuf]) -> IconCache {
    let mut cache = IconCache::default();
    let mut boss_by_key: HashMap<String, PathBuf> = HashMap::new();

    for root in roots {
        merge_numeric_icon_dir(&mut cache.items, root);
        merge_numeric_icon_dir(&mut cache.chars, &root.join("chars"));
        merge_numeric_icon_dir(&mut cache.chars, &root.join("characters"));
        merge_named_icon_dir(&mut boss_by_key, &root.join("bosses"));
        merge_numeric_icon_dir(&mut cache.trinkets, &root.join("trinkets"));
        merge_named_icon_dir(&mut cache.unlockables, &root.join("unlockables"));
        merge_theme_dir(&mut cache.themes, &root.join("themes"));
    }

    for mark in MarkKind::ALL_POST_IT {
        let key = mark_icon_key(mark);
        if let Some(p) = boss_by_key.get(key) {
            cache.bosses.insert(mark, p.clone());
        }
    }
    if let Some(p) = boss_by_key.get(mark_icon_key(MarkKind::AllHard)) {
        cache.bosses.insert(MarkKind::AllHard, p.clone());
    }

    cache
}

/// 扫描一对图标根目录（`primary` 优先，`fallback` 兜底）构建完整 `IconCache`。
pub fn build_icon_cache_from_roots(primary: &Path, fallback: Option<&Path>) -> IconCache {
    let mut roots: Vec<PathBuf> = vec![primary.to_path_buf()];
    if let Some(fb) = fallback {
        if fb != primary {
            roots.push(fb.to_path_buf());
        }
    }
    build_icon_cache_from_root_list(&roots)
}

/// 枚举所有按优先级排序的图标根目录（便携包 `exe_dir/icons` > 开发工作区 `dist/.../icons` 与 `assets/bundled_icons` > `%LOCALAPPDATA%\IsaacAtlas\icons`）。
pub fn icon_search_roots() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    let mut push_unique = |p: PathBuf| {
        if !roots.iter().any(|existing| existing == &p) {
            roots.push(p);
        }
    };

    let exe = exe_dir();
    push_unique(exe.join("icons"));

    for ancestor in exe.ancestors().skip(1).take(5) {
        push_unique(
            ancestor
                .join("dist")
                .join("IsaacAtlas-win64-portable")
                .join("icons"),
        );
        push_unique(ancestor.join("assets").join("bundled_icons"));
    }

    let manifest_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..");
    push_unique(
        manifest_root
            .join("dist")
            .join("IsaacAtlas-win64-portable")
            .join("icons"),
    );
    push_unique(manifest_root.join("assets").join("bundled_icons"));

    push_unique(local_cache_icons_dir());
    roots
}

/// 一次性扫描便携包、工作区回退目录与 `%LOCALAPPDATA%\IsaacAtlas\icons`（含 `chars`/`characters`/`bosses`/`trinkets`/`unlockables`/`themes`），
/// 构建全量图标缓存（单次扫描仅需数次 `read_dir`，耗时通常 < 4ms）。
pub fn build_icon_cache() -> IconCache {
    let roots = icon_search_roots();
    build_icon_cache_from_root_list(&roots)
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

/// 统计当前可用（包内内置 + 本机缓存）道具图标数（通过一次性目录扫描实现，零逐文件 `is_file()` 探测）。
pub fn count_existing_icon_pngs(item_ids: &[u32]) -> usize {
    let portable = exe_dir().join("icons");
    let local = local_cache_icons_dir();
    let mut items = HashMap::new();
    merge_numeric_icon_dir(&mut items, &portable);
    if local != portable {
        merge_numeric_icon_dir(&mut items, &local);
    }
    item_ids.iter().filter(|id| items.contains_key(id)).count()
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

/// 逐文件双层查找角色图标：`exe/icons/chars/<id>.png` -> `exe/icons/characters/<id>.png` -> 本机缓存。
pub fn char_icon_path(char_id: u32) -> Option<PathBuf> {
    let key = char_id.to_string();
    let portable = exe_dir().join("icons");
    let local = local_cache_icons_dir();
    resolve_named_icon_in_dir(&portable.join("chars"), &key)
        .or_else(|| resolve_named_icon_in_dir(&portable.join("characters"), &key))
        .or_else(|| resolve_named_icon_in_dir(&local.join("chars"), &key))
        .or_else(|| resolve_named_icon_in_dir(&local.join("characters"), &key))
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
    app_data_root()
        .map(|d| d.join("IsaacAtlas").join("backups"))
        .unwrap_or_else(|| exe_dir().join("backups"))
}

/// 本机进度时间线记录文件：`%LOCALAPPDATA%\IsaacAtlas\history.json`。
pub fn history_file_path() -> PathBuf {
    app_data_root()
        .map(|d| d.join("IsaacAtlas").join("history.json"))
        .unwrap_or_else(|| exe_dir().join("history.json"))
}

/// 本机热/冷更新暂存与回滚目录：`%LOCALAPPDATA%\IsaacAtlas\updates`。
pub fn updates_dir() -> PathBuf {
    app_data_root()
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

/// 比较以 `\0` 结尾的 UTF-16 缓冲区与 ASCII 目标串是否不区分大小写相等（零堆分配）。
fn utf16_z_eq_ignore_ascii_case(buf: &[u16], target_ascii: &str) -> bool {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    if len != target_ascii.len() {
        return false;
    }
    buf[..len]
        .iter()
        .zip(target_ascii.bytes())
        .all(|(&w, b)| w <= 0x7F && (w as u8).eq_ignore_ascii_case(&b))
}

/// 纯 Win32 `CreateToolhelp32Snapshot` 检测指定进程名是否正在运行（零子进程派发、零弹窗、亚毫秒级）。
#[cfg(windows)]
fn is_process_running_by_name(target_exe: &str) -> bool {
    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    const INVALID_HANDLE_VALUE: isize = -1;

    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> isize;
        fn Process32FirstW(h_snapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(h_snapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
        fn CloseHandle(h_object: isize) -> i32;
    }

    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE || snapshot == 0 {
            return false;
        }
        let mut entry = ProcessEntry32W {
            dw_size: std::mem::size_of::<ProcessEntry32W>() as u32,
            cnt_usage: 0,
            th32_process_id: 0,
            th32_default_heap_id: 0,
            th32_module_id: 0,
            cnt_threads: 0,
            th32_parent_process_id: 0,
            pc_pri_class_base: 0,
            dw_flags: 0,
            sz_exe_file: [0u16; 260],
        };
        let mut found = false;
        if Process32FirstW(snapshot, &mut entry) != 0 {
            loop {
                if utf16_z_eq_ignore_ascii_case(&entry.sz_exe_file, target_exe) {
                    found = true;
                    break;
                }
                if Process32NextW(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snapshot);
        found
    }
}

/// 检测《以撒的结合》主程序 `isaac-ng.exe` 是否正在运行（纯 Win32 Toolhelp32 快照，零子进程开销）。
pub fn is_isaac_process_running() -> bool {
    #[cfg(not(windows))]
    {
        false
    }
    #[cfg(windows)]
    {
        is_process_running_by_name("isaac-ng.exe")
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
        if !target.starts_with("https://") && !Path::new(target).is_dir() {
            return;
        }
        let mut cmd = Command::new("explorer.exe");
        cmd.arg(target);
        cmd.creation_flags(CREATE_NO_WINDOW);
        let _ = cmd.spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = target;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_process_name_comparison_is_case_insensitive() {
        let mut buf = [0u16; 32];
        for (i, ch) in "Isaac-NG.EXE".encode_utf16().enumerate() {
            buf[i] = ch;
        }
        assert!(utf16_z_eq_ignore_ascii_case(&buf, "isaac-ng.exe"));
        assert!(!utf16_z_eq_ignore_ascii_case(&buf, "isaac-ng.ex"));
        assert!(!utf16_z_eq_ignore_ascii_case(&buf, "explorer.exe"));
    }

    #[cfg(windows)]
    #[test]
    fn win32_toolhelp32_snapshot_finds_current_test_process_without_spawning() {
        let cur_name = std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|s| s.to_string_lossy().into_owned()))
            .unwrap();
        assert!(is_process_running_by_name(&cur_name));
        assert!(!is_process_running_by_name("__nonexistent_isaac_atlas_proc__.exe"));
    }

    #[test]
    fn single_pass_icon_cache_prefers_primary_and_png_over_webp() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let base = std::env::temp_dir().join(format!("isaac_atlas_icon_cache_test_{stamp}"));
        let primary = base.join("primary");
        let fallback = base.join("fallback");
        std::fs::create_dir_all(primary.join("chars")).unwrap();
        std::fs::create_dir_all(primary.join("bosses")).unwrap();
        std::fs::create_dir_all(primary.join("unlockables")).unwrap();
        std::fs::create_dir_all(primary.join("themes")).unwrap();
        std::fs::create_dir_all(fallback.join("characters")).unwrap();
        std::fs::create_dir_all(fallback.join("trinkets")).unwrap();
        std::fs::create_dir_all(fallback.join("unlockables")).unwrap();
        std::fs::create_dir_all(fallback.join("themes")).unwrap();

        std::fs::write(primary.join("1.webp"), b"w").unwrap();
        std::fs::write(primary.join("1.png"), b"p").unwrap();
        std::fs::write(fallback.join("1.png"), b"fb").unwrap();
        std::fs::write(fallback.join("2.webp"), b"fb2").unwrap();
        std::fs::write(primary.join("chars").join("0.png"), b"c0").unwrap();
        std::fs::write(fallback.join("characters").join("1.png"), b"c1").unwrap();
        std::fs::write(primary.join("bosses").join("delirium.png"), b"b").unwrap();
        std::fs::write(fallback.join("trinkets").join("42.png"), b"t42").unwrap();
        std::fs::write(primary.join("unlockables").join("Card_0_Fool.png"), b"u1").unwrap();
        std::fs::write(fallback.join("unlockables").join("cat_pill.webp"), b"u2").unwrap();
        std::fs::write(primary.join("themes").join("Parchment_BG.png"), b"th1").unwrap();
        std::fs::write(fallback.join("themes").join("obsidian_bg.webp"), b"th2").unwrap();

        let cache = build_icon_cache_from_roots(&primary, Some(&fallback));
        assert_eq!(cache.items.get(&1), Some(&primary.join("1.png")));
        assert_eq!(cache.items.get(&2), Some(&fallback.join("2.webp")));
        assert_eq!(cache.count_existing_items(&[1, 2, 3]), 2);
        assert_eq!(cache.chars.get(&0), Some(&primary.join("chars").join("0.png")));
        assert_eq!(
            cache.chars.get(&1),
            Some(&fallback.join("characters").join("1.png"))
        );
        assert_eq!(
            cache.bosses.get(&MarkKind::Delirium),
            Some(&primary.join("bosses").join("delirium.png"))
        );
        assert_eq!(
            cache.trinkets.get(&42),
            Some(&fallback.join("trinkets").join("42.png"))
        );
        assert_eq!(
            cache.unlockables.get("card_0_fool"),
            Some(&primary.join("unlockables").join("Card_0_Fool.png"))
        );
        assert_eq!(
            cache.unlockables.get("cat_pill"),
            Some(&fallback.join("unlockables").join("cat_pill.webp"))
        );
        assert_eq!(
            cache.themes.get("parchment_bg"),
            Some(&primary.join("themes").join("Parchment_BG.png"))
        );
        assert_eq!(
            cache.themes.get("obsidian_bg"),
            Some(&fallback.join("themes").join("obsidian_bg.webp"))
        );

        let bank = DecodedIconBank::load_from_icon_cache(&cache);
        assert_eq!(bank.items.len(), 2);
        assert_eq!(bank.chars.len(), 2);
        assert_eq!(bank.bosses.len(), 2); // Delirium + AllHard (mapped to delirium)
        assert_eq!(bank.trinkets.len(), 1);
        assert_eq!(bank.unlockables.len(), 2);
        assert!(bank.unlockable("CARD_0_FOOL").is_some());

        let _ = std::fs::remove_dir_all(&base);
    }
}

pub fn app_data_root()->Option<PathBuf>{
    std::env::var_os("ISAAC_ATLAS_TEST_HOME").map(PathBuf::from).or_else(dirs::data_local_dir)
}

/// 只在用户点击粘贴时读取图片，后台匹配结束即删除这一份临时 PNG。
pub fn clipboard_picture()->Result<PathBuf,String>{
    #[cfg(windows)] {
        let time=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
        let path=std::env::temp_dir().join(format!("atlas-clip-{}-{time}.png",std::process::id()));
        let out=Command::new("powershell.exe").args(["-NoProfile","-NonInteractive","-STA","-Command",r#"
            $ErrorActionPreference='Stop'
            Add-Type -AssemblyName System.Windows.Forms,System.Drawing
            $im=[System.Windows.Forms.Clipboard]::GetImage()
            if ($null -eq $im){exit 2}
            try { $im.Save($env:ATLAS_CLIP,[System.Drawing.Imaging.ImageFormat]::Png) } finally { $im.Dispose() }
        "#]).env("ATLAS_CLIP",&path).creation_flags(CREATE_NO_WINDOW).output().map_err(|e|e.to_string())?;
        if out.status.success()&&path.is_file(){return Ok(path);}
        let _=std::fs::remove_file(&path);
    }
    Err("剪贴板中没有可用图片，请复制截图或拖入图片文件。".into())
}
