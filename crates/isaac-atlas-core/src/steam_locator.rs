use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{AtlasError, Result};
use crate::model::{GameVersion, SaveSource};

/// Windows 注册表根键：`HKEY_CURRENT_USER`。
pub const HKEY_CURRENT_USER: usize = 0x8000_0001;

/// Windows 注册表根键：`HKEY_LOCAL_MACHINE`。
pub const HKEY_LOCAL_MACHINE: usize = 0x8000_0002;

#[cfg(windows)]
mod winreg_ffi {
    use std::ffi::c_void;

    pub type HKEY = *mut c_void;

    pub const KEY_READ: u32 = 0x0002_0019;
    pub const KEY_WOW64_64KEY: u32 = 0x0100;
    pub const KEY_WOW64_32KEY: u32 = 0x0200;
    pub const REG_SZ: u32 = 1;
    pub const REG_EXPAND_SZ: u32 = 2;
    pub const ERROR_SUCCESS: i32 = 0;

    #[link(name = "advapi32")]
    extern "system" {
        pub fn RegOpenKeyExW(
            hKey: HKEY,
            lpSubKey: *const u16,
            ulOptions: u32,
            samDesired: u32,
            phkResult: *mut HKEY,
        ) -> i32;

        pub fn RegQueryValueExW(
            hKey: HKEY,
            lpValueName: *const u16,
            lpReserved: *mut u32,
            lpType: *mut u32,
            lpData: *mut u8,
            lpcbData: *mut u32,
        ) -> i32;

        pub fn RegCloseKey(hKey: HKEY) -> i32;
    }

    pub struct HkeyGuard(pub HKEY);

    impl Drop for HkeyGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    let _ = RegCloseKey(self.0);
                }
            }
        }
    }

    pub fn normalize_predefined_hkey(hkey_root: usize) -> HKEY {
        // 64 位 Windows 上预定义根键由 32 位有符号 LONG 符号扩展而来：
        // ((HKEY)(ULONG_PTR)((LONG)0x80000001)) == 0xFFFF_FFFF_8000_0001
        if (0x8000_0000..=0x8000_0007).contains(&hkey_root) {
            ((hkey_root as u32 as i32) as isize) as HKEY
        } else {
            hkey_root as HKEY
        }
    }
}

/// 纯 Win32 FFI (`advapi32.dll`) 读取 Windows 注册表字符串值（零子进程、无 cmd 弹窗）。
///
/// 在 Windows 上会自动兼容 64 位与 32 位 WOW64 注册表视图；非 Windows 平台恒返回 `None`。
#[cfg(windows)]
pub fn read_windows_reg_string(
    hkey_root: usize,
    subkey: &str,
    value_name: &str,
) -> Option<String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    use winreg_ffi::{
        normalize_predefined_hkey, HkeyGuard, RegOpenKeyExW, RegQueryValueExW, ERROR_SUCCESS,
        HKEY, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY, REG_EXPAND_SZ, REG_SZ,
    };

    let root = normalize_predefined_hkey(hkey_root);
    let subkey_w: Vec<u16> = OsStr::new(subkey)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let value_w: Vec<u16> = OsStr::new(value_name)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    for sam in [KEY_READ | KEY_WOW64_64KEY, KEY_READ | KEY_WOW64_32KEY] {
        let mut raw_hkey: HKEY = ptr::null_mut();
        let open_status = unsafe {
            RegOpenKeyExW(root, subkey_w.as_ptr(), 0, sam, &mut raw_hkey)
        };
        if open_status != ERROR_SUCCESS || raw_hkey.is_null() {
            continue;
        }
        let guard = HkeyGuard(raw_hkey);

        let mut val_type: u32 = 0;
        let mut byte_len: u32 = 0;
        let probe_status = unsafe {
            RegQueryValueExW(
                guard.0,
                value_w.as_ptr(),
                ptr::null_mut(),
                &mut val_type,
                ptr::null_mut(),
                &mut byte_len,
            )
        };
        if probe_status != ERROR_SUCCESS
            || byte_len == 0
            || byte_len > 1024 * 1024
            || (val_type != REG_SZ && val_type != REG_EXPAND_SZ)
        {
            continue;
        }

        let mut buf = vec![0u16; (byte_len as usize).div_ceil(2) + 1];
        let mut actual_bytes = (buf.len() * 2) as u32;
        let read_status = unsafe {
            RegQueryValueExW(
                guard.0,
                value_w.as_ptr(),
                ptr::null_mut(),
                &mut val_type,
                buf.as_mut_ptr().cast::<u8>(),
                &mut actual_bytes,
            )
        };
        if read_status != ERROR_SUCCESS || (val_type != REG_SZ && val_type != REG_EXPAND_SZ) {
            continue;
        }

        let u16_len = ((actual_bytes as usize) / 2).min(buf.len());
        let slice = &buf[..u16_len];
        let end = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
        let text = String::from_utf16_lossy(&slice[..end]).trim().to_string();
        if !text.is_empty() {
            return Some(text);
        }
    }

    None
}

