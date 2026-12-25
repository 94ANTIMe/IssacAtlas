//! 存档工作台。所有批量操作只编辑草稿，写出一律核对目标和预览。
use crate::{app_state::WorkshopSubTab, platform, style::Palette, ui::AtlasApp, views::studio::*};
use gpui_kit::{prelude::*, *};
use isaac_atlas_core::{
    library::book, save_editor::pin_backup, workbench::*, MarkCompletion, MarkKind, CHALLENGES,
};
use std::{collections::BTreeMap, fs};

impl AtlasApp {
    fn changed_draft(&mut self) {
        self.state.pending_write = None;
        self.studio.preview_page = 0;
        self.state.editor_feedback = Some((
            true,
            format!(
                "已暂存 {} 项，可在上方逐项移除。",
                self.state.editor_patch.change_count()
            ),
        ));
    }
    fn load_template(&mut self) -> Result<(), String> {
        if !self.state.editor_patch.is_empty() {
            return Err("请先导出或清空当前草稿，再载入模板".into());
        }
        let Some(path) =
            platform::pick_file_with_filter_via_powershell("选择存档编辑模板", "JSON 模板|*.json")?
        else {
            return Ok(());
        };
        let snap = self.state.active_snapshot.as_ref().ok_or("请载入存档")?;
        if fs::metadata(&path).map_err(|e| e.to_string())?.len() > 2_000_000 {
            return Err("模板超过 2 MB".into());
        }
        let data = fs::read_to_string(path).map_err(|e| e.to_string())?;
        self.state.editor_patch = SaveTemplate::decode(data.trim_start_matches('\u{feff}'), snap)
            .map_err(|e| e.to_string())?;
        self.state.merge_draft = false;
        self.changed_draft();
        Ok(())
    }
    fn export_template(&mut self) -> Result<(), String> {
        let folder = self.state.prefs_path.with_file_name("templates");
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let path = folder.join(format!("Atlas-{id}.json"));
        let data = SaveTemplate::encode(&self.state.editor_patch).map_err(|e| e.to_string())?;
        replace_verified(&path, data.as_bytes(), Some("")).map_err(|e| e.to_string())?;
        self.state.editor_feedback = Some((
            true,
            format!("已保存模板，可在文件夹中重命名 · {}", path.display()),
        ));
        platform::open_external(&folder.to_string_lossy());
        Ok(())
    }
    pub fn draft_panel(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(snap) = &self.state.active_snapshot else {
            return div().into_any_element();
        };
        if !snap.layout.writable() {
            return panel(p)
                .child(heading(p, "此存档仅供阅读"))
                .child(label(
                    p,
                    "当前版本可分析此布局，写入仅支持已核实的忏悔+ 布局。",
                ))
                .into_any_element();
        }
        let patch = &self.state.editor_patch;
        if patch.is_empty() && self.state.workshop_tab != WorkshopSubTab::Editor {
            return div().into_any_element();
        }
        let mut boxx = panel(p);
        if self.state.workshop_tab == WorkshopSubTab::Editor {
            let mut line = row().child(heading(p, "编辑模板"));
            for (q, name) in [(4, "解锁四级"), (3, "解锁三级以上"), (0, "点亮全图鉴")]
            {
                line = line.child(act(
                    p,
                    cx,
                    format!("preset-{q}"),
                    name,
                    false,
                    move |a, _, _| {
                        let ids = a
                            .state
                            .catalog
                            .items
                            .iter()
                            .filter(|it| it.quality_rep_plus.or(it.quality_rep).unwrap_or(0) >= q)
                            .map(|it| it.id)
                            .collect::<Vec<_>>();
                        a.stage(&ids, if q == 0 { 2 } else { 0 });
                    },
                ));
            }
            line = line
                .child(act(
                    p,
                    cx,
                    "preset-ch",
                    "挑战与奖励",
                    false,
                    |a, _, _| {
                        for ch in CHALLENGES {
                            a.state
                                .editor_patch
                                .completed_challenges
                                .insert(ch.id, true);
                            if let Some(k) = ch.achievement_id {
                                a.state.editor_patch.achievements.insert(k, true);
                            }
                        }
                        a.changed_draft();
                    },
                ))
                .child(act(
                    p,
                    cx,
                    "preset-unmark",
                    "重置离线标记",
                    false,
                    |a, _, _| {
                        for cid in 0..34 {
                            for m in MarkKind::ALL_POST_IT {
                                if a.state
                                    .active_snapshot
                                    .as_ref()
                                    .is_some_and(|s| s.mark_for(cid, m).is_beaten())
                                {
                                    a.state
                                        .editor_patch
                                        .marks
                                        .insert((cid, m), MarkCompletion::NotBeaten);
                                }
                            }
                        }
                        a.changed_draft();
                    },
                ))
                .child(act(
                    p,
                    cx,
                    "preset-import",
                    "导入 JSON",
                    false,
                    |a, _, _| {
                        if let Err(e) = a.load_template() {
                            a.studio_error(e)
                        }
                    },
                ));
            boxx = boxx.child(line);
        }
        if patch.is_empty() {
            return boxx.into_any_element();
        }
        let preview = PatchPreview::build(snap, patch);
        let n = preview.changes.len();
        let page = self.studio.preview_page.min(n.saturating_sub(1) / 6);
        let mut line = row()
            .child(heading(p, format!("待写入 · {n} 项")))
            .child(label(p, format!("第 {} / {} 页", page + 1, n.div_ceil(6))))
            .child(act(
                p,
                cx,
                "draft-back",
                "上一页",
                false,
                move |a, _, _| a.studio.preview_page = page.saturating_sub(1),
            ))
            .child(act(
                p,
                cx,
                "draft-next",
                "下一页",
                false,
                move |a, _, _| a.studio.preview_page = (page + 1).min(n.saturating_sub(1) / 6),
            ))
            .child(act(
                p,
                cx,
                "draft-export",
                "导出模板",
                false,
                |a, _, _| {
                    if let Err(e) = a.export_template() {
                        a.studio_error(e)
                    }
                },
            ))
            .child(act(p, cx, "draft-clear", "清空", false, |a, _, _| {
                a.state.editor_patch.clear();
                a.state.merge_draft = false;
                a.state.pending_write = None;
                a.state.editor_feedback = None;
            }));
        if !self.state.merge_draft {
            line = line.child(act(
                p,
                cx,
                "draft-preview",
                "预览覆盖",
                false,
                |a, _, _| {
                    if let Some(path) = a.state.active_save_path.clone() {
                        a.state
                            .commit_editor_patch_to_path(&path, true, "工作台修改前自动备份");
                    }
                },
            ));
        }
        boxx = boxx.child(line.child(act(
            p,
            cx,
            "draft-save-copy",
            "另存副本",
            true,
            |a, _, cx| a.open_save_as_picker(cx),
        )));
        for i in range(page, n, 6) {
            boxx = boxx.child(
                row()
                    .child(div().flex_1().child(preview.changes[i].clone()))
                    .child(act(
                        p,
                        cx,
                        format!("omit-{i}"),
                        "移除",
                        false,
                        move |a, _, _| {
                            a.state.editor_patch.omit_index(i);
                            a.state.pending_write = None;
                            if a.state.editor_patch.is_empty() {
                                a.state.merge_draft = false;
                            }
                        },
                    )),
            );
        }
        if let Some((path, _, _, copy, hash)) = &self.state.pending_write {
            if copy == patch {
                boxx = boxx
                    .child(heading(
                        p,
                        if hash.is_empty() {
                            "确认创建新文件"
                        } else {
                            "确认备份并替换已有文件"
                        },
                    ))
                    .child(div().text_color(p.danger).child(path.display().to_string()))
                    .child(
                        row()
                            .child(act(
                                p,
                                cx,
                                "draft-write",
                                "确认写入上述文件",
                                true,
                                |a, _, _| a.state.confirm_editor_patch(),
                            ))
                            .child(act(
                                p,
                                cx,
                                "draft-cancel",
                                "返回编辑",
                                false,
                                |a, _, _| {
                                    a.state.pending_write = None;
                                    a.state.editor_feedback = None;
                                },
                            )),
                    );
            }
        }
        boxx.into_any_element()
    }
    pub fn render_studio_workshop(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        match self.state.workshop_tab {
            WorkshopSubTab::Health => self.health_view(p, cx),
            WorkshopSubTab::Archive => self.archive_view(p, cx),
            WorkshopSubTab::Extras => self.extra_view(p, cx),
            _ => self.counters_view(p, cx),
        }
    }
    fn counters_view(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let query = self.studio.query.trim().to_lowercase();
        let entries = counters()
            .iter()
            .filter(|d| {
                format!(
                    "{} {} {} {} {}",
                    d.id,
                    d.group,
                    d.name,
                    d.symbol,
                    if d.editable { "可编辑" } else { "只读" }
                )
                .to_lowercase()
                .contains(&query)
            })
            .collect::<Vec<_>>();
        let mut out=panel(p).child(self.studio_header(p,cx,"事件与解锁进度",entries.len(),12)).child(self.value_bar(p,"自定义数值 · 输入后点击对应行的「暂存」"))
    .child(label(p,"搜索“可编辑”可查看支持修改的事件。标记和捐款请在快捷修改器处理。达到计数后，游戏可能需要再次触发对应事件。"));
        for i in range(self.studio.page, entries.len(), 12) {
            let d = entries[i];
            let k = d.id;
            let current = self
                .state
                .active_snapshot
                .as_ref()
                .and_then(|s| s.event_counters.get(k as usize))
                .copied();
            let value = current.map_or("—".into(), |v| v.to_string());
            let mut line = row()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(170.))
                        .child(format!("#{k}  {}", d.name))
                        .child(label(p, format!("{} · {}", d.group, d.symbol))),
                )
                .child(heading(
                    p,
                    match d.goal {
                        Some(n) => format!("{value} / {n}"),
                        None => value,
                    },
                ));
            if current.is_some() && d.editable {
                line = line.child(act(
                    p,
                    cx,
                    format!("cnt{k}"),
                    "暂存",
                    false,
                    move |a, _, cx| match a.input_value(cx).parse::<u32>() {
                        Ok(v) if v <= i32::MAX as u32 => {
                            a.state.editor_patch.counters.insert(k, v);
                            a.changed_draft();
                        }
                        _ => a.studio_error("请输入非负整数，最大 2147483647"),
                    },
                ));
                if let Some(n) = d.goal {
                    for (title, v) in [("差一次", n.saturating_sub(1)), ("达标", n)] {
                        line = line.child(act(
                            p,
                            cx,
                            format!("cnt{k}-{title}"),
                            title,
                            false,
                            move |a, _, _| {
                                a.state.editor_patch.counters.insert(k, v);
                                a.changed_draft();
                            },
                        ));
                    }
                }
                if let Some(id) = d.achievement {
                    line = line.child(act(
                        p,
                        cx,
                        format!("cnt-ach{k}"),
                        format!("解锁 #{id}"),
                        false,
                        move |a, _, _| {
                            a.state.editor_patch.achievements.insert(id, true);
                            a.changed_draft();
                        },
                    ));
                }
            } else {
                line = line.child(label(p, "只读"))
            }
            out = out.child(line);
        }
        out.into_any_element()
    }

    fn health_view(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(s) = &self.state.active_snapshot else {
            return panel(p)
                .child(heading(p, "载入存档后可检查关联奖励与合并进度"))
                .into_any_element();
        };
        let filters = [
            (MergeGroup::All, "进度四类"),
            (MergeGroup::Achievements, "成就"),
            (MergeGroup::Collection, "图鉴"),
            (MergeGroup::Challenges, "挑战"),
            (MergeGroup::Marks, "标记"),
            (MergeGroup::Stats, "统计"),
            (MergeGroup::Monsters, "怪物"),
            (MergeGroup::Extras, "扩展块"),
        ];
        let mut out=panel(p).child(row().child(heading(p,"选择性合并")).child(act(p,cx,"right-save","选择右侧存档",true,|a,_,cx|a.open_compare_file_picker(cx)))
        .child(label(p,self.state.compare_save_label.as_deref().unwrap_or("也可从快照时间线选择一份备份"))))
        .child(label(p,"当前存档为基础。「进度四类」含成就、收集、挑战和标记。合并会先生成可逐项撤回的草稿，仅能另存为新文件。"));
        if let Some(right) = &self.state.compare_snapshot {
            let mut bar = row();
            for (g, title) in filters {
                bar = bar.child(act(
                    p,
                    cx,
                    format!("merge-{g:?}"),
                    title,
                    g == self.studio.group,
                    move |a, _, _| a.studio.group = g,
                ));
            }
            out = out.child(bar);
            let mut controls = row();
            for (replace, title) in [(false, "保留较高进度"), (true, "采用右侧值（可降低）")]
            {
                controls = controls.child(act(
                    p,
                    cx,
                    format!("replace{replace}"),
                    title,
                    replace == self.studio.replace,
                    move |a, _, _| a.studio.replace = replace,
                ));
            }
            if self.studio.group == MergeGroup::Marks {
                out = out.child(
                    self.value_bar(p, "角色编号 0–33，留空代表所有角色")
                        .child(act(
                            p,
                            cx,
                            "choose-char",
                            "应用角色筛选",
                            false,
                            |a, _, cx| {
                                let value = a.input_value(cx);
                                if value.is_empty() {
                                    a.studio.character = None
                                } else if let Some(v) =
                                    value.parse::<u32>().ok().filter(|&v| v < 34)
                                {
                                    a.studio.character = Some(v)
                                } else {
                                    a.studio_error("请输入 0–33 的角色编号")
                                }
                            },
                        )),
                );
                controls = controls.child(label(
                    p,
                    self.studio
                        .character
                        .map_or("所有角色".into(), |k| format!("角色 #{k}")),
                ));
            }
            let plan = MergePlan {
                group: self.studio.group,
                replace: self.studio.replace,
                character: if self.studio.group == MergeGroup::Marks {
                    self.studio.character
                } else {
                    None
                },
            };
            match plan.build(s, right) {
                Ok(patch) => {
                    let n = patch.change_count();
                    controls = controls.child(act(
                        p,
                        cx,
                        "merge",
                        format!("生成合并草稿 · {n} 项"),
                        true,
                        move |a, _, _| {
                            if !a.state.editor_patch.is_empty() {
                                a.studio_error("请先保存或清空已有草稿");
                                return;
                            }
                            if patch.is_empty() {
                                a.studio_error("当前规则下没有需要合并的差异");
                                return;
                            }
                            a.state.editor_patch = patch.clone();
                            a.state.merge_draft = true;
                            a.changed_draft();
                        },
                    ));
                }
                Err(e) => controls = controls.child(label(p, e.to_string())),
            }
            out = out.child(controls);
        }
        let query = self.studio.query.trim();
        let entries = diagnose(s, &self.state.catalog)
            .into_iter()
            .filter(|d| d.message.contains(query) || d.level.contains(query))
            .collect::<Vec<_>>();
        let ids = entries
            .iter()
            .filter_map(|d| d.reward)
            .collect::<std::collections::BTreeSet<_>>();
        out = out.child(self.studio_header(p, cx, "关联奖励检查", entries.len(), 12));
        if !ids.is_empty() {
            out = out.child(
                row()
                    .child(act(
                        p,
                        cx,
                        "repair-all",
                        format!("暂存可确定奖励 · {} 项", ids.len()),
                        false,
                        move |a, _, _| {
                            for &id in &ids {
                                a.state.editor_patch.achievements.insert(id, true);
                            }
                            a.changed_draft();
                        },
                    ))
                    .child(label(p, "仅处理当前筛选中证据充分的条目，保留已有进度。")),
            );
        }
        if entries.is_empty() {
            out = out.child(label(p, "当前筛选中没有发现已知的奖励缺失。"));
        }
        for i in range(self.studio.page, entries.len(), 12) {
            let d = &entries[i];
            let mut line = row()
                .child(label(p, d.level))
                .child(div().flex_1().child(d.message.clone()));
            if let Some(k) = d.reward {
                line = line.child(act(
                    p,
                    cx,
                    format!("fix{i}"),
                    "暂存补发",
                    false,
                    move |a, _, _| {
                        a.state.editor_patch.achievements.insert(k, true);
                        a.changed_draft();
                    },
                ));
            }
            out = out.child(line);
        }
        out.into_any_element()
    }
    fn archive_view(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let query = self.studio.query.trim();
        let rows = self
            .state
            .backups
            .iter()
            .filter(|r| {
                self.state
                    .active_save_path
                    .as_ref()
                    .is_none_or(|v| v == &r.source_path)
                    && format!("{} {} {}", r.created_label, r.source_filename, r.note)
                        .contains(query)
            })
            .collect::<Vec<_>>();
        let mut out=panel(p).child(self.studio_header(p,cx,"快照时间线",rows.len(),10)).child(label(p,"显示当前文件的快照。每份存档保留最近 50 份未固定的自动快照，手动备份、覆盖前备份和固定快照单独保留。"))
        .child(row().child(act(p,cx,"archive-new","手动备份",true,|a,_,_|a.state.create_manual_backup())).child(act(p,cx,"archive-refresh","刷新",false,|a,_,_|a.state.refresh_backups())));
        for i in range(self.studio.page, rows.len(), 10) {
            let r = rows[i];
            let id = r.id.clone();
            let hash = r.sha256.clone();
            let label = r.created_label.clone();
            let path = r.backup_path.clone();
            out = out.child(
                row()
                    .child(
                        div()
                            .flex_1()
                            .child(format!("{} · {}", r.created_label, r.source_filename))
                            .child(crate::views::studio::label(
                                p,
                                format!(
                                    "{} · {}",
                                    r.note,
                                    r.sha256.chars().take(12).collect::<String>()
                                ),
                            )),
                    )
                    .child(act(
                        p,
                        cx,
                        format!("pin{i}"),
                        if r.pinned { "取消固定" } else { "固定" },
                        r.pinned,
                        move |a, _, _| match pin_backup(&platform::backups_dir(), &id) {
                            Ok(_) => a.state.refresh_backups(),
                            Err(e) => a.studio_error(e),
                        },
                    ))
                    .child(act(
                        p,
                        cx,
                        format!("compare{i}"),
                        "对比与恢复",
                        false,
                        move |a, _, _| {
                            if hash.is_empty() || disk_hash(&path).ok().as_ref() != Some(&hash) {
                                a.studio_error("备份文件与校验记录不一致");
                                return;
                            }
                            a.state.load_compare_save(&path, label.clone());
                            a.state.workshop_tab = WorkshopSubTab::Health;
                            a.studio.replace = true;
                            a.studio.group = MergeGroup::All;
                        },
                    )),
            );
        }
        out.into_any_element()
    }
    fn extra_view(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(s) = &self.state.active_snapshot else {
            return panel(p)
                .child(heading(p, "载入存档后可编辑怪物与扩展数据"))
                .into_any_element();
        };
        let kind = self.studio.extra;
        let sec = self.studio.section;
        let mut bar = row();
        for (k, t) in [
            (11, "怪物图鉴"),
            (3, "楼层统计"),
            (5, "小首领"),
            (6, "首领"),
            (8, "结局动画"),
            (10, "种子效果"),
            (12, "访问记录"),
        ] {
            if k == 11 || s.extras.contains_key(&k) {
                bar = bar.child(act(
                    p,
                    cx,
                    format!("extra{k}"),
                    t,
                    k == kind,
                    move |a, _, _| {
                        a.studio.extra = k;
                        a.studio.page = 0;
                    },
                ));
            }
        }
        let mut out = panel(p).child(bar);
        let mut entries = BTreeMap::<u32, (String, u32)>::new();
        if kind == 11 {
            let mut flags = row();
            for (i, name) in ["遭遇", "击杀", "受击", "死亡"].iter().enumerate() {
                let n = i as u32 + 1;
                flags = flags.child(act(
                    p,
                    cx,
                    format!("stat{n}"),
                    *name,
                    sec == n,
                    move |a, _, _| a.studio.section = n,
                ));
            }
            out = out.child(flags);
            for (&k, v) in &s.bestiary {
                entries.insert(
                    k,
                    (format!("未识别实体 {k:08X}"), v.values[(sec - 1) as usize]),
                );
            }
            for e in book() {
                if let Some(k) = e.key.strip_prefix('M').and_then(|x| x.parse::<u32>().ok()) {
                    entries.entry(k).or_default().0 =
                        format!("{} · {}.{}", e.name, k >> 20, (k >> 8) & 4095);
                }
            }
        } else if let Some(fields) = s.extras.get(&kind) {
            for (i, &n) in fields.iter().enumerate() {
                let k = i as u32;
                let key = match kind {
                    8 => format!("E{i}"),
                    10 => format!("S{i}"),
                    _ => String::new(),
                };
                let title = book()
                    .iter()
                    .find(|e| e.key == key)
                    .map(|e| e.name.clone())
                    .unwrap_or_else(|| format!("块 {kind} · 原始索引 {i}"));
                entries.insert(k, (title, n));
            }
        }
        let q = self.studio.query.trim().to_lowercase();
        let rows = entries
            .into_iter()
            .filter(|(k, (name, _))| format!("M{k} {name}").to_lowercase().contains(&q))
            .collect::<Vec<_>>();
        out = out.child(self.studio_header(p, cx, "扩展记录", rows.len(), 12));
        let binary = !matches!(kind, 3 | 8 | 11);
        if !binary {
            out = out.child(self.value_bar(p, "输入非负整数，然后选择一条记录暂存"));
        }
        if kind == 11 && sec == 1 {
            let keys = rows
                .iter()
                .filter(|(_, (title, v))| *v == 0 && !title.starts_with("未识别"))
                .map(|(k, _)| *k)
                .collect::<Vec<_>>();
            out = out.child(
                row()
                    .child(act(
                        p,
                        cx,
                        "all-seen",
                        format!("补记筛选内未遭遇项 · {}", keys.len()),
                        false,
                        move |a, _, _| {
                            for &k in &keys {
                                a.state.editor_patch.monsters.entry((k, 1)).or_insert(1);
                            }
                            a.changed_draft();
                        },
                    ))
                    .child(label(p, "仅增加遭遇记录，不补击杀或死亡。")),
            );
        }
        for i in range(self.studio.page, rows.len(), 12) {
            let (key, (name, v)) = &rows[i];
            let k = *key;
            let old = *v;
            out = out.child(
                row()
                    .child(div().flex_1().child(name.clone()))
                    .child(heading(p, old.to_string()))
                    .child(act(
                        p,
                        cx,
                        format!("ext-{i}"),
                        if binary {
                            if old == 0 {
                                "点亮"
                            } else {
                                "清除"
                            }
                        } else {
                            "暂存"
                        },
                        false,
                        move |a, _, cx| {
                            let value = if binary {
                                u32::from(old == 0)
                            } else if let Some(n) = a
                                .input_value(cx)
                                .parse()
                                .ok()
                                .filter(|&v| v <= i32::MAX as u32)
                            {
                                n
                            } else {
                                a.studio_error("请输入 0 至 2147483647 之间的整数");
                                return;
                            };
                            if kind == 11 {
                                a.state.editor_patch.monsters.insert((k, sec), value);
                            } else {
                                a.state.editor_patch.extra.insert((kind, k), value);
                            }
                            a.changed_draft();
                        },
                    )),
            );
        }
        out.into_any_element()
    }
}
