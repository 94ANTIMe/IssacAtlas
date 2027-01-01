# IsaacAtlas Journal (MotionHarness)

以 **Motion Journal** 视觉语言为 IsaacAtlas 制作的 13 秒发布短片：3 页编辑部风格跨页，通过 12 片百叶窗式 3D 翻页依次展开。

- 风格参考模板：<https://motionharness.top/templates/t/dbKmJc4X/?version=1>（Motion Hub `dbKmJc4X` · BlindsSlice）
- 工程类型：MotionHarness Standard（`mh new` 新建，纯 DOM/CSS 3D，可编辑参数，无外部依赖）
- 成片：1920×1080 · 30fps · 13.0s · H.264 MP4（无音轨）

## 从参考模板提炼的风格

| 维度 | 提炼要点 |
| --- | --- |
| 色彩与表面 | 暖纸底 `#f3eee4` + 墨黑 `#17130f` + 朱红强调 `#e5432d` + 奶油白 `#fffaf3`；共享 6% overlay 动态纸纹颗粒与 0.2 强度暖色暗角 |
| 字体气质 | 无衬线粗字重；400px / 850 巨字紧收字距（-0.065em）配朱红句点；正文 52px / 560；章节眉题 28px / 800 加宽字距；页码、期号用等宽字体 |
| 版式与层级 | 12 栏瑞士网格（每栏 160px，发丝分隔线即百叶窗叶片）；左右 96px 页边；刊头字标 + 刊名 + 期号；右上第 8–12 栏放章节与正文；左下巨字；右下页码；顶部 2px 横线 |
| 标志性动效 | 12 根 160px 竖条绕自身竖轴 `rotateY 0→180°` 翻面，1900px 共享透视；叶片是双面纸页（正面 A 页切片 / 背面 B 页切片，backface hidden），叶后露出暗槽；`t^0.78` 错峰（前疏后密）；阻尼 13 / 刚度 75 的欠阻尼弹簧（约 5° 过冲回弹）；受光侧按 `sin θ` 变暗、约 35° 时掠过一道高光、叶缘细亮线；波期间镜头轻推 1.4%；最后一叶收敛后摘除 3D 罩，整页直出，顶部横线用 snappy ease 重新画出 |
| 节奏 | 页 A 停留 → 百叶窗 A→B（约 2.6s）→ 红色页 B 停留 → 百叶窗 B→C → 纸色页 C 长停留收尾 |

## 本片内容（3 页）

1. **Chapter 01 — 只读存档** / 巨字 `Read`  
   打开存档，先看清缺口。717 件道具、641 项成就，34 名角色，一页对账。
2. **Chapter 02 — 目标反查** / 朱红整版 + 巨字 `Plan`  
   想拿哪件道具？从目标倒推前置步骤，把下一局安排明白。
3. **Chapter 03 — 离线百科** / 巨字 `Atlas`  
   中英文检索、筛选与试算，九个工作区，一个便携包。IsaacAtlas 1.0 · 离线可用。

## 可编辑参数（`mh.json`）

`brand`、`masthead`、`issue`、`chapterA/B/C`、`wordA/B/C`、`bodyA/B/C`、`accent`、`paper`。  
巨字末尾的句点由场景自动绘制为强调色圆点，参数里无需输入句点。

## 时间线（30fps）

- `0.0–1.8s` 页 A 停留（镜头缓推）
- `1.8s` 第一波百叶窗启动（24 帧预备 + 28 帧错峰 + 弹簧回稳，约 4.43s 摘罩）
- `4.43–6.63s` 红色页 B 停留，顶部横线重画
- `6.63s` 第二波百叶窗启动（约 9.27s 摘罩）
- `9.27–13.0s` 纸色页 C 停留收尾

## 命令

```powershell
mh preview --times '[0.5,3.1,4.8,8.4,10.5]' --contact-sheet --output-dir .tmp/previews/check
mh render dist/isaac-atlas-journal-1080p.mp4
mh pack .tmp/IsaacAtlas-Journal.vmg
mh open
```

## 交付物（位于仓库 `dist/isaac-atlas-journal/`，便携包内同名）

- `isaac-atlas-journal-1080p.mp4`：成片（1920×1080 · 30fps · 13s · H.264）
- `isaac-atlas-journal-poster.png`：第 3 页封面帧
- `preview-contact-sheet.png`：成片抽帧总览
- `IsaacAtlas-Journal.vmg`：MotionHarness 可继续编辑的工程包（`mh unpack` 解包）
- `IsaacAtlas-Journal-portable.zip`：便携交付包（成片 + 封面 + 抽帧图 + 工程包 + 源码 + 说明）
