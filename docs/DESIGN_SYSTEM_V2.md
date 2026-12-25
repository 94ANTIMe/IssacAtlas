# IsaacAtlas v2.0 — Radical Editorial Design System（项目对齐规范与分阶段改造蓝图）

> **版本**：v2.0（GPUI 工程对齐版）  
> **艺术方向**：Radical Editorial Instrument（激进编辑风分析仪器）  
> **风格配比**：**70% 瑞士精密桌面工作站 + 30% Persona 3 Reload 编辑张力**  
> **技术栈**：Rust + GPUI（`gpui-kit = "=1.0.0"`，含 `gpui 0.3.0` / `gpui-base 1.0.0` / `gpui-component 1.0.0`）  
> **协作约束**：全流程严格不修改 `isaac-atlas-core` 底层存档格式、解析、计算公式与业务规则；多模型/子代理协作**禁止使用 GPT 模型**。

---

# Part I：因地制宜对齐版设计规范

## 1. 产品身份与核心设计哲学

IsaacAtlas 是面向《以撒的结合：忏悔+》的桌面端**游戏知识档案馆、事务型存档工坊、机制分析仪器与全成就规划系统**。它既不是通用 SaaS 仪表盘，也不是贴满圆角卡片的普通游戏工具箱。

### 1.1 分区风格标尺（70/30 原则）

将「理性结构」作为地基，将「激进构图」限定在视觉锚点与叙事层，防止装饰干扰高频操作：

| 区域类型 | 风格配比 | 允许使用的激进编辑手法 | 必须遵守的理性纪律 |
|---|---|---|---|
| **视觉锚点区**（总览主进度、页首标头、对象完整档案头部、选中态指示、核心 KPI） | 50% 瑞士 / 50% P3R | 44–64px 超大等宽主数字、高对比黑橙/主色反白块、01–09 编目索引号、节制硬边斜切装饰（单视口 ≤ 4 处静态路径） | 严格对齐 8px 基线网格、不遮挡文字与可点击热区 |
| **高密度数据区**（百科矩阵与索引、存档工坊数据表、角色 34×12 标记矩阵、成就解锁链、战史楼层表） | 85% 瑞士 / 15% P3R | 1px/2px 硬边分隔线、强排版字阶对比、语义色左边框/角标、清晰的行列索引编号 | 零装饰性斜切、零圆角卡片嵌套、等宽数字对齐、60fps 零多卡动画 |
| **精密表单与设置区**（实验室参数台、设置 7 分区、写入确认弹窗） | 90% 工作站 / 10% 编辑感 | 直边分组头、清晰区段编号、强键盘与手柄焦点框 | 可发现性与可预测性绝对优先，不做视觉实验 |

**终极原则**：**统一视觉语言，绝不统一页面布局（Unify the visual language, not the page layouts）。**

---

## 2. 全局四层架构与水平导航

在 `crates/isaac-atlas-desktop/src/ui.rs` 中将全局框架明确收敛为四层职责（按需组合，非每页强行铺满）：

```text
┌────────────────────────────────────────────────────────────────────────────┐
│ [L1 全局上下文层] 01总览 02百科 03工坊 04实验室 05角色 06成就 07推荐 08战史 09设置 │ 存档槽 | HUD | Ctrl+K │
├──────────────────────────────────────────────────────────┬─────────────────┤
│                                                          │ [L3 上下文      │
│  [L2 独立工作区 Workspace]                                │  Inspector]     │
│  9 页按各自业务形态独立构图                                │  可拖拽调宽     │
│  （支持全页档案视图内联接管，零普通浏览居中弹窗）            │  可折叠 [ / ]   │
│                                                          │  (按页按需出现) │
├──────────────────────────────────────────────────────────┴─────────────────┤
│ [L4 全局状态与事务层] 存档状态 · 校验摘要 · 跨页待提交草稿(N项) · [差异预览][验证][提交][回滚] │
└────────────────────────────────────────────────────────────────────────────┘
```

### 2.1 全局导航对齐策略（解决 `NavLayout::Sidebar` / `TopCapsule` 冲突）

- **默认导航**：将 `NavLayout` 默认值切换为 **硬边瑞士水平顶栏**（原 `TopCapsule` 升级并更名为 `TopBar` / 保留配置键 `"top_capsule"` 向下兼容解析）：
  - **彻底去胶囊化**：移除圆角悬浮胶囊底板与药丸标签，改为 48px 高通栏实色硬边顶栏 + 1px 底部分隔线。
  - **编目式页签**：9 个页签复用现有 `ActiveTab::badge_code()`（`01`–`09`）等宽编号 + 中文标题，选中态采用 2–3px 高对比底部硬边色条或实色反白块。
  - **右侧全局控制簇**：当前存档槽位选择器（点击展开硬边浮层，替代原圆角 popover）、HUD/实况雷达连接状态指示灯、`Ctrl+K` 命令入口触发器。
- **兼容选项**：在「09 数据与设置 → 外观与导航」中保留 **左侧边栏（`Sidebar`）** 作为可选模式，并同步改造为无圆角硬边编目侧栏（去除重阴影与半透胶囊）。

### 2.2 第 4 层：跨页统一全局事务条（Status & Transaction Layer）

