# IsaacAtlas 1.0.0

面向 Windows x64 的《以撒的结合》存档工坊与离线百科。解压便携包后运行 `isaac-atlas-desktop.exe`，命令行程序为 `isaac-atlas.exe`。建议将整个目录解压到可写位置，保留图标、模组及更新脚本的相对位置。

没有存档也能浏览百科、搜索图标和查询道具组合。需要查看个人进度时，可以从侧栏选择本机槽位或导入 DAT。导入文件只代表这份文件的进度。

## 页面与操作

| 页面 | 用法 |
| --- | --- |
| 总览 | 从完成度条进入缺项列表，对照最近进度、捐款与下一局目标，按需导出进度图。 |
| 百科全书 | 按中英文名、编号或效果即时搜索。矩阵用于找图标，紧凑索引用于对照名称，右侧显示选中条目的效果、解锁条件与道具池。分类百科提供更多对象。 |
| 存档工坊 | 固定表头与底部提交栏，按名称或编号筛选。点草稿值行内修改，勾选数行批量填写，切到「只看改动」核对。高级操作包括模板、诊断、快照和双档比较。 |
| 道具实验室 | 左侧选工具并填写参数，右侧显示计算结果、资料来源和关联道具。可直接点示例或导入所选对局中的道具。 |
| 角色标记 | 每行一个角色，每列一个目标。横线、普通、困难分别编码，右侧显示角色与奖励。可勾选多个角色统一修改并核对草稿。 |
| 成就与挑战 | 按来源、进度和关键字过滤成就，右侧查看达成条件。挑战清单单独列出，并提供关联奖励操作。 |
| 下一局推荐 | 在五种策略中选择一种，从候选列表切换方案，对照角色、首领和目标奖励。目标反查提供前置步骤。 |
| 对局战史 | 先筛选对局，再查看所选局的构筑、属性与楼层。需要从「数据与设置」安装原生 HUD 或导入战史。 |
| 数据与设置 | 左栏切换外观、模组、更新、校验、备份等分区。可在侧栏和顶部导航之间切换。 |

## 存档安全

1. 请退出游戏，等待云同步完成。首次尝试建议导入副本，并选择另存。只读分析不会改写原档。
2. 行内修改、批量标记和加入解锁草稿都先保存在内存。预览会列出改动，确认前请核对文件和槽位。道具详情中的直接解锁是单独的写入操作。
3. 原地提交前检查源文件是否变化，并备份和校验数据。文件变化时请重新加载。合并只输出新文件，不覆盖两份来源。
4. 编辑仅开放已识别的忏悔+布局。普通忏悔及不兼容布局保留只读边界。游戏内结果和 Steam 云同步仍需在目标环境核对。
5. 图鉴收集、解锁成就和通关标记分别保存。达成计数阈值不表示已授予关联成就，写入前请在诊断和预览中核对。

## 构建与验证

项目使用 Rust，桌面端使用独立 Cargo 工程。开发环境中依赖已缓存时可以离线执行以下命令。

```powershell
cargo test --workspace --offline
cargo test --manifest-path crates/isaac-atlas-desktop/Cargo.toml --release --offline
cargo build --manifest-path crates/isaac-atlas-desktop/Cargo.toml --release --offline
powershell.exe -NoProfile -ExecutionPolicy Bypass -File packaging/test_update.ps1
```

使用 `packaging/build-portable.ps1 -IncludeDesktop -Offline -LocalOnly -OutDir dist/v1.0.0 -BundleIconsDir <图标目录>` 创建本地包。目标版本目录必须是新目录，根目录的线上更新清单会保留。内嵌的分类词条、计数规则和计算器数据跟随程序更新。数据范围与限制见 [资料覆盖](DATA_COVERAGE.md)，资源来源见 [版权声明](LICENSE_NOTICES.md)。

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