/// 非 Windows 平台占位实现，恒返回 `None`。
#[cfg(not(windows))]
pub fn read_windows_reg_string(
    _hkey_root: usize,
    _subkey: &str,
    _value_name: &str,
) -> Option<String> {
    None
}

/// 单个可识别存档槽位信息。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveSlotEntry {
    pub account_label: String,
    pub account_id: Option<String>,
    pub slot: u8,
    pub source: SaveSource,
    pub game_version_hint: GameVersion,
    pub path: PathBuf,
    pub exists: bool,
    pub file_size: Option<u64>,
}

/// 一个本机可识别的账号（或本地无云同步目录）及其三个存档槽。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredAccount {
    pub id: String,
    pub label: String,
    pub source: SaveSource,
    pub root_dir: PathBuf,
    pub slots: Vec<SaveSlotEntry>,
}

/// 本机环境扫描结果（严格只读，绝不上传任何 Steam ID 或路径）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveryResult {
    pub steam_dir: Option<PathBuf>,
    pub game_dir: Option<PathBuf>,
    pub accounts: Vec<DiscoveredAccount>,
    pub warnings: Vec<String>,
}

/// 以撒 AppID。
pub const ISAAC_STEAM_APP_ID: &str = "250900";

/// 在给定 Steam 目录与 Documents 目录下发现账号与存档槽（纯目录检查，便于合成测试）。
pub fn discover_in_roots(
    steam_dir: Option<&Path>,
    documents_dir: Option<&Path>,
) -> DiscoveryResult {
    let mut accounts = Vec::new();
    let mut warnings = Vec::new();
    let mut game_dir = None;

    if let Some(steam) = steam_dir {
        let candidate_game = steam
            .join("steamapps")
            .join("common")
            .join("The Binding of Isaac Rebirth");
        if candidate_game.is_dir() {
            game_dir = Some(candidate_game);
        }

        let userdata_dir = steam.join("userdata");
        if userdata_dir.is_dir() {
            match std::fs::read_dir(&userdata_dir) {
                Ok(entries) => {
                    let mut account_dirs: Vec<(String, PathBuf)> = entries
                        .flatten()
                        .filter_map(|e| {
                            let p = e.path();
                            if !p.is_dir() {
                                return None;
                            }
                            let name = e.file_name().to_string_lossy().to_string();
                            if name.chars().all(|c| c.is_ascii_digit()) {
                                Some((name, p))
                            } else {
                                None
                            }
                        })
                        .collect();
                    account_dirs.sort_by(|a, b| a.0.cmp(&b.0));

                    for (acc_id, acc_path) in account_dirs {
                        let remote_dir = acc_path.join(ISAAC_STEAM_APP_ID).join("remote");
                        if !remote_dir.is_dir() {
                            continue;
                        }
                        let slots = build_slots_for_dir(
                            &format!("Steam 账号 {acc_id}"),
                            Some(acc_id.clone()),
                            SaveSource::SteamCloudLocalCopy,
                            &remote_dir,
                        );
                        accounts.push(DiscoveredAccount {
                            id: format!("steam_cloud:{acc_id}"),
                            label: format!("Steam 账号 {acc_id}（云存档本机副本）"),
                            source: SaveSource::SteamCloudLocalCopy,
                            root_dir: remote_dir,
                            slots,
                        });
                    }
                }
                Err(e) => warnings.push(format!("无法读取 Steam userdata 目录：{e}")),
            }
        }
    }

    if let Some(docs) = documents_dir {
        let candidates = [
            (
                "local:rep_plus",
                "本地存档（忏悔+）",
                docs.join("My Games").join("Binding of Isaac Repentance+"),
                GameVersion::RepentancePlus,
            ),
            (
                "local:rep",
                "本地存档（忏悔）",
                docs.join("My Games").join("Binding of Isaac Repentance"),
                GameVersion::Repentance,
            ),
        ];
        for (id, label, dir, _ver) in candidates {
            if !dir.is_dir() {
                continue;
            }
            let slots = build_slots_for_dir(label, None, SaveSource::LocalNoCloud, &dir);
            if slots.iter().any(|s| s.exists) {
                accounts.push(DiscoveredAccount {
                    id: id.to_string(),
                    label: label.to_string(),
                    source: SaveSource::LocalNoCloud,
                    root_dir: dir,
                    slots,
                });
            }
        }
    }

    if accounts.is_empty() {
        warnings.push("未发现可识别的《以撒的结合》账号存档目录，可通过文件选择器或拖拽手动导入 DAT 文件。".into());
    }

    DiscoveryResult {
        steam_dir: steam_dir.map(Path::to_path_buf),
        game_dir,
        accounts,
        warnings,
    }
}