- 现有 `AtlasDesktopState.editor_patch: SavePatch` 已能承接来自 **03 存档工坊、05 角色标记、06 成就与挑战、02 百科** 的修改草稿，但当前提交条仅存在于 `views/sheet.rs` 与 `views/workbench.rs`。
- **v2.0 统一方案**：抽离全局底部事务栏（高度 36–40px，硬边顶线）：
  - **常态（0 项改动）**：显示当前存档路径/版本号（如 `忏悔+ 10R`）、校验状态（CRC32/SHA-256）、自动监听与 HUD 同步状态、快捷备份按钮。
  - **脏状态（≥ 1 项待提交改动）**：左侧切换为高对比 Signal Orange / 主题强调色左条，显示跨页累计改动计数（如 `待提交：标记 +3 · 成就 +1 · 计数 +2`），提供常驻操作：`差异预览（Ctrl+S）`、`合法性校验`、`自动备份并写入`、`逐项检查`、`清空草稿`。
  - 切换任意页面时草稿状态与底部事务条持续可见；切换存档文件时仍严格保留现有防误操作规则（弹窗提示并清除旧档勾选与草稿）。

---

## 3. 视觉 Token 体系（`src/design/tokens.rs`）

现有 `src/style.rs` 仅有 `Palette` 颜色结构体，缺少间距、圆角、边框与字阶 Token。v2.0 必须将全部视觉变量集中定义，与业务状态完全解耦。

### 3.1 四套主题全量硬边实色化（以档案羊皮纸为默认基准）

保留全部 4 套 `AppTheme`（`Parchment`、`AngelRoom`、`DevilRoom`、`VektorObsidian`），取消半透磨砂（`rgba(..., E6)`）卡片，全面改为高对比**实色纸张/石板色块**；原版游戏解包纹理底板（`theme_art.rs::render_theme_backdrop`）不透明度从 `0.42–0.56` **大幅降噪至 `0.06–0.12`**，右下角徽章水印降为 `0.06–0.08`，仅留极淡档案材质氛围，绝不干扰正文对比度。

| 语义 Token | `Parchment`（羊皮纸·默认基准） | `AngelRoom`（天使房·冷玉石板） | `DevilRoom`（恶魔房·暗红黑曜） | `VektorObsidian`（曜石暗夜） |
|---|---|---|---|---|
| **Canvas 基底** | `#E8E0CE`（Archive Paper） | `#DDE6EE` | `#130E10` | `#0C1016` |
| **Surface 主面** | `#F5F0E5`（Ivory） | `#F2F7FB` | `#1C1418` | `#131A23` |
| **Surface Alt 次面** | `#DDD3BE` | `#D1DFEB` | `#251A1F` | `#1A2330` |
| **Ink 主墨色** | `#292722`（Ink） | `#142534` | `#F3EAE8` | `#EBF2FA` |
| **Text Secondary** | `#575045` | `#33526A` | `#C0ACA9` | `#9FB2C5` |
| **Stone / Muted** | `#A89A81`（Stone，用于边框/次级标签；正文辅字加深至 `#6E6352` 保证 WCAG AA） | `#647F95` | `#846F72` | `#697D92` |
| **Accent Primary** | `#B84F1F`（Signal Orange） | `#1E4E70` | `#D94242` | `#2FA8E8` |
| **Accent Deep** | `#873B20`（Deep Rust） | `#14364F` | `#9E2B2B` | `#1D7DB3` |
| **Accent Secondary** | `#D5A56E`（Sand） | `#C69224`（圣金） | `#D99B43`（余烬金） | `#2AB8A8` |
| **Info / Atlas Blue** | `#315F91`（Atlas Blue） | `#235D96` | `#67A4EE` | `#5DA4F5` |
| **Success** | `#34835C` | `#247D5B` | `#44C082` | `#32C991` |
| **Warning** | `#B27A22` | `#A87312` | `#E8AE44` | `#F0B62B` |
| **Danger** | `#B54343` | `#B2383A` | `#EE5A5A` | `#F06A6A` |
| **Border Hairline** | `#C9BEA8`（实色 1px） | `#B4C8D8` | `#3A2930` | `#253242` |
| **Border Strong** | `#292722` / `#873B20`（2px 硬框） | `#1E4E70` | `#D94242` | `#2FA8E8` |

> **用色纪律**：严禁平均分布所有强调色。日常工作面 85% 以上保持 Foundation 中性色，仅用 Accent 标记当前焦点、主进度锚点、脏草稿状态与关键 CTA。

### 3.2 字体策略与字阶（轻量混合方案 + OpenType `tnum`）

当前便携包体积 16.85 MB，且 `main.rs` 尚未加载内置字体。采用**轻量混合内嵌方案**（总增量控制在 **< 1 MB**）：

1. **内嵌字体**（通过 `cx.text_system().add_fonts(...)` 在启动时注册）：
   - **西文无衬线**：`Inter`（Regular / SemiBold / Bold，精简 Latin 子集）
   - **等宽与数字**：`IBM Plex Mono`（Regular / Medium / SemiBold，含完整数字、符号、ASCII 与 `tnum` 特性）
