# 版权、数据来源与分享声明

## 1. 本工具代码
IsaacAtlas 的原创 Rust / Python / PowerShell 源代码按 MIT 协议提供。

## 2. 游戏美术与本地资源
《以撒的结合》（*The Binding of Isaac*）及其 DLC 的道具图标、角色名称、成就机制等著作权归原作者 Edmund McMillen / Nicalis 及相关权利方所有。
- 本工具优先读取玩家本机已安装游戏目录中的资源文件。
- **便携分享包不附带任何游戏图标资源或玩家本机的图标缓存目录（`icons/`），也不包含 `data/synced_catalog.json` 与本机偏好文件 `preferences.json`**。
- 当本机缺图时，界面使用道具中文名称与编号占位（如 `谷底石 (C562)`）。

## 3. 灰机 Wiki 内容与授权区分
根据 [灰机 Wiki 著作权声明和分享协议](https://isaac.huijiwiki.com/wiki/Project:著作权声明和分享协议)：
- 游戏内原始素材的著作权归游戏开发商/发行商所有。
- 站内编辑编写的中文文本、表格整理与说明内容遵循灰机 Wiki 对应的署名与分享协议要求。
- 本项目的公开资料库中每条数据均在 `sources` 字段保留来源链接（如 `https://isaac.huijiwiki.com/wiki/C562`、`https://isaac.huijiwiki.com/wiki/成就/433`、`https://repentogon.com/enums/Achievement.html`），并标明核实状态。

## 4. 隐私与分享包约束
- 本工具只读解析玩家选中的存档副本，**不修改游戏文件、不修改原存档、不上传任何存档数据、Steam ID 或解锁进度**。
- 手动点击“一键补全缺失图标”时，请求清单严格仅按“全库资源缺口”生成，与玩家存档进度完全无关。
- 分享包严格排除：任何 `.dat` 存档文件、Steam 账号信息、`preferences.json` 本机偏好、`data/synced_catalog.json` 玩家同步缓存及玩家图标缓存目录（`icons/`）。
