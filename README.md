# IsaacAtlas —— 《以撒的结合：忏悔+》只读存档分析器

面向 Windows 的便携只读存档分析工具，帮助玩家排查缺失的三级、四级道具，分离展示解锁与图鉴收集状态，查看角色通关标记，并在本机规划下一局解锁目标。

## 目录结构

- `crates/isaac-atlas-core/`：核心库（**已离线构建并通过单元测试**）
  - `save_parser.rs`：只读二进制存档解析器（支持 `ISAACNGSAVE06R~10R` 文件头、CRC32 校验、Chunk 1~11 分块读取、独立提取成就/图鉴/通关标记）
  - `checksum.rs`：Afterbirth / Repentance / Repentance+ CRC32 校验和与 SHA-256 指纹工具
  - `steam_locator.rs`：自动探测 Steam 云存档本机副本（`userdata/<id>/250900/remote`）与关闭云同步时的本地档（`Documents/My Games/...`），每账号 3 槽位，上次选中文件失效时报错提示而非自动切账号
  - `catalog_store.rs`：版本化离线资料库加载、候选更新校验与 `.bak` 原子替换回滚
  - `analyzer.rs`：五态道具分类、按游戏版本读取品质、品质未知排除统计、待核实排除缺项与推荐、五种路线推荐策略（含兼容性分组与限时/随机条件标注）
  - `local_assets.rs`：本地 `items_metadata.xml` 解析交叉核验、优先读本机图标、按全库资源缺口生成缺图清单（与存档无关）
  - `updater.rs`：灰机 Wiki MediaWiki API 与 REPENTOGON 枚举解析器
  - `preferences.rs`：本机选择记忆（独立于公开资料库 SQLite，不随分享包分发）
- `crates/isaac-atlas-cli/`：可直接使用的本地命令行分析入口（**已离线构建并通过验证**）
- `crates/isaac-atlas-desktop/`：Windows 便携桌面端工程（使用 Rust + GPUI + `longbridge/gpui-kit`）
- `data/offline_catalog.json`：编译期嵌入的已核实离线资料库（717 件《忏悔+》/《忏悔》道具，不含玩家进度）
- `sql/schema.sql`：公开资料库 SQLite 表结构（不含玩家进度）
- `tools/sync_public_data.py`：联网同步灰机 Wiki 与 REPENTOGON 并交叉验证本地 XML 的 Python 脚本
- `packaging/update.ps1`：手动公开资料增量更新与缺图补全脚本（打包时复制到 exe 同级目录）
- `packaging/build-portable.ps1`：Windows x64 便携 ZIP 打包脚本（自动拦截个人存档、Steam ID、偏好、同步缓存与 `icons/` 图标缓存）
- `LICENSE_NOTICES.md`：游戏资源、灰机 Wiki 著作权与隐私声明

## 快速使用（CLI）

```powershell
# 1. 生成一份合成测试存档（不读取任何真实存档）
cargo run --offline -p isaac-atlas-cli -- demo-synthetic --out demo.dat --profile edge-crown

# 2. 分析存档并输出各品质未解锁清单与解锁方法
cargo run --offline -p isaac-atlas-cli -- analyze --save demo.dat --version rep+ --strategy q4

# 3. 切换五种策略之一：q4 | q3+ | char | multi | all
cargo run --offline -p isaac-atlas-cli -- analyze --save demo.dat --version rep+ --strategy all

# 4. 以 JSON 格式输出完整报告
cargo run --offline -p isaac-atlas-cli -- analyze --save demo.dat --format json

# 5. 扫描本机 Steam 云存档副本与本地存档槽位（仅本地只读输出）
cargo run --offline -p isaac-atlas-cli -- scan

# 6. 按全库资源缺口生成缺失图标清单（与存档进度无关）
cargo run --offline -p isaac-atlas-cli -- icon-gap --game-dir "D:\Steam\steamapps\common\The Binding of Isaac Rebirth"

# 7. 校验候选资料库 JSON（版本、数量变化、编号关联）
cargo run --offline -p isaac-atlas-cli -- validate-catalog --old data\offline_catalog.json --new data\synced_catalog.json
```

## 当前状态与重要说明

1. **已完成**：
   - **离线资料库**：`data/offline_catalog.json` 已包含 **717 件《忏悔+》/《忏悔》道具**（以及 34 名角色、641 条成就与 425 条通关标记奖励等公开资料），全部为公开游戏/Wiki 数据，不含任何玩家进度。
   - **核心库与 CLI**：`isaac-atlas-core` 与 `isaac-atlas-cli` 已离线构建并通过测试；关键样本 **谷底石 (C562)** 对应 **成就 433**（《忏悔》品质 3 / 《忏悔+》品质 4），**错误王冠 (C689)** 对应 **成就 491**。
   - **GPUI Kit 桌面端**：`crates/isaac-atlas-desktop` 已使用 Rust + GPUI + `longbridge/gpui-kit` 编译并可运行，提供只读存档分析、缺失道具排查与手动补图界面。
   - **exe 旁手动更新与补图**：`packaging/update.ps1` 会随便携包复制到 exe 同级目录。桌面端可调用 `update.ps1 catalog` 增量合并灰机 Wiki `Data:Item.tabx`（带完整性与原子回滚校验），并调用 `update.ps1 icons` 先复制本机游戏目录已有图标、再按全库资源缺口从灰机 Wiki 补齐缺失图标到 `icons/<编号>.png` 或 `icons/<编号>.webp`。
   - **便携 ZIP 打包**：
     ```powershell
     powershell -NoProfile -ExecutionPolicy Bypass -File packaging\build-portable.ps1 -IncludeDesktop
     ```
     默认联网构建（可加 `-Offline` 使用本机 Cargo 缓存离线构建）；打包时自动复制 `update.ps1` 并拦截 `.dat`、`preferences.json`、`icons/`、`synced_catalog.json`、`.tmp`、`.bak`、SteamID64 与本机用户路径。
2. **仍需你在本机执行的真实环境验证**：
   - **真实存档**：按隐私约束，仓库与离线测试不包含、也不读取任何真实玩家存档；请使用你本机的真实《忏悔+》/《忏悔》存档副本核对角色通关标记解析与解锁状态（`save_parser.rs` 中 `verified_on_real_save` 默认仍为 `false`，用于提示按真实存档校准）。
   - **联网同步与抓图**：灰机 Wiki `Data:Item.tabx`、REPENTOGON 成就枚举及图标下载需在你的本机联网运行；本项目离线测试仅通过模拟响应验证解析、完整性校验、冲突保留与格式拦截，未实际联网下载全部图标。
   - 所有联网与补图流程均仅针对公开资料与全库资源缺口，不上传任何存档、Steam ID、解锁进度或本机个人路径。