2. **中文系统回退链**（零中文字体包膨胀）：
   - 优先顺序：`MiSans` → `Source Han Sans SC` / `Noto Sans SC` → `HarmonyOS Sans SC` → `Microsoft YaHei UI`
3. **等宽数字强制启用**：
   - 所有统计值、完成度百分比、计数器、伤害/射速/概率数值、表格数字列均统一绑定 `IBM Plex Mono` 或启用 GPUI 原生 `Styled::font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)])))`。

| 字阶 Token | 字号 | 字重 | 行高 | 典型用途 |
|---|---|---|---|---|
| `HERO_METRIC` | `48–64px` | Bold (700) | 1.0 | 总览主完成度百分比、重大战绩锚点 |
| `DISPLAY` | `32–44px` | Bold (700) | 1.1 | 页首大标题、对象完整档案主名 |
| `H1` | `24–28px` | Bold (700) | 1.2 | 页面主标题、核心分区头 |
| `H2` | `18–20px` | SemiBold (600) | 1.25 | 模块标题、Inspector 标题 |
| `H3` | `14–16px` | SemiBold (600) | 1.3 | 区块小标、子工具名 |
| `BODY` | `13–14px` | Regular (400) | 1.45 | 正文、机制说明、列表行主文本 |
| `CAPTION` | `11–12px` | Medium (500) | 1.35 | 字段标签、元数据、筛选计数 |
| `MONO` | `11–13px` | Regular/Medium | 1.35 | 编号（`01`–`09` / `#105`）、ID、CRC、数值参数、快捷键提示 |

### 3.3 间距、硬边几何与克制阴影

- **8px 网格 + 4px 微调**：`SPACE_1 = 4px`, `SPACE_2 = 8px`, `SPACE_3 = 12px`, `SPACE_4 = 16px`, `SPACE_6 = 24px`, `SPACE_8 = 32px`。
- **硬边几何（去圆角泛滥）**：
  - `RADIUS_NONE = 0px`：主分区容器、表头、分隔带、索引行、顶栏页签、编辑块。
  - `RADIUS_HARD = 2px`：按钮、输入框、状态标签、道具像素格、标记单元格（仅极微抗锯齿倒角，绝不使用 `8px–16px` 圆角卡片或 `999px` 胶囊）。
  - `RADIUS_OVERLAY = 2px`：命令面板、存档浮层、危险操作确认弹窗（辅以 2px 硬边框 + 克制硬偏移或极短阴影）。
- **阴影纪律**：默认容器**零阴影**，靠 1px 直线分隔与实色阶差（`Canvas` → `Surface` → `Surface Alt`）建立层次；仅浮层（`Ctrl+K`、存档选择浮层、确认弹窗）保留克制单层投影。

---

## 4. 九页专属布局与交互对齐规范

> **旧版冗余视图清理决定**：全面移除百科的旧版 `Cards` 视图、角色标记的旧版 `角色档案` 卡片视图、成就页的旧版 `ach_cards` 卡片视图，彻底根治重复维护与圆角卡片堆砌。

### 4.1 `01` 总览（Overview）— 激进编辑式主屏（Editorial Composition）
- **现有模块**：`ui.rs::render_overview`、`views/pages.rs::overview_progress`、`views/history.rs`
- **v2.0 布局**：
  - **主视觉锚点（Hero Anchor）**：左上/首屏非对称编辑块呈现 **56–64px 超大存档总完成度百分比** + Dead God 达成状态条 + 存档身份标牌（版本号/槽位/最近同步时间）+ 右上节制斜切色块（`DiagonalAccent`）。
  - **紧凑横向进度带**：成就 / 道具图鉴 / 角色标记 / 挑战 四项单行硬边指标带，点击直达对应页。
  - **非对称分析双栏（62% / 38%）**：左栏为品质分布（Q0–Q4 实色分段条）+ 缺失关键项目摘要；右栏为「下一局高收益推荐」决策卡片直通区。
  - **活动时间线 + 紧凑统计矩阵**：底部双栏呈现近期存档变化时间线（点击展开内联视图而非弹窗）与核心计数器等宽矩阵，兼容现有 Recaps 横幅与 PNG 战报导出。

### 4.2 `02` 百科全书（Encyclopedia）— 面向对象索引台（Object-Oriented Index）
- **现有模块**：`ui.rs::render_items`、`views/pages.rs::item_index`、`views/studio.rs::{render_book, render_finder}`、`views/unlockables.rs`、`views/farming.rs`
- **收口后统一结构**：
  - **顶部双控条**：左侧为**内容域切换**（`道具图鉴 717` / `分类百科 1,112` / `解锁物` / `刷图指南` / `本地识图`），右侧为**视图形态切换**（一期：`矩阵 Matrix` / `索引 Index`；二期预留入口：`对比 Compare` / `关系 Relationship`）+ 搜索框（`/` 聚焦）+ 品质/五态筛选条。
  - **主体区（`h_resizable` 分栏）**：左侧高密度像素图标矩阵（严格保留原版像素清晰缩放，硬边 2px 框 + 品质底线色条）或紧凑瑞士索引表；右侧接入 `gpui_kit::component::resizable` 实现**可拖拽调宽、可 `[` / `]` 折叠的上下文 Inspector**。
  - **三层检视模型（严禁普通浏览居中弹窗）**：
    1. **Level 1 快速预览（Quick Preview）**：悬停或键盘/手柄聚焦条目时，在底部/邻近浮出轻量信息条（名称、ID、品质、收集态、一句话核心效果）。
    2. **Level 2 上下文 Inspector**：单击选中后在右侧固定检视（身份、像素图、品质、收集态、核心效果、解锁前置、Q3/Q4 机制详解、关联组合、快捷操作如「加入对比 / 定位所属成就 / 加入工坊草稿」）。
    3. **Level 3 完整对象视图（Full Object View）**：点击 Inspector 顶部的「展开完整档案」或按 `Enter`，**内联接管当前工作区**展示全宽双栏编辑档案（顶部固定硬边面包屑 + `Esc` 秒退回列表，保留原滚动位置），彻底废弃 `render_item_detail_modal` 居中弹窗。