/// 自动探测本机常见 Steam 与 Documents 路径（仅在用户主动调用扫描时使用）。
pub fn discover_local_machine() -> DiscoveryResult {
    if std::env::var_os("ISAAC_ATLAS_TEST_HOME").is_some(){return discover_in_roots(None,None);}
    let steam_candidates = [
        PathBuf::from(r"C:\Program Files (x86)\Steam"),
        PathBuf::from(r"C:\Program Files\Steam"),
        PathBuf::from(r"D:\Steam"),
        PathBuf::from(r"E:\Steam"),
    ];
    let steam_dir = [
        (HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath"),
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Valve\Steam",
            "InstallPath",
        ),
        (HKEY_LOCAL_MACHINE, r"SOFTWARE\Valve\Steam", "InstallPath"),
    ]
    .into_iter()
    .filter_map(|(root, subkey, value_name)| read_windows_reg_string(root, subkey, value_name))
    .map(PathBuf::from)
    .find(|p| p.join("userdata").exists())
    .or_else(|| {
        steam_candidates
            .into_iter()
            .find(|p| p.join("userdata").exists())
    });
    let docs_dir = dirs::document_dir();
    discover_in_roots(steam_dir.as_deref(), docs_dir.as_deref())
}

fn build_slots_for_dir(
    account_label: &str,
    account_id: Option<String>,
    source: SaveSource,
    dir: &Path,
) -> Vec<SaveSlotEntry> {
    (1..=3u8)
        .map(|slot| {
            let candidates = [
                (
                    format!("rep+persistentgamedata{slot}.dat"),
                    GameVersion::RepentancePlus,
                ),
                (
                    format!("rep_persistentgamedata{slot}.dat"),
                    GameVersion::Repentance,
                ),
                (
                    format!("abp_persistentgamedata{slot}.dat"),
                    GameVersion::Repentance,
                ),
                (
                    format!("persistentgamedata{slot}.dat"),
                    GameVersion::Repentance,
                ),
            ];
            let picked = candidates
                .iter()
                .map(|(name, ver)| (dir.join(name), *ver))
                .find(|(p, _)| p.is_file());

            if let Some((path, ver)) = picked {
                let size = std::fs::metadata(&path).ok().map(|m| m.len());
                SaveSlotEntry {
                    account_label: account_label.to_string(),
                    account_id: account_id.clone(),
                    slot,
                    source,
                    game_version_hint: ver,
                    path,
                    exists: true,
                    file_size: size,
                }
            } else {
                SaveSlotEntry {
                    account_label: account_label.to_string(),
                    account_id: account_id.clone(),
                    slot,
                    source,
                    game_version_hint: GameVersion::RepentancePlus,
                    path: dir.join(format!("rep+persistentgamedata{slot}.dat")),
                    exists: false,
                    file_size: None,
                }
            }
        })
        .collect()
}

/// 验证上次选中的存档文件是否依然有效。
///
/// 关键约束：若上次选中的文件已失效，直接返回错误提示用户重新选择，
/// 严禁静默切换到另一个玩家账号或槽位！
pub fn validate_last_selection(last_path: Option<&Path>) -> Result<Option<PathBuf>> {
    match last_path {
        None => Ok(None),
        Some(p) if p.is_file() => Ok(Some(p.to_path_buf())),
        Some(p) => Err(AtlasError::LastSelectionMissing {
            path: p.to_path_buf(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_cloud_copy_and_local_no_cloud_saves() {
        let tmp = tempfile::tempdir().unwrap();
        let steam_root = tmp.path().join("Steam");
        let cloud_dir = steam_root.join("userdata").join("123456").join("250900").join("remote");
        std::fs::create_dir_all(&cloud_dir).unwrap();
        std::fs::write(cloud_dir.join("rep+persistentgamedata1.dat"), b"dummy").unwrap();

        let docs_root = tmp.path().join("Documents");
        let local_dir = docs_root
            .join("My Games")
            .join("Binding of Isaac Repentance+");
        std::fs::create_dir_all(&local_dir).unwrap();
        std::fs::write(local_dir.join("rep+persistentgamedata2.dat"), b"dummy").unwrap();

        let res = discover_in_roots(Some(&steam_root), Some(&docs_root));
        assert_eq!(res.accounts.len(), 2);
        assert_eq!(res.accounts[0].source, SaveSource::SteamCloudLocalCopy);
        assert!(res.accounts[0].slots[0].exists);
        assert!(!res.accounts[0].slots[1].exists);

        assert_eq!(res.accounts[1].source, SaveSource::LocalNoCloud);
        assert!(!res.accounts[1].slots[0].exists);
        assert!(res.accounts[1].slots[1].exists);
    }

    #[test]
    fn missing_last_selection_errors_instead_of_autoswitching() {
        let missing = Path::new("nonexistent_account_slot1.dat");
        let err = validate_last_selection(Some(missing)).unwrap_err();
        assert!(matches!(err, AtlasError::LastSelectionMissing { .. }));
    }

    #[test]
    fn win32_registry_helper_handles_missing_and_standard_keys_without_subprocess() {
        assert!(read_windows_reg_string(
            HKEY_CURRENT_USER,
            r"Software\IsaacAtlas\NonExistentSubKey_987654321",
            "MissingValue",
        )
        .is_none());

        #[cfg(windows)]
        {
            // 验证读取真实 Windows 标准键（HKLM CurrentVersion）能正常通过纯 FFI 返回非空值
            let product = read_windows_reg_string(
                HKEY_LOCAL_MACHINE,
                r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
                "ProductName",
            );
            assert!(product.as_deref().is_some_and(|s| !s.is_empty()));
        }
    }
}