### 4.3 `03` 存档工坊（Save Workshop）— 事务型工作台（Transactional Workspace）
- **现有模块**：`views/workshop.rs`、`views/workbench.rs`、`views/sheet.rs`
- **v2.0 布局**：
  - **硬边子模式条**：`事件计数` / `成就开关` / `道具图鉴` / `挑战状态` / `角色标记` / `怪物与扩展` / `模板与诊断` / `备份与快照` / `双档对比` —— **各数据域保持专属交互形态**（计数用冻结表头行内表格 + 批量填充，成就/道具/挑战用高密度三态/布尔索引，标记复用矩阵交互，备份与快照用时间机器列表，双档对比用左右差异对照栏）。
  - **变更高亮统一**：任何已被修改的单元格统一呈现「Signal Orange 左竖条 + 浅橙底 + 原值 → 目标值」对比标记。
  - **底栏直连 L4 全局事务条**：验证 → 自动备份 → 写入 → 写后读回校验 → 一键回滚全流程可视化。**仅在最终确认写入、恢复备份、清空存档等破坏性/阻塞操作时允许使用居中确认弹窗。**

### 4.4 `04` 道具实验室（Item Laboratory）— 12 工具 · 4 大仪器原型（Instrument Interface）
- **现有模块**：`views/studio.rs::render_lab`、`isaac-atlas-core/src/{mechanics.rs, library.rs}`（共 12 个工具：`0..=11`，公式零修改）
- **输入层分域升级**：
  - 左侧固定工具目录（按 4 类仪器分组编号）+ 右侧「参数台 + 仪器结果区」；
  - **7 个数值计算器**（`0 伤害`、`1 射速`、`2 幸运触发`、`3 交易房概率`、`4 星象房概率`、`5 献祭房收益`、`6 主动充能`）：提供结构化参数台（数值框 / 步进器 / 开关 / 从当前对局导入），自动拼装参数调用既有 core 公式；折叠区保留“专家快捷参数串”输入框以兼容复制粘贴。
  - **5 个查询与模拟工具**（`7 降级骰`、`8 合成袋`、`9 道具池`、`10 套装模拟`、`11 组合查询`）：提供对象选择器、池/品质过滤条与交互式关联结果。
- **4 大纯 GPUI 原生仪器可视化原型（零新增图表 crate）**：
  1. **公式控制台（Formula Console）**：适用 `伤害计算`、`射速计算`、`降级骰` —— 展示步骤拆解链（基础值 → 乘区 → 加区 → 最终值）+ 44px 超大最终读数 + 软/硬上限刻度条。
  2. **概率与期望分布柱（Distribution & EV Instrument）**：适用 `幸运触发率`、`交易房概率`、`星象房概率`、`献祭房收益` —— 用纯 GPUI `div()` 横向/纵向硬边阶梯柱图呈现各档概率分布、阈值刻度与期望值标注。
  3. **组合与道具池矩阵（Matrix & Pool Explorer）**：适用 `组合查询`、`道具池`、`合成袋`、`套装模拟` —— 呈现像素图标关系矩阵、池权重分布条与可点击跳转百科的关联节点。
  4. **充能与状态仪表（State Gauge）**：适用 `主动充能` —— 呈现硬边分段充能电池格、充能溢出指示与特殊道具修正说明。

### 4.5 `05` 角色标记（Character Marks）— 通关矩阵交互台（Matrix Interaction）
- **现有模块**：`views/pages.rs::character_matrix`（废弃旧版 `render_characters` 卡片视图）
- **v2.0 布局**：
  - 顶部紧凑筛选与批量工具带：`全部 34` / `表人物 17` / `里人物 17`、完成度等宽计数、批量操作（`全困难` / `全普通` / `清除` / `联动缺失奖励`）。
  - 主区为 **34 角色 × 12 通关目标** 硬边矩阵（像素头像 + 角色进度条 + `未达成 / 普通 / 困难` 强对比色码格，支持勾选多行批量改写与单元格单点循环）。
  - 右侧接入可折叠/调宽的 `h_resizable` 角色 Inspector，显示当前角色缺失标记、关联成就与解锁道具预览（点击直达百科/成就）。

### 4.6 `06` 成就与挑战（Achievements & Challenges）— 四级结构化解锁链（Progression Graph）
- **现有模块**：`views/pages.rs::achievement_index`、`views/challenges.rs`（废弃旧版 `ach_cards` 视图）
- **因地制宜的 Progression Graph 方案**（零修改 `AchievementDef` 数据源，复用 `goal_wizard.rs::resolve_goal_chain` 与核心交叉索引）：
  - 顶部切换 `成就解锁链（641）` / `挑战目录（45）` + 来源分面筛选（全部 / 角色标记 / 挑战奖励 / 道具 / 消耗品饰品 / 其他）+ 状态筛选。
  - 左侧高密度瑞士目录（编号、图标、名称、状态块、勾选批量写入草稿）；
  - 右侧 `h_resizable` 面板展示 **四级结构化解锁链**：
    ```text
    [① 前置条件/角色解锁] ──▶ [② 目标动作（角色×Boss / 挑战 / 计数）] ──▶ [③ 当前成就 #ID] ──▶ [④ 解锁奖励（道具/饰品/机制）]
    ```
    每一级节点均标明当前存档达成态（已达成绿 / 待完成橙 / 前置未锁灰），支持点击任意节点直接跳转到对应角色、挑战或百科对象。

### 4.7 `07` 下一局推荐（Next Run）— 决策对照台（Decision Interface）
- **现有模块**：`ui.rs::render_planner`、`views/goal_wizard.rs`
- **v2.0 布局**：
  - 双模式硬边切换：`策略路线对照（5 策略）` / `目标向导（Goal Wizard + HUD 钉选）`。
  - 策略页左侧为 5 策略对照条与候选推荐列表（标明收益权重、预计解锁数、Q4/Q3 价值）；右侧为高结构化**单局作战简报**：推荐角色大头像 + 必打路线节点序列 + 备选支线目标 + 本局预计产出奖励矩阵 + 一键钉选至游戏内 HUD。

### 4.8 `08` 对局战史（Run History）— 时间线与事件日志台（Timeline & Event Log）
- **现有模块**：`views/run_history.rs`、`run_summary_card.rs`
- **v2.0 布局**：
  - 顶部紧凑 4 项战绩 KPI 带（总对局 / 胜率 / 平均耗时 / 首亮贡献，纯等宽数字 + 硬边竖线分隔，去四列圆角卡）。
  - 左侧筛选与对局事件流（种子/角色/道具/Boss 检索、胜负/重开筛选、`<2min` 速重开过滤）；一期预留「加入对比」复选槽位，二期启用 **双局/多局并排属性与构筑对比视图**。
  - 右侧战报阅读区：终局属性 6 列（宽屏）/ 3 列（窄屏）等宽矩阵 + 像素构筑墙 + 逐层楼层时间线（进入时间、首领击杀、关键拾取）+ 对齐 v2.0 色板的 PNG 战报导出。

### 4.9 `09` 数据与设置（Settings）— 可预测分区设置台
- **现有模块**：`ui.rs::render_settings`、`views/updater_panel.rs`
- **v2.0 布局**：
  - 保持经典稳定的左侧 7 分区直边导航 + 右侧独立滚动内容区（不追求视觉花哨，发现性第一）。
  - 新增/补全设置项：
    - **0 外观与导航**：导航模式（默认 `水平顶栏` / 兼容 `左侧边栏`）、4 套硬边主题实时预览、**减少动态（Reduced Motion，默认跟随系统 `SPI_GETCLIENTAREAANIMATION`，支持手动覆盖）**。
    - 保留其余 6 分区（游戏与模组 / 版本与更新 / 本机环境 / 存档校验 / 备份与监听 / 隐私与来源），全面替换为硬边表单控件。

---

## 5. 三层组件架构与代码模块落位

在 `crates/isaac-atlas-desktop/src/` 下新增独立设计系统模块 `src/design/`，彻底隔离视觉系统与业务状态，**绝不创建万能 `Card` 组件强套全站**：

```text
crates/isaac-atlas-desktop/src/
├── design/
│   ├── mod.rs              # 统一导出与 ThemeContext
│   ├── tokens.rs           # 四套主题实色 Palette、Spacing、Radius、Typography、Borders、FocusRing
│   ├── foundation.rs       # 基础组件：Typography, Divider, IconFrame, StatusBadge, Tooltip, HardInput, ShortcutHint, ProgressStrip
│   ├── functional.rs       # 功能组件：ItemCell, CharacterTile, DataRow, ResizableInspector, DiffViewer, TimelineRow, ParameterField, ResultBlock
│   ├── editorial.rs        # 编辑组件：DisplayHeading, SectionMarker, OversizedMetric, GraphicDivider, DiagonalAccent(静态受控), EditorialBlock, IndexNumber
│   ├── command_palette.rs  # 全局 Ctrl+K 命令面板（基于 gpui_kit::component::command）
│   └── motion.rs           # 升级版动效模块（整合 gpui_base::reduce_motion 与 EffectTransition）
├── style.rs                # 薄兼容层，逐步委托至 design::tokens
└── views/                  # 各页面按 Phase 渐进迁移，逐步瘦身 ui.rs（现 432 KB）
```

---

## 6. 交互状态、键盘快捷键、手柄统一焦点与 `Ctrl+K`

### 6.1 九种统一交互状态

| 状态 | 视觉规范（硬边高对比） |
|---|---|
| `Default` | 实色 `Surface` + 1px `Border Hairline` |
| `Hover` | 轻微色阶抬升至 `Surface Alt` + 边框加深（100–140ms 或瞬时） |
| `Selected` | 2px 强调色左竖条或底线 + 极淡强调色实底 |
| `Focused`（**键盘与手柄统一**） | **2px 高对比硬边外框**（亮色用 Ink/Signal Orange，暗色用高饱和 Accent），保证 `gamepad.rs` 与 Tab/方向键焦点一目了然 |
| `Modified` | 左侧 3px Signal Orange 竖条 + 数值变更箭头（`旧 → 新`） |
| `Locked` | 降低饱和度 + 斜线/锁标识 + 明确锁定原因说明 |
| `Disabled` | 45% 文字不透明度 + 虚/淡边框 + 禁止交互指针 |
| `Loading` | 硬边线性进度条 / 骨架实色块（非旋转圈堆砌） |
| `Error` | 2px Danger 边框 + 实色 Danger 浅底 + 可操作恢复提示 |

### 6.2 全局命令中枢（`Ctrl+K`）与高频快捷键

接入 GPUI `bind_keys` / `on_key_down` 与 `gpui_kit::component::command`：

- **`Ctrl+K`**：唤出全局命令面板，支持模糊检索与直达：
  - 717 件道具（直达百科并选中 Inspector）
  - 641 项成就 / 45 项挑战 / 34 名角色
  - 9 个主页面快速切换（支持输入 `01`–`09` 或中文/拼音关键词）
  - 工作站动作命令：切换 4 套主题、打开本地识图（`finder.rs`）、立即创建存档备份、打开提交差异预览、切换导航布局、切换减少动态。
- **全局高频快捷键**：
  - `/`：聚焦当前页面主搜索框
  - `Esc`：逐层退出（命令面板 → 确认弹窗 → 完整对象视图 → 清除选择/筛选）
  - `Ctrl+S`：有待提交改动时打开差异预览与写入确认
  - `[` / `]`：折叠或展开当前页面右侧 Inspector
  - `Alt+1` .. `Alt+9`：快速切换 `01`–`09` 页面（避免与输入框数字冲突）

---

## 7. GPUI 动效规范与 60fps 性能红线

充分利用 `gpui-kit = 1.0.0` 内置能力，同时死守桌面端 60fps 零重排底线：

- **时长标尺**：Micro `100–140ms` · Standard `160–220ms` · Transition `220–260ms`（严格控制在 260ms 内，绝不阻断操作）。
- **允许动效的白名单（仅单点视觉锚点）**：
  1. 页面切换时主标题/主锚点块的轻量方向揭示（`EffectTransition::slide_y` + `fade`，160–220ms）；
  2. `Ctrl+K` 命令面板与确认弹窗的快显（120–140ms）；
  3. Inspector 展开/折叠过渡（180–220ms）；
  4. 总览主完成度百分比与实验室主结果读数的短时数字跳变（220–260ms）。
- **绝对禁止的性能红线**：
  - **严禁**对 717 道具网格、34×12 角色矩阵、641 成就列表、工坊数据行使用逐项 `with_animation` 错峰动画（杜绝 Taffy 每帧重排风暴）。
  - **严禁**每帧动态重建大量 `PathBuilder`：斜切装饰 `DiagonalAccent` 使用静态边界绘制，且**单个视口内并发 Canvas/PathBuilder 实例严格 ≤ 4 个**。
- **减少动态（Reduced Motion）**：
  - 启动时绑定 `gpui_base::reduce_motion` 读取 Windows 系统设置（`SPI_GETCLIENTAREAANIMATION`），并在 `AppPreferences` 中持久化用户覆盖项；开启后所有过渡瞬间归零（0ms）。

---

## 8. 桌面响应式断点与既有特色对齐

| 视口宽度 | 布局策略 |
|---|---|
| **`≥ 1440px`（设计基准）** | 完整水平顶栏 + 主工作区 + 默认展开的可调宽右侧 Inspector（默认 360–420px）+ 6 列终局属性矩阵 |
| **`1280px – 1439px`（标准桌面）** | 顶栏紧凑间距（隐藏长副标保留编号+标题）+ Inspector 默认 320–360px 可调宽 + 矩阵列数自适应 |
| **`900px – 1279px`（窄窗兼容）** | 保持 `min_size = 900×620` 可用；`< 1180px` 时 Inspector 默认自动折叠（点击条目按需滑出/展开），终局属性自动折行 3 列，楼层记录逐层纵向排布 |

### 既有特色能力对齐清单
1. **手柄导航（`gamepad.rs`）**：所有可交互组件共享同一套 `Focused` 硬边焦点框；`Ctrl+K` 与三层检视（含 `Esc`/B 键逐层返回）均可由手柄按键完整驱动。
2. **本地识图（`finder.rs`）**：收口为百科全书一级内容域之一，并注册进 `Ctrl+K` 快捷命令；识别结果列表复用百科 `ItemCell` 与右侧 Inspector。
3. **战报 PNG 导出与 HUD 联动（`recap_card.rs` / `run_summary_card.rs`）**：保留全部导出与 Lua HUD 同步逻辑，将生成卡片的色板、标题字阶与硬边分隔线同步对齐 v2.0 档案纸/四主题语义色。

---

## 9. 工程红线与验收标准

### 不可触碰边界
- **不修改** `crates/isaac-atlas-core` 中的存档二进制结构、CRC/校验、解析器、备份/恢复机制、图鉴数据源、成就解锁逻辑与实验室计算公式（仅允许在 `preferences.rs` 增量追加 `reduce_motion` 等纯 UI 偏好字段并保持向后反序列化兼容）。
- **不引入**重型第三方图表或 WebView 依赖，保持离线构建与便携包轻量特性（总 ZIP 增幅 ≤ 1.5 MB）。
- **不使用** GPT 模型参与后续开发或评审。

### 单页验收九条门禁
1. 清晰信息层级与强字阶对比；
2. 鲜明的 Radical Editorial 品牌辨识度（无 SaaS 模板感、无圆角卡片嵌套）；
3. 高信息密度且无视觉噪音；
4. 高效对象发现与上下文操作（含键盘/手柄焦点与 `Esc` 退层）；
5. 九态交互完整一致；
6. 存档读写、校验、备份与回滚零回归；
7. 符合该页专属空间构图（非千篇一律布局）；
8. 1440px / 1280px / 900px 三档窗口均无截断与重叠；
9. `cargo test` 全部通过且实机 60fps 滚动流畅。

---

# Part II：分阶段改造蓝图（Phased Migration Blueprint）

> 推进节奏：**底座先行 → 门面与高频核心 → 全量六页升级 → 高阶扩展与实机验收**。  
> 每一阶段结束均执行编译、核心+桌面测试、以及实机截图目检，确认无回归后再进入下一阶段。

## Phase 1：设计底座 + 全局框架 + 三大重点页（总览 / 百科 / 工坊）

### 1.1 设计底座与资源准备
- **新增文件**：
  - `crates/isaac-atlas-desktop/assets/fonts/`：放入精简版 `Inter` + `IBM Plex Mono`（总计 < 1 MB）并在 `src/main.rs` 注册 `cx.text_system().add_fonts(...)`。
  - `crates/isaac-atlas-desktop/src/design/{mod,tokens,foundation,functional,editorial,motion,command_palette}.rs`。
- **增量改动**：
  - `src/style.rs`：接入 `design::tokens`，四套主题全面切为硬边实色高对比色板。
  - `src/theme_art.rs`：将 `render_theme_backdrop` 纹理底板不透明度降至 `0.06–0.12`，水印降至 `0.06–0.08`。
  - `crates/isaac-atlas-core/src/preferences.rs`：新增可选 `reduce_motion: Option<bool>`（`#[serde(default)]` 保证旧配置 100% 兼容），`design::motion` 对接 `gpui_base::reduce_motion`。

### 1.2 全局四层框架升级
- **目标文件**：`src/app_state.rs`、`src/ui.rs`
- **关键改动**：
  - `NavLayout` 默认切换为硬边瑞士水平顶栏（保留 `Sidebar` 作为设置页兼容选项并同步硬边化）。
  - 落地 **L4 跨页全局底部事务条**：统一展示 `editor_patch` 跨页待提交改动、差异预览、校验、备份写入与回滚入口。
  - 接入全局键盘事件（`bind_keys` / `on_key_down`）与 **`Ctrl+K` 命令面板**（基于 `gpui_kit::component::command`），打通道具/成就/角色/页面/主题/识图/备份检索与执行。
  - 统一键盘与 `gamepad.rs` 硬边高对比焦点框样式。

### 1.3 Phase 1 三大重点页重构
1. **`01` 总览（`ui.rs::render_overview` + `views/pages.rs::overview_progress` + `views/history.rs`）**：
   - 重构为 Editorial Composition（64px 超大完成度锚点 + 受控 `DiagonalAccent` + 横向进度带 + 非对称分析/推荐双栏 + 内联时间线，移除 `render_timeline_modal` 普通浏览弹窗）。
2. **`02` 百科全书（`ui.rs::render_items` + `views/pages.rs::item_index` + `views/studio.rs::{render_book,render_finder}` + `views/unlockables.rs` + `views/farming.rs`）**：
   - 清理旧版 `Cards` 视图，统一「5 内容域 × 矩阵/索引视图（预留对比/关系槽位）」。
   - 右侧 Inspector 升级为 `gpui_kit::component::resizable`（`h_resizable`）可拖拽调宽 + `[` / `]` 折叠。
   - 落地 **三层检视模型**（快速预览条 → Inspector → 工作区内联完整档案视图），废弃 `render_item_detail_modal` 居中弹窗。
3. **`03` 存档工坊（`views/workshop.rs` + `views/workbench.rs` + `views/sheet.rs`）**：
   - 全面硬边化去圆角，各子模式保留专属数据交互，统一变更单元格高亮并全面对接 L4 全局底部事务条。

### Phase 1 验收门禁
- 核心与桌面测试全绿（`cargo test` 0 失败）；
- 便携包体积增量验证（含内嵌字体后增幅 ≤ 1.5 MB）；
- 实机操作合成存档完成「跨页修改 → 全局事务条预览 → 写入 → 自动备份 → 读回校验」闭环；
- 1440px / 1280px / 900px 实机截图核查：顶栏、Ctrl+K、总览、百科三层检视、工坊事务条均无溢出或截断。

---

## Phase 2：其余六页全面升级（实验室 / 角色 / 成就 / 推荐 / 战史 / 设置）

1. **`04` 道具实验室（`views/studio.rs::render_lab`）**：
   - 为 7 个数值计算器构建结构化参数台（底层直调既有 core 公式 + 折叠快捷参数串），为 5 个查询/模拟工具构建对象选择器与关系视图；
   - 落地 **4 大纯 GPUI 原生仪器原型**（公式控制台 / 概率与期望分布柱 / 组合与道具池矩阵 / 充能状态仪表）。
2. **`05` 角色标记（`views/pages.rs::character_matrix`）**：
   - 移除旧版 `render_characters` 卡片视图；矩阵单元格与表头全面硬边化，接入 `h_resizable` 可折叠角色 Inspector，所有批量与单格改动直连 L4 全局事务条。
3. **`06` 成就与挑战（`views/pages.rs::achievement_index` + `views/challenges.rs`）**：
   - 移除旧版 `ach_cards` 卡片视图；落地右侧 **四级结构化解锁链**（复用 `goal_wizard.rs::resolve_goal_chain` 与核心关联），节点可点击跳转，勾选修改直连 L4 全局事务条。
4. **`07` 下一局推荐（`ui.rs::render_planner` + `views/goal_wizard.rs`）**：
   - 升级为硬边决策对照台（5 策略对照条 + 作战简报 + 目标向导依赖步骤链 + HUD 钉选状态条）。
5. **`08` 对局战史（`views/run_history.rs` + `run_summary_card.rs`）**：
   - 顶部四卡改为硬边紧凑 KPI 带，预留多局对比勾选槽位；终局属性（宽 6 列 / 窄 3 列）、构筑墙与楼层时间线全面对齐 v2.0 排版；同步更新 `recap_card.rs` / `run_summary_card.rs` 导出色板。
6. **`09` 数据与设置（`ui.rs::render_settings` + `views/updater_panel.rs`）**：
   - 保持 7 分区直边可预测布局；在「0 外观与导航」落地「减少动态」开关、新水平顶栏/侧栏切换与 4 套硬边主题预览卡片。

### Phase 2 验收门禁
- 12 个实验室工具输入输出与 `isaac-atlas-core` 单元测试 100% 数值一致；
- 角色标记/成就批量修改经由全局事务条提交并读回校验通过；
- 全 9 页 1440px / 1280px / 900px 视觉一致性与四主题（羊皮纸/天使房/恶魔房/曜石暗夜）对比度核查通过。

---

## Phase 3：高阶扩展视图、单点动效精调与 v2.0 正式交付

1. **百科高阶视图**：
   - **对比视图（Compare View）**：支持从矩阵/索引/Inspector 添加 2–4 件道具并排对比品质、属性修正、机制细节与道具池。
   - **关系视图（Relationship View）**：基于现有 54 组道具组合与 `item_research` / 套装关联数据，呈现选中道具的一跳协同/套装关系图阵。
2. **战史多局对比（Multi-Run Comparison）**：
   - 激活 Phase 2 预留的对局勾选槽，支持 2–3 局并排对比终局属性差值、耗时、楼层节奏与核心构筑差异。
3. **Kinetic Editorial 单点动效精调**：
   - 严格在性能红线内落位切页主头揭示、Inspector 滑移、核心完成度/计算读数跳变；逐项验证「减少动态」开启后 0ms 瞬切。
4. **v2.0 全量回归与打包交付**：
   - 跑通核心单元/集成测试 + 桌面测试 + 合成档写入回滚测试 + 全 9 页及高阶视图实机截图画廊 + 便携包与冷更新清单校验。

---

## 附：风险与缓解矩阵

| 风险点 | 影响 | 缓解策略 |
|---|---|---|
| `ui.rs`（432 KB）过胖导致迁移冲突 | 修改难定位、易引入回归 | 新组件统一落位 `src/design/`，按 Phase 逐页将 `ui.rs` 中页面渲染抽离至 `src/views/`，绝不全量重写 |
| GPUI 无 CSS `transform/skew` 导致滥用 `PathBuilder` 掉帧 | 滚动卡顿、偏离 60fps | 严控单视口静态 `DiagonalAccent` ≤ 4 处，网格与表格 100% 纯 `div()` 布局且零多卡动画 |
| 4 套主题实色化后暗色/浅色局部对比度不足 | 文本可读性下降 | 每阶段对全部 4 套主题做自动化截图与 WCAG 对比度复检，正文辅字与 Stone 边框色分离 |
| 实验室结构化表单与既有公式参数映射漂移 | 计算结果回归 | 所有结构化输入统一序列化为原有 `lab_input` 参数或直调同一 core 纯函数，复用核心计算单测防回归 |
| 跨页全局事务条引发切换存档误提交 | 写入错误槽位 | 切档沿用强制拦截逻辑（提示未提交草稿，切换后自动清空选中态与草稿），写入前强制差异预览与自动备份 |
