//! 百科、组合查询和实验室共用控件与本地视图状态。
use crate::{
    app_state::{ActiveTab, AtlasDesktopState, WorkshopSubTab},
    platform,
    style::Palette,
    ui::AtlasApp,
};
use gpui_kit::{component::input::Input, prelude::*, *};
use isaac_atlas_core::{library::*, workbench::*};
use std::{collections::BTreeSet, fs, path::PathBuf};

pub struct Studio {
    pub query: String,
    pub page: usize,
    pub category: String,
    pub tool: usize,
    pub output: String,
    pub related: Vec<u32>,
    pub mods: Vec<EncyclopediaEntry>,
    pub favorites: BTreeSet<u32>,
    pub filter_unlocked: bool,
    pub group: MergeGroup,
    pub character: Option<u32>,
    pub replace: bool,
    pub extra: u32,
    pub section: u32,
    pub preview_page: usize,
    pub finder: Option<crate::finder::IconIndex>,
    pub results: Vec<(u32, f32)>,
    pub color: String,
    pub request: u64,
}
impl Studio {
    pub fn new(s: &AtlasDesktopState) -> Self {
        Self {
            query: String::new(),
            page: 0,
            category: "饰品".into(),
            tool: 11,
            output: String::new(),
            related: vec![],
            mods: vec![],
            favorites: fs::read(s.prefs_path.with_file_name("favorites.json"))
                .ok()
                .and_then(|x| serde_json::from_slice(&x).ok())
                .unwrap_or_default(),
            filter_unlocked: false,
            group: MergeGroup::All,
            character: None,
            replace: false,
            extra: 11,
            section: 1,
            preview_page: 0,
            finder: None,
            results: vec![],
            color: String::new(),
            request: 0,
        }
    }
}
pub fn panel(p: Palette) -> Div {
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(18.))
        .rounded(px(18.))
        .bg(p.card)
        .text_color(p.text)
        .text_sm()
}
pub fn row() -> Div {
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap(px(7.))
        .items_center()
}
pub fn label(p: Palette, t: impl Into<String>) -> Div {
    div().text_xs().text_color(p.text_secondary).child(t.into())
}
pub fn heading(p: Palette, t: impl Into<String>) -> Div {
    div()
        .text_base()
        .font_weight(FontWeight::BOLD)
        .text_color(p.text)
        .child(t.into())
}
pub fn act(
    p: Palette,
    cx: &mut Context<AtlasApp>,
    id: impl Into<String>,
    title: impl Into<String>,
    active: bool,
    f: impl Fn(&mut AtlasApp, &mut Window, &mut Context<AtlasApp>) + 'static,
) -> AnyElement {
    div()
        .id(SharedString::from(id.into()))
        .rounded(px(8.))
        .cursor_pointer()
        .px(px(11.))
        .py(px(6.5))
        .text_xs()
        .font_weight(if active {
            FontWeight::BOLD
        } else {
            FontWeight::MEDIUM
        })
        .bg(if active { p.accent } else { p.card_alt })
        .text_color(if active { p.on_accent } else { p.text })
        .hover(move |s| {
            s.bg(if active { p.accent_hover } else { p.card_hover })
        })
        .on_click(cx.listener(move |this, _, w, cx| {
            f(this, w, cx);
            cx.notify();
        }))
        .child(title.into())
        .into_any_element()
}
pub fn range(page: usize, n: usize, limit: usize) -> std::ops::Range<usize> {
    let start = page.min(n.saturating_sub(1) / limit) * limit;
    start..(start + limit).min(n)
}
impl AtlasApp {
    pub fn studio_error(&mut self, e: impl ToString) {
        let msg = e.to_string();
        self.state.editor_feedback = Some((false, msg.clone()));
        self.show_toast_text(false, msg);
    }
    pub fn show_toast_text(&mut self, ok: bool, msg: String) {
        self.state.push_toast(ok, msg);
    }
    pub fn studio_header(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
        title: &str,
        n: usize,
        limit: usize,
    ) -> AnyElement {
        let page = self.studio.page.min(n.saturating_sub(1) / limit);
        row()
            .child(heading(p, title))
            .child(label(
                p,
                format!("{n} 项 · 第 {} / {} 页", page + 1, n.div_ceil(limit).max(1)),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w(px(145.))
                    .child(Input::new(&self.studio_search).cleanable(true)),
            )
            .child(act(p, cx, "s-prev", "上一页", false, move |a, _, _| {
                a.studio.page = page.saturating_sub(1)
            }))
            .child(act(p, cx, "s-next", "下一页", false, move |a, _, _| {
                a.studio.page = (page + 1).min(n.saturating_sub(1) / limit)
            }))
            .into_any_element()
    }
    pub fn value_bar(&self, p: Palette, title: &str) -> Div {
        row().child(label(p, title)).child(
            div()
                .flex_1()
                .min_w(px(170.))
                .child(Input::new(&self.studio_value).cleanable(true)),
        )
    }
    pub fn input_value(&self, cx: &Context<Self>) -> String {
        self.studio_value.read(cx).value().trim().to_string()
    }
    pub fn stage(&mut self, ids: &[u32], action: u8) {
        if self.state.active_snapshot.is_none() {
            self.studio_error("请先载入存档");
            return;
        }
        let patch = &mut self.state.editor_patch;
        let mut sum = 0;
        for it in &self.state.catalog.items {
            if !ids.contains(&it.id) {
                continue;
            }
            if action < 2 {
                if let Some(a) = it.achievement_id.filter(|_| {
                    !it.default_unlocked
                        && it.verification_status == isaac_atlas_core::VerificationStatus::Verified
                }) {
                    patch.achievements.insert(a, action == 0);
                    sum += 1;
                }
            } else {
                patch.collected_items.insert(it.id, action == 2);
                sum += 1;
            }
        }
        if sum == 0 {
            self.studio_error("没有可修改项目，初始可用或待核实的道具无需解锁");
            return;
        }
        self.to_draft();
    }
    pub fn to_draft(&mut self) {
        self.state.active_tab = ActiveTab::Workshop;
        self.state.workshop_tab = WorkshopSubTab::Advanced;
        self.pages.review = true;
        self.state.selected_item_id = None;
        self.state.pending_write = None;
        self.studio.preview_page = 0;
        self.state.editor_feedback = Some((
            true,
            format!(
                "草稿共 {} 项，尚未写入。请核对差异。",
                self.state.editor_patch.change_count()
            ),
        ));
    }
    pub(crate) fn open_lab(
        &mut self,
        tool_id: usize,
        args: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.studio.tool = tool_id;
        self.state.selected_item_id = None;
        self.state.active_tab = ActiveTab::Items;
        self.state.items_view_mode = crate::app_state::ItemsViewMode::Lab;
        self.lab_input.update(cx, |v, c| v.set_value(args, w, c));
        self.run_calc(cx);
    }
    fn run_calc(&mut self, cx: &mut Context<Self>) {
        let input = self.lab_input.read(cx).value().to_string();
        let snapshot = if self.studio.filter_unlocked {
            self.state.active_snapshot.as_ref()
        } else {
            None
        };
        self.studio.related.clear();
        match calculate(self.studio.tool, &input, &self.state.catalog, snapshot) {
            Ok(r) => {
                self.studio.output = r.text;
                self.studio.related = r.related;
            }
            Err(e) => self.studio.output = e,
        }
    }
    pub fn item_buttons(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
        id: &str,
        items: &[u32],
    ) -> AnyElement {
        let mut line = row();
        for (i, &k) in items.iter().take(36).enumerate() {
            let mut b = div()
                .id(SharedString::from(format!("{id}-{i}-{k}")))
                .cursor_pointer()
                .flex()
                .items_center()
                .gap(px(5.))
                .p(px(5.))
                .rounded(px(7.))
                .bg(p.card_alt)
                .hover(move |s| s.bg(p.accent_soft))
                .text_xs()
                .text_color(p.text)
                .on_click(cx.listener(move |a, _, _, cx| {
                    a.state.selected_item_id = Some(k);
                    cx.notify();
                }));
            if let Some(im) = self.state.item_image(k) {
                b = b.child(img(im).w(px(25.)).h(px(25.)));
            }
            line = line.child(b.child(item_name(&self.state.catalog, k)));
        }
        line.into_any_element()
    }
    pub fn batch_bar(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let mut line = row().child(label(
            p,
            format!(
                "全部筛选结果 · {} 件",
                self.state.filtered_items_arc().len()
            ),
        ));
        for (i, title) in ["解锁", "取消解锁", "点亮图鉴", "取消收集"]
            .into_iter()
            .enumerate()
        {
            line = line.child(act(
                p,
                cx,
                format!("batch{i}"),
                title,
                false,
                move |a, _, _| {
                    let ids = a
                        .state
                        .filtered_items_arc()
                        .iter()
                        .map(|x| x.id)
                        .collect::<Vec<_>>();
                    a.stage(&ids, i as u8);
                },
            ));
        }
        line.child(act(
            p,
            cx,
            "fav-stage",
            format!("解锁收藏 ({})", self.studio.favorites.len()),
            false,
            |a, _, _| {
                let v = a.studio.favorites.iter().copied().collect::<Vec<_>>();
                a.stage(&v, 0)
            },
        ))
        .into_any_element()
    }
    pub fn item_research(&self, k: u32, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let fav = self.studio.favorites.contains(&k);
        let mut line = row()
            .child(act(
                p,
                cx,
                "add-fav",
                if fav { "已收藏" } else { "收藏" },
                fav,
                move |a, _, _| {
                    if !a.studio.favorites.remove(&k) {
                        a.studio.favorites.insert(k);
                    }
                    let f = a.state.prefs_path.with_file_name("favorites.json");
                    if let Err(e) = replace_verified(
                        &f,
                        &serde_json::to_vec(&a.studio.favorites).unwrap(),
                        None,
                    ) {
                        a.studio_error(e);
                    }
                },
            ))
            .child(act(p, cx, "go-pair", "查组合", true, move |a, w, cx| {
                a.open_lab(11, k.to_string(), w, cx)
            }))
            .child(act(
                p,
                cx,
                "go-spin",
                "降级骰",
                false,
                move |a, w, cx| a.open_lab(7, k.to_string(), w, cx),
            ));
        if self.state.active_snapshot.is_some() {
            let own = self.state.active_snapshot.as_ref().unwrap();
            let collected = own.is_item_collected(k);
            let is_open = unlocked(&self.state.catalog, Some(own), k);
            line = line
                .child(act(
                    p,
                    cx,
                    "stage-item",
                    if is_open {
                        "取消解锁草稿"
                    } else {
                        "解锁草稿"
                    },
                    false,
                    move |a, _, _| a.stage(&[k], u8::from(is_open)),
                ))
                .child(act(
                    p,
                    cx,
                    "stage-collect",
                    if collected {
                        "取消收集草稿"
                    } else {
                        "点亮图鉴草稿"
                    },
                    false,
                    move |a, _, _| a.stage(&[k], if collected { 3 } else { 2 }),
                ));
        }
        let pools = lab()
            .weights
            .get(&k)
            .map(|d| {
                d.iter()
                    .map(|(s, w)| format!("{s} ×{w}"))
                    .collect::<Vec<_>>()
                    .join("   ")
            })
            .unwrap_or_default();
        let sets = book()
            .iter()
            .filter(|e| e.category == "套装" && e.items.contains(&k))
            .map(|e| e.name.as_str())
            .collect::<Vec<_>>();
        let mut card = div().flex().flex_col().gap(px(8.)).child(line);
        if let Some(n) = notes().get(&k) {
            card = card.child(heading(p, "机制与取舍")).child(
                div()
                    .text_sm()
                    .text_color(p.text_secondary)
                    .child(n.clone()),
            );
        }
        if !sets.is_empty() {
            card = card.child(label(p, format!("参与变身 · {}", sets.join(" / "))));
        }
        if let Some(c) = lab().charge.get(&k) {
            card = card.child(label(
                p,
                format!("XML 基础充能 · {c}（特殊充能见道具说明）"),
            ));
        }
        card = card.child(label(
            p,
            if pools.is_empty() {
                "常规池未收录 · 特殊获取".into()
            } else {
                format!("初始权重 · {pools}")
            },
        ));
        let n = self
            .state
            .run_history
            .iter()
            .filter(|r| r.items.iter().any(|x| x.id == k))
            .count();
        card.child(label(
            p,
            format!(
                "历史获得 {n} 局 · 已收录 {} 条互动 · 资料按忏悔+ 计算",
                pairs().iter().filter(|x| x.a == k || x.b == k).count()
            ),
        ))
        .into_any_element()
    }
    pub fn render_lab(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        use crate::design::{
            editorial::{
                math_curve_plot, oversized_metric, probability_ring_gauge, section_marker,
            },
            foundation::status_badge,
            functional::{charge_battery_gauge, distribution_bar_row},
            tokens::{space, EditorialTokens, FONT_MONO},
        };

        let et = EditorialTokens::from_palette(p);
        let idx = self.studio.tool;
        let (title, hint, example, url) = tool(idx);
        let raw_input = self.lab_input.read(cx).value().to_string();
        let effective_input = if raw_input.trim().is_empty() {
            example.to_string()
        } else {
            raw_input.clone()
        };
        let tokens: Vec<String> = effective_input
            .split(|c: char| c.is_whitespace() || c == ',' || c == '，')
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();

        // 1. 左侧工具分组目录（按 4 大仪器原型归类）
        let groups: [(&str, &str, &[usize]); 4] = [
            ("F", "公式控制台", &[0, 1, 7]),
            ("P", "概率与期望分布", &[2, 3, 4, 5]),
            ("M", "组合与道具池矩阵", &[11, 9, 8, 10]),
            ("G", "充能状态仪表", &[6]),
        ];
        let mut tool_groups = div().flex().flex_col().gap(space::S3);
        for (gcode, gname, tool_ids) in groups {
            let mut chips = row().gap(px(5.));
            for &i in tool_ids {
                chips = chips.child(act(
                    p,
                    cx,
                    format!("lab{i}"),
                    tool(i).0,
                    idx == i,
                    move |a, w, cx| a.open_lab(i, tool(i).2.to_owned(), w, cx),
                ));
            }
            // 去外框分组盒：凭排版标签与负空间归组
            tool_groups = tool_groups.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        row()
                            .gap(px(6.))
                            .child(
                                div()
                                    .font_family(FONT_MONO)
                                    .text_size(px(10.5))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(et.accent_primary)
                                    .child(gcode),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text_muted)
                                    .child(gname),
                            ),
                    )
                    .child(chips),
            );
        }

        // 2. 分域结构化参数控制台（7 个数值计算器提供步进/开关，5 个查询模拟工具提供对象/池快选）
        let mut structured_controls = div().flex().flex_col().gap(px(6.));
        let numeric_specs: Option<Vec<(&str, f64, f64, f64, bool, &str)>> = match idx {
            0 => Some(vec![
                ("角色倍率", 0.1, 5.0, 0.25, false, "1"),
                ("常规伤害加成", -0.8, 200.0, 0.5, false, "1.5"),
                ("固定伤害加成", 0.0, 200.0, 1.0, false, "2"),
                ("道具总倍率", 0.1, 50.0, 0.25, false, "1.5"),
            ]),
            1 => Some(vec![
                ("常规射速加成", -5.0, 20.0, 0.2, false, "1.4"),
                ("突破软上限加成", -5.0, 50.0, 0.5, false, "0.5"),
                ("射速倍率", 0.1, 10.0, 0.25, false, "1"),
            ]),
            2 => Some(vec![
                ("道具编号(0全部/1-13)", 0.0, 13.0, 1.0, false, "0"),
                ("面板幸运值", -20.0, 50.0, 1.0, false, "5"),
                ("泪滴饰品", 0.0, 1.0, 1.0, true, "0"),
            ]),
            3 => Some(vec![
                ("本层无红心伤", 0.0, 1.0, 1.0, true, "1"),
                ("Boss 无红心伤", 0.0, 1.0, 1.0, true, "1"),
                ("近层开房(0无/1上/2前两)", 0.0, 2.0, 1.0, false, "0"),
                ("额外加成%", 0.0, 200.0, 10.0, false, "0"),
                ("天使态(0未/1跳过/2半/3圣餐)", 0.0, 3.0, 1.0, false, "2"),
                ("强加成数", 0.0, 2.0, 1.0, false, "0"),
                ("弱加成数", 0.0, 3.0, 1.0, false, "1"),
                ("山羊头", 0.0, 1.0, 1.0, true, "0"),
            ]),
            4 => Some(vec![
                ("跳过宝箱房数", 0.0, 6.0, 1.0, false, "2"),
                ("已进过星象房", 0.0, 1.0, 1.0, true, "0"),
                ("魔力八号球", 0.0, 1.0, 1.0, true, "1"),
                ("水晶球", 0.0, 1.0, 1.0, true, "0"),
                ("望远镜片", 0.0, 1.0, 1.0, true, "0"),
                ("腊肠", 0.0, 1.0, 1.0, true, "0"),
            ]),
            5 => Some(vec![
                ("已献祭次数", 0.0, 20.0, 1.0, false, "0"),
                ("计划再献祭次数", 1.0, 20.0, 1.0, false, "7"),
                ("本局已恶魔交易", 0.0, 1.0, 1.0, true, "0"),
            ]),
            6 => Some(vec![
                ("最大充能格数", 1.0, 12.0, 1.0, false, "6"),
                ("9伏特", 0.0, 1.0, 1.0, true, "1"),
                ("7号电池", 0.0, 1.0, 1.0, true, "1"),
                ("4.5伏特", 0.0, 1.0, 1.0, true, "0"),
                ("蓄电池", 0.0, 1.0, 1.0, true, "0"),
                ("当前层数 Stage", 1.0, 13.0, 1.0, false, "5"),
            ]),
            _ => None,
        };

        if let Some(specs) = numeric_specs {
            let mut vals: Vec<f64> = specs
                .iter()
                .enumerate()
                .map(|(i, (_, min, max, _, _, def))| {
                    tokens
                        .get(i)
                        .and_then(|s| s.parse::<f64>().ok())
                        .or_else(|| def.parse::<f64>().ok())
                        .unwrap_or(*min)
                        .clamp(*min, *max)
                })
                .collect();
            let format_vals = |vs: &[f64], sp: &[(&str, f64, f64, f64, bool, &str)]| -> String {
                vs.iter()
                    .enumerate()
                    .map(|(i, v)| {
                        if sp[i].4 || (sp[i].3 - 1.0).abs() < 1e-6 {
                            format!("{}", v.round() as i64)
                        } else {
                            let s = format!("{v:.2}");
                            s.trim_end_matches('0').trim_end_matches('.').to_string()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            for (pi, &(pname, min, max, step, is_bool, _)) in specs.iter().enumerate() {
                let cur = vals[pi];
                if is_bool {
                    let on = cur >= 0.5;
                    let mut next_vals = vals.clone();
                    next_vals[pi] = if on { 0.0 } else { 1.0 };
                    let next_str = format_vals(&next_vals, &specs);
                    structured_controls = structured_controls.child(
                        div()
                            .w_full()
                            .px(space::S2)
                            .py(px(5.))
                            .rounded(px(8.))
                            .hover(move |s| s.bg(p.card_alt))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(label(p, pname))
                            .child(act(
                                p,
                                cx,
                                format!("lab-bool-{idx}-{pi}"),
                                if on { "ON · 1" } else { "OFF · 0" },
                                on,
                                move |a, w, cx| a.open_lab(idx, next_str.clone(), w, cx),
                            )),
                    );
                } else {
                    let mut dec_vals = vals.clone();
                    dec_vals[pi] = (cur - step).clamp(min, max);
                    let dec_str = format_vals(&dec_vals, &specs);
                    let mut inc_vals = vals.clone();
                    inc_vals[pi] = (cur + step).clamp(min, max);
                    let inc_str = format_vals(&inc_vals, &specs);
                    let display_val = if (step - 1.0).abs() < 1e-6 {
                        format!("{}", cur.round() as i64)
                    } else {
                        format!("{cur:.2}")
                            .trim_end_matches('0')
                            .trim_end_matches('.')
                            .to_string()
                    };
                    structured_controls = structured_controls.child(
                        div()
                            .w_full()
                            .px(space::S2)
                            .py(px(5.))
                            .rounded(px(8.))
                            .hover(move |s| s.bg(p.card_alt))
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(6.))
                            .child(label(p, pname))
                            .child(
                                row()
                                    .gap(px(4.))
                                    .child(act(
                                        p,
                                        cx,
                                        format!("lab-dec-{idx}-{pi}"),
                                        "−",
                                        false,
                                        move |a, w, cx| a.open_lab(idx, dec_str.clone(), w, cx),
                                    ))
                                    .child(
                                        div()
                                            .w(px(58.))
                                            .text_center()
                                            .font_family(FONT_MONO)
                                            .font_features(crate::design::tabular_nums())
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text)
                                            .child(display_val),
                                    )
                                    .child(act(
                                        p,
                                        cx,
                                        format!("lab-inc-{idx}-{pi}"),
                                        "+",
                                        false,
                                        move |a, w, cx| a.open_lab(idx, inc_str.clone(), w, cx),
                                    )),
                            ),
                    );
                }
            }
            let _ = &mut vals;
        } else {
            // 5 个查询与模拟工具：快捷对象/道具池选择带
            let quick_presets: Vec<(&str, &str)> = match idx {
                11 => vec![
                    ("硫磺火+科技X", "118 395"),
                    ("妈刀+硫磺火", "114 118"),
                    ("胎衣+硫磺火", "52 118"),
                    ("豆浆+岩泪", "330 562"),
                ],
                9 => vec![
                    ("宝箱房", "宝箱房"),
                    ("恶魔房", "恶魔房"),
                    ("天使房", "天使房"),
                    ("商店", "商店"),
                    ("隐藏房", "隐藏房"),
                    ("星象房", "星象房"),
                ],
                7 => vec![
                    ("D6 (105)", "105"),
                    ("硫磺火 (118)", "118"),
                    ("神性 (331)", "331"),
                    ("谷底石 (562)", "562"),
                ],
                8 => vec![
                    ("8魂心", "2 2 2 2 2 2 2 2"),
                    ("红心+硬币+钥匙", "1 1 8 8 12 12 15 15"),
                    ("高稀有混合", "4 5 11 19 23 26 27 28"),
                ],
                10 => vec![
                    ("猫套示例", "81 133 134"),
                    ("天使套示例", "33 101 182"),
                    ("恶魔套示例", "51 79 118"),
                ],
                _ => vec![],
            };
            if !quick_presets.is_empty() {
                let mut qrow = row().gap(px(5.));
                for (qname, qarg) in quick_presets {
                    let arg_s = qarg.to_string();
                    qrow = qrow.child(act(
                        p,
                        cx,
                        format!("lab-quick-{idx}-{qname}"),
                        qname,
                        raw_input.trim() == qarg,
                        move |a, w, cx| a.open_lab(idx, arg_s.clone(), w, cx),
                    ));
                }
                structured_controls = structured_controls
                    .child(label(p, "快捷样本 / 对象选择"))
                    .child(qrow);
            }
            if idx == 8 {
                structured_controls = structured_controls.child(label(
                    p,
                    "1红心 2魂心 3黑心 4永恒心 5金心 6骨心 7腐心 8硬币 9五分 10一角 11幸运币 12钥匙 15炸弹 18-20电池 21卡 22胶囊 23符文 26金币",
                ));
            }
        }

        let mut actions = row()
            .child(act(p, cx, "lab-run", "执行计算", true, |a, _, cx| {
                a.run_calc(cx)
            }))
            .child(act(
                p,
                cx,
                "lab-example",
                format!("默认示例 · {example}"),
                false,
                move |a, w, cx| a.open_lab(idx, example.into(), w, cx),
            ));
        if idx >= 7 {
            actions = actions.child(act(
                p,
                cx,
                "lab-lock",
                if self.studio.filter_unlocked {
                    "按当前存档过滤"
                } else {
                    "按全解锁计算"
                },
                self.studio.filter_unlocked,
                |a, _, cx| {
                    if a.state.active_snapshot.is_none() {
                        a.studio_error("请先加载存档");
                        return;
                    }
                    a.studio.filter_unlocked = !a.studio.filter_unlocked;
                    a.run_calc(cx)
                },
            ));
        }
        if idx >= 10 {
            actions = actions.child(act(
                p,
                cx,
                "lab-import",
                "导入所选战绩",
                false,
                move |a, w, cx| {
                    if let Some(r) = a.state.selected_run_record() {
                        let line = r
                            .items
                            .iter()
                            .map(|i| i.id.to_string())
                            .collect::<Vec<_>>()
                            .join(" ");
                        a.open_lab(idx, line, w, cx)
                    } else {
                        a.studio_error("请先在对局战史中选择一局")
                    }
                },
            ));
        }
        if idx <= 6 {
            actions = actions.child(act(
                p,
                cx,
                "lab-toggle-raw",
                if self.pages.lab_expert_raw {
                    "收起参数串"
                } else {
                    "专家参数串"
                },
                self.pages.lab_expert_raw,
                |a, _, _| a.pages.lab_expert_raw = !a.pages.lab_expert_raw,
            ));
        }
        actions = actions.child(act(p, cx, "lab-source", "Wiki 规则", false, move |_, _, _| {
            let _ = platform::open_external(url);
        }));

        let mut main = panel(p)
            .child(section_marker(p, "02.6", "道具实验室", Some("12 TOOLS // 4 INSTRUMENTS".into())))
            .child(tool_groups)
            .child(
                div()
                    .pt(space::S2)
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(heading(p, title))
                    .child(status_badge(
                        match idx {
                            0 | 1 | 7 => "数学曲线台",
                            2..=5 => "概率与期望",
                            6 => "充能仪表",
                            _ => "关系矩阵",
                        },
                        et.accent_primary,
                        p.accent_soft,
                        et.accent_primary,
                    )),
            )
            .child(label(p, hint))
            .child(structured_controls);

        if idx >= 7 || self.pages.lab_expert_raw {
            main = main.child(Input::new(&self.lab_input).cleanable(true));
        }
        main = main.child(actions);

        // 3. 右侧：4 大纯 GPUI 原生仪器结果区
        let archetype_code = match idx {
            0 | 1 | 7 => "INST-F",
            2..=5 => "INST-P",
            6 => "INST-G",
            _ => "INST-M",
        };
        let mut out = panel(p).child(section_marker(
            p,
            archetype_code,
            format!("{title} · 仪器读数"),
            None,
        ));

        let lines: Vec<&str> = self
            .studio
            .output
            .lines()
            .filter(|v| !v.trim().is_empty())
            .collect();

        if lines.is_empty() {
            if idx == 11 {
                out = out.child(label(p, "点击下方典型组合查看协同机制，或点击单件道具直达百科档案。"));
                for (i, pair) in pairs().iter().step_by(9).take(6).enumerate() {
                    let args = format!("{} {}", pair.a, pair.b);
                    out = out.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .p(space::S2)
                            .bg(p.card_alt)
                            .border_1()
                            .border_color(p.border)
                            .child(self.item_buttons(
                                p,
                                cx,
                                &format!("pair-demo-{i}"),
                                &[pair.a, pair.b],
                            ))
                            .child(
                                row()
                                    .justify_between()
                                    .child(status_badge(pair.kind.clone(), p.accent, p.accent_soft, p.accent))
                                    .child(act(
                                        p,
                                        cx,
                                        format!("pair-view-{i}"),
                                        "载入分析",
                                        false,
                                        move |a, w, cx| a.open_lab(11, args.clone(), w, cx),
                                    )),
                            ),
                    );
                }
            } else {
                out = out.child(
                    div()
                        .p(space::S4)
                        .bg(p.card_alt)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap(space::S2)
                        .child(label(p, "调整左侧结构化参数，或点击「默认示例」立即驱动仪器分析。"))
                        .child(act(
                            p,
                            cx,
                            "lab-empty-run",
                            format!("立即运行示例 · {example}"),
                            true,
                            move |a, w, cx| a.open_lab(idx, example.into(), w, cx),
                        )),
                );
            }
        } else {
            // 原型 1：公式控制台（伤害递减开方曲线 / 射速 5.0 软上限曲线 / 降级骰）
            // 取消无明确上限的装饰性进度条，改用具有实际数学意义的函数曲线与实时工作点
            if matches!(idx, 0 | 1 | 7) {
                let headline_num = lines
                    .iter()
                    .find_map(|l| {
                        if l.contains("最终") || l.contains("有效") || l.contains("结果") {
                            l.split(|c: char| !c.is_ascii_digit() && c != '.')
                                .filter(|s| !s.is_empty() && s.chars().any(|c| c.is_ascii_digit()))
                                .last()
                                .map(str::to_string)
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| "READY".into());
                let unit = match idx {
                    0 => "DMG",
                    1 => "TEARS/S",
                    _ => "SPINDOWN",
                };

                let mut formula_hero = div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(space::S3)
                    .child(oversized_metric(
                        p,
                        headline_num.clone(),
                        unit,
                        title,
                        self.pages.narrow,
                    ));

                if idx == 0 {
                    // 真实伤害递减开方曲线：y(x) = sqrt(1.2x + 1)，x ∈ [0, 12]
                    let dmg_up = tokens.get(1).and_then(|s| s.parse::<f32>().ok()).unwrap_or(1.5).clamp(0.0, 12.0);
                    let max_y = (1.2_f32 * 12.0 + 1.0).sqrt();
                    let samples: Vec<(f32, f32)> = (0..=40)
                        .map(|i| {
                            let tx = i as f32 / 40.0;
                            let x = tx * 12.0;
                            let y = (1.2 * x + 1.0).sqrt() / max_y;
                            (tx, y)
                        })
                        .collect();
                    let mx = dmg_up / 12.0;
                    let my = (1.2 * dmg_up + 1.0).sqrt() / max_y;
                    formula_hero = formula_hero.child(
                        div()
                            .w_full()
                            .p(space::S3)
                            .rounded(px(16.))
                            .bg(p.card_alt)
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                row()
                                    .justify_between()
                                    .child(label(p, "伤害边际递减曲线  sqrt(1.2 × 常规加成 + 1)"))
                                    .child(
                                        div()
                                            .font_family(FONT_MONO)
                                            .text_size(px(11.))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(et.accent_primary)
                                            .child(format!("当前工作点 x={dmg_up:.2}")),
                                    ),
                            )
                            .child(math_curve_plot(p, samples, (mx, my), None, et.accent_primary, 132.0))
                            .child(
                                row()
                                    .justify_between()
                                    .child(label(p, "常规加成 0"))
                                    .child(label(p, "+6"))
                                    .child(label(p, "+12（边际斜率持续衰减）")),
                            ),
                    );
                } else if idx == 1 {
                    // 真实射速软上限曲线（以撒忏悔常规射速软上限 = 5.00/s）
                    let tears_up = tokens.get(0).and_then(|s| s.parse::<f32>().ok()).unwrap_or(1.4).clamp(-1.0, 6.0);
                    let calc_tps = |u: f32| -> f32 {
                        let base_delay = if u >= 0.0 {
                            16.0 - 6.0 * (u * 1.3 + 1.0).sqrt()
                        } else {
                            16.0 - 6.0 * u
                        };
                        let clamped_delay = base_delay.max(5.0);
                        30.0 / (clamped_delay + 1.0)
                    };
                    let max_tps = 6.0_f32;
                    let samples: Vec<(f32, f32)> = (0..=40)
                        .map(|i| {
                            let tx = i as f32 / 40.0;
                            let u = -1.0 + tx * 7.0;
                            (tx, (calc_tps(u) / max_tps).clamp(0.0, 1.0))
                        })
                        .collect();
                    let mx = ((tears_up + 1.0) / 7.0).clamp(0.0, 1.0);
                    let my = (calc_tps(tears_up) / max_tps).clamp(0.0, 1.0);
                    let soft_cap_y = 5.0 / max_tps;
                    formula_hero = formula_hero.child(
                        div()
                            .w_full()
                            .p(space::S3)
                            .rounded(px(16.))
                            .bg(p.card_alt)
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                row()
                                    .justify_between()
                                    .child(label(p, "射速软上限曲线（虚线 = 常规 5.00/s 软上限）"))
                                    .child(
                                        div()
                                            .font_family(FONT_MONO)
                                            .text_size(px(11.))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.info)
                                            .child(format!("x={tears_up:.2}")),
                                    ),
                            )
                            .child(math_curve_plot(p, samples, (mx, my), Some(soft_cap_y), p.info, 132.0))
                            .child(
                                row()
                                    .justify_between()
                                    .child(label(p, "射速加成 -1"))
                                    .child(label(p, "+2.5（接近 5.00/s 拐点）"))
                                    .child(label(p, "+6.0")),
                            ),
                    );
                }

                out = out.child(formula_hero);
            }

            // 原型 2：概率与期望分布图形（环形主概率仪表 + 真实 0%–100% 分布条）
            if matches!(idx, 2..=5) {
                let mut parsed_rows: Vec<(String, f32, Rgba)> = Vec::new();
                for l in &lines {
                    let clean = l.trim().trim_start_matches(['•', '-', '*', ' ']);
                    // 遇到说明/适用范围/版本备注章节即停止提取，避免把规则文本误当成概率读数
                    if clean.starts_with("四、")
                        || clean.starts_with("五、")
                        || clean.starts_with("适用范围")
                        || clean.starts_with("适用楼层")
                        || clean.starts_with("版本与特殊修正")
                        || clean.starts_with("其他常用")
                    {
                        break;
                    }
                    if clean.starts_with("公式")
                        || clean.starts_with("代入")
                        || clean.starts_with("规则")
                        || clean.starts_with("提示")
                        || clean.starts_with("输入条件")
                        || clean.starts_with("说明")
                        || clean.starts_with("注：")
                    {
                        continue;
                    }
                    if let Some(pct_idx) = clean.find('%') {
                        let prefix = &clean[..pct_idx];
                        let num_str: String = prefix
                            .chars()
                            .rev()
                            .take_while(|c| c.is_ascii_digit() || *c == '.')
                            .collect::<String>()
                            .chars()
                            .rev()
                            .collect();
                        if let Ok(val) = num_str.parse::<f32>() {
                            let short_label: String = clean
                                .split(|c| c == ':' || c == '：' || c == '=' || c == '→')
                                .next()
                                .unwrap_or(clean)
                                .trim()
                                .chars()
                                .take(14)
                                .collect();
                            if short_label.is_empty()
                                || short_label.starts_with("适用")
                                || short_label.starts_with("版本")
                            {
                                continue;
                            }
                            let bar_col = if val >= 75.0 {
                                p.success
                            } else if val >= 35.0 {
                                et.accent_primary
                            } else {
                                p.info
                            };
                            parsed_rows.push((short_label, val.clamp(0.0, 100.0), bar_col));
                            if parsed_rows.len() >= 8 {
                                break;
                            }
                        }
                    }
                }
                if !parsed_rows.is_empty() {
                    // 优先取核心主概率驱动环形仪表
                    let primary_row = parsed_rows
                        .iter()
                        .find(|(lbl, _, _)| {
                            lbl.contains("总交易门") || lbl.contains("星象房") || lbl.contains("概率")
                        })
                        .or_else(|| parsed_rows.first())
                        .cloned();
                    let mut bars_col = div().flex_1().min_w_0().flex().flex_col().gap(px(2.));
                    for (lbl, val, col) in parsed_rows {
                        bars_col = bars_col.child(distribution_bar_row(
                            p,
                            lbl,
                            val,
                            format!("{val:.1}%"),
                            col,
                        ));
                    }
                    let mut dist_wrap = div()
                        .w_full()
                        .p(space::S4)
                        .rounded(px(16.))
                        .bg(p.card_alt)
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap(space::S4);
                    if let Some((plbl, pval, pcol)) = primary_row {
                        dist_wrap = dist_wrap.child(
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(6.))
                                .child(probability_ring_gauge(p, pval, pcol, 92.0))
                                .child(label(p, plbl)),
                        );
                    }
                    dist_wrap = dist_wrap.child(bars_col);
                    out = out.child(dist_wrap);
                }
            }

            // 原型 4：主动充能分段电池格仪表
            if idx == 6 {
                let max_ch = tokens.first().and_then(|s| s.parse::<u32>().ok()).unwrap_or(6);
                let nine_v = tokens.get(1).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0) > 0;
                let car_bat = tokens.get(4).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0) > 0;
                out = out.child(
                    div()
                        .p(space::S4)
                        .rounded(px(16.))
                        .bg(p.card_alt)
                        .child(charge_battery_gauge(
                            p,
                            max_ch,
                            if nine_v { 1 } else { 0 },
                            car_bat,
                        )),
                );
            }

            // 完整数值明细区（语义化分级：标题/最终结论/编号概率条/公式/红字警示）
            out = out.child(crate::design::editorial::semantic_lab_report(p, &lines));
        }

        // 原型 3：组合与道具池关联对象矩阵
        if !self.studio.related.is_empty() {
            out = out
                .child(section_marker(
                    p,
                    "OBJ",
                    format!("关联对象矩阵 ({})", self.studio.related.len()),
                    None,
                ))
                .child(self.item_buttons(p, cx, "lab-related", &self.studio.related))
                .child(row().child(act(
                    p,
                    cx,
                    "lab-stage",
                    format!("将 {} 件加入底栏解锁草稿", self.studio.related.len()),
                    false,
                    |a, _, _| a.stage(&a.studio.related.clone(), 0),
                )));
        }
        if idx == 11 {
            let mut ref_row = row();
            let mut has_refs = false;
            for (j, pair) in pairs()
                .iter()
                .filter(|it| {
                    self.studio.related.contains(&it.a) && self.studio.related.contains(&it.b)
                })
                .take(12)
                .enumerate()
            {
                has_refs = true;
                let url = pair.source.clone();
                ref_row = ref_row.child(act(
                    p,
                    cx,
                    format!("ref{j}"),
                    format!("C{} + C{} · Wiki", pair.a, pair.b),
                    false,
                    move |_, _, _| {
                        let _ = platform::open_external(&url);
                    },
                ));
            }
            if has_refs {
                out = out.child(ref_row);
            }
        }

        div()
            .size_full()
            .min_h_0()
            .flex()
            .gap(space::S3)
            .child(
                div()
                    .id("lab-controls")
                    .w(relative(if self.pages.narrow { 0.48 } else { 0.42 }))
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(main),
            )
            .child(
                div()
                    .id(SharedString::from(format!("lab-result-{idx}")))
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .overflow_y_scroll()
                    .child(out),
            )
            .into_any_element()
    }
}
impl AtlasApp {
    pub fn render_book(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let cur = &self.studio.category;
        let mut tabs = row();
        let mut cats = BTreeSet::new();
        for e in book().iter().chain(self.studio.mods.iter()) {
            if !cats.insert(&e.category) {
                continue;
            }
            let cat = e.category.clone();
            tabs = tabs.child(act(
                p,
                cx,
                format!("book-{}", cats.len()),
                cat.clone(),
                cur == &cat,
                move |a, w, cx| {
                    a.studio.category = cat.clone();
                    a.studio.page = 0;
                    a.studio_search.update(cx, |s, c| s.set_value("", w, c));
                },
            ));
        }
        let q = self.studio.query.to_lowercase();
        let entries = book()
            .iter()
            .chain(&self.studio.mods)
            .filter(|e| {
                &e.category == cur
                    && (q.is_empty()
                        || format!("{} {} {}", e.name, e.key, e.detail)
                            .to_lowercase()
                            .contains(&q))
            })
            .collect::<Vec<_>>();
        let mut outer = div().flex().flex_col().gap(px(12.)).child(
            panel(p)
                .child(tabs)
                .child(self.studio_header(p, cx, cur, entries.len(), 10))
                .child(
                    row()
                        .child(label(p, "Mod 资料"))
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(160.))
                                .child(Input::new(&self.mod_path).cleanable(true)),
                        )
                        .child(act(
                            p,
                            cx,
                            "read-mod",
                            "扫描静态资料",
                            false,
                            |a, _, cx| {
                                let input = a.mod_path.read(cx).value().trim().to_owned();
                                let path = if !input.is_empty() {
                                    PathBuf::from(input.trim_matches('"'))
                                } else if let Some(d) = &a.state.mod_env.game_dir {
                                    d.join("mods")
                                } else {
                                    a.studio_error("未定位游戏，请填写目录");
                                    return;
                                };
                                cx.spawn(async move |this, cx| {
                                    let result = cx
                                        .background_executor()
                                        .spawn(async move { scan_mods(&path) })
                                        .await;
                                    let _ = this.update(cx, |a, cx| {
                                        match result {
                                            Ok(m) => {
                                                let n = m.len();
                                                if let Some(e) = m.first() {
                                                    a.studio.category = e.category.clone();
                                                }
                                                a.studio.mods = m;
                                                a.studio.page = 0;
                                                a.show_toast_text(
                                                    true,
                                                    format!("已导入 {n} 条静态定义"),
                                                );
                                            }
                                            Err(e) => a.studio_error(e),
                                        }
                                        cx.notify();
                                    });
                                })
                                .detach();
                            },
                        )),
                ),
        );
        if entries.is_empty() {
            outer =
                outer.child(panel(p).child(label(p, "本分类没有匹配记录，试试其他名称或编号。")));
        }
        for i in range(self.studio.page, entries.len(), 10) {
            let e = entries[i];
            let src = e.source.clone();
            let mut title = row();
            let id = e.key[1..].parse().unwrap_or(0);
            let key_lower = e.key.to_ascii_lowercase();
            let icon: Option<std::sync::Arc<Image>> = match e.key.as_bytes().first().copied().unwrap_or(0) {
                b'T' => self.state.trinket_image(id),
                b'K' => self.state.unlockable_by_key(&key_lower).or_else(|| {
                    self.state.unlockable_by_key(if e.category == "符文与魂石" {
                        "cat_rune"
                    } else {
                        "cat_card"
                    })
                }),
                b'P' => self
                    .state
                    .unlockable_by_key(&key_lower)
                    .or_else(|| self.state.unlockable_by_key("cat_pill")),
                b'U' => self
                    .state
                    .unlockable_by_key(&key_lower)
                    .or_else(|| self.state.unlockable_by_key("cat_pickup")),
                b'M' => {
                    let eid = id >> 20;
                    let var = (id >> 8) & 4095;
                    self.state
                        .boss_image_from_entity(eid, var)
                        .or_else(|| self.state.unlockable_by_key(&format!("boss_{eid}_{var}")))
                        .or_else(|| self.state.unlockable_by_key(&format!("boss_{eid}")))
                }
                _ => e
                    .items
                    .first()
                    .and_then(|&cid| self.state.item_image(cid))
                    .or_else(|| {
                        self.state
                            .catalog
                            .unlockables
                            .iter()
                            .find(|u| u.id.eq_ignore_ascii_case(&e.key))
                            .and_then(|u| {
                                self.state.unlockable_image(&u.id, u.category, u.numeric_id)
                            })
                    })
                    .or_else(|| match e.category.as_str() {
                        "宝箱" => self.state.unlockable_by_key("cat_chest"),
                        "诅咒" => self.state.item_image(260),
                        "种子效果" | "特殊种子" => self.state.item_image(105),
                        "专用机器" | "乞丐" => self.state.unlockable_by_key("cat_coin"),
                        "岩石" => self.state.item_image(90),
                        "掉落物" => self.state.unlockable_by_key("cat_heart"),
                        _ => None,
                    }),
            };
            if let Some(im) = icon {
                title = title.child(
                    img(im)
                        .w(px(40.))
                        .h(px(40.))
                        .flex_shrink_0()
                        .object_fit(ObjectFit::Contain),
                );
            }
            title = title
                .child(
                    div()
                        .text_base()
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text)
                        .child(e.name.clone()),
                )
                .child(
                    div()
                        .px(px(7.))
                        .py(px(2.))
                        .rounded(px(6.))
                        .bg(p.card_alt)
                        .font_family(crate::design::tokens::FONT_MONO)
                        .text_size(px(11.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.accent)
                        .child(e.key.clone()),
                );
            if src.starts_with("https://") {
                title = title.child(act(
                    p,
                    cx,
                    format!("source{i}"),
                    "查阅来源",
                    false,
                    move |_, _, _| platform::open_external(&src),
                ));
            }
            // 语义化拆分效果主体与「模拟所需充能」/负面警示，让重点一眼可辨
            let mut detail_row = div()
                .w_full()
                .flex()
                .flex_row()
                .flex_wrap()
                .items_center()
                .gap(px(8.));
            let detail_parts: Vec<&str> = e.detail.split(" / ").collect();
            for (pi, part) in detail_parts.iter().enumerate() {
                let pt = part.trim();
                if pt.is_empty() {
                    continue;
                }
                if pt.contains("充能") {
                    detail_row = detail_row.child(
                        div()
                            .px(px(8.))
                            .py(px(2.))
                            .rounded(px(6.))
                            .bg(p.info_soft)
                            .font_family(crate::design::tokens::FONT_MONO)
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.info)
                            .child(pt.to_string()),
                    );
                } else if crate::design::editorial::is_negative_clause(pt) {
                    detail_row = detail_row.child(
                        div()
                            .px(px(8.))
                            .py(px(2.))
                            .rounded(px(6.))
                            .bg(p.danger_soft)
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.danger)
                            .child(pt.to_string()),
                    );
                } else {
                    detail_row = detail_row.child(
                        div()
                            .text_sm()
                            .font_weight(if pi == 0 {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::NORMAL
                            })
                            .text_color(if pi == 0 { p.text } else { p.text_secondary })
                            .line_height(relative(1.48))
                            .child(pt.to_string()),
                    );
                }
            }
            let mut content = panel(p).child(title).child(detail_row);
            if let Some(aid) = e.achievement {
                let method = self
                    .state
                    .catalog
                    .achievements
                    .iter()
                    .find(|a| a.id == aid)
                    .map(|a| a.unlock_method_zh.as_str())
                    .unwrap_or("待核实");
                let unlocked_ok = self
                    .state
                    .active_snapshot
                    .as_ref()
                    .map(|s| s.is_achievement_unlocked(aid));
                let mut actions = row()
                    .child(
                        div()
                            .px(px(8.))
                            .py(px(2.5))
                            .rounded(px(6.))
                            .bg(match unlocked_ok {
                                Some(true) => p.success_soft,
                                Some(false) => p.danger_soft,
                                None => p.card_alt,
                            })
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(match unlocked_ok {
                                Some(true) => p.success,
                                Some(false) => p.danger,
                                None => p.text_secondary,
                            })
                            .child(format!("成就 #{aid} · {method}")),
                    );
                if let Some(ok) = unlocked_ok {
                    actions = actions.child(act(
                        p,
                        cx,
                        format!("bookchange{i}"),
                        if ok {
                            "已解锁 · 加入取消草稿"
                        } else {
                            "加入解锁草稿"
                        },
                        false,
                        move |a, _, _| {
                            a.state.editor_patch.achievements.insert(aid, !ok);
                            a.to_draft();
                        },
                    ));
                }
                content = content.child(actions);
            }
            if e.key.starts_with('M') {
                let mut actions = row();
                if let Some(s) = &self.state.active_snapshot {
                    let [a, b, c, d] = s.bestiary.get(&id).map_or([0; 4], |e| e.values);
                    let key = e.key.clone();
                    actions = actions
                        .child(label(
                            p,
                            format!("遇见 {a}    击杀 {b}    命中 {c}    死亡 {d}"),
                        ))
                        .child(act(
                            p,
                            cx,
                            format!("monster{i}"),
                            "编辑记录",
                            false,
                            move |a, w, cx| {
                                a.studio.extra = 11;
                                a.studio.page = 0;
                                a.studio_search
                                    .update(cx, |v, c| v.set_value(key.clone(), w, c));
                                a.state.active_tab = ActiveTab::Workshop;
                                a.state.workshop_tab = WorkshopSubTab::Extras;
                            },
                        ));
                }
                content = content.child(actions);
            }
            if !e.items.is_empty() {
                let list = e.items.clone();
                content = content
                    .child(self.item_buttons(p, cx, &format!("set{i}"), &list))
                    .child(row().child(act(
                        p,
                        cx,
                        format!("set-batch{i}"),
                        "解锁组成道具",
                        false,
                        move |a, _, _| a.stage(&list, 0),
                    )));
            }
            outer = outer.child(content);
        }
        outer.into_any_element()
    }
    fn find_image(&mut self, file: PathBuf, temporary: bool, cx: &mut Context<Self>) {
        let params = self.crop_input.read(cx).value().trim().to_string();
        let crop = if params.is_empty() {
            None
        } else {
            let v = ids(&params).unwrap_or_default();
            if v.len() != 4 || v[2] == 0 || v[3] == 0 {
                self.studio_error("请清空裁剪框，或填写裁剪区域 x y 宽 高");
                if temporary {
                    let _ = fs::remove_file(file);
                }
                return;
            }
            Some((v[0], v[1], v[2], v[3]))
        };
        self.studio.request += 1;
        let request = self.studio.request;
        self.studio.results.clear();
        self.studio.color = "正在本地匹配…".into();
        let idx = self.studio.finder.take();
        let paths = self
            .state
            .icon_paths
            .iter()
            .map(|(&k, v)| (k, v.clone()))
            .collect::<Vec<_>>();
        cx.spawn(async move |this, cx| {
            let (index, found) = cx
                .background_executor()
                .spawn(async move {
                    let index = idx.unwrap_or_else(|| crate::finder::IconIndex::load(&paths));
                    let r = index.search(&file, crop);
                    if temporary {
                        let _ = fs::remove_file(&file);
                    }
                    (index, r)
                })
                .await;
            let _ = this.update(cx, |a, cx| {
                if a.studio.request != request {
                    return;
                }
                a.studio.finder = Some(index);
                a.studio.page = 0;
                a.studio.color.clear();
                match found {
                    Ok(v) if v.is_empty() => a.studio_error("没有可用的图标，请检查图标目录"),
                    Ok(v) => {
                        a.studio.results = v;
                        a.studio.color = "识图".into()
                    }
                    Err(e) => a.studio_error(e),
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub fn render_finder(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let mut colors = row();
        for &name in crate::finder::COLORS {
            let swatch = match name {
                "红" => 0xd14136,
                "橙" => 0xed8634,
                "黄" => 0xf3cf4c,
                "绿" => 0x53aa72,
                "青" => 0x46c9bc,
                "蓝" => 0x5385d5,
                "紫" => 0x9764c6,
                "粉" => 0xe88cae,
                "棕" => 0x885337,
                "白" => 0xfafaf7,
                "黑" => 0x24232b,
                _ => 0x828283,
            };
            colors = colors.child(
                row()
                    .child(
                        div()
                            .w(px(12.))
                            .h(px(12.))
                            .rounded_full()
                            .border_1()
                            .border_color(p.border)
                            .bg(rgb(swatch)),
                    )
                    .child(act(
                        p,
                        cx,
                        format!("color{name}"),
                        name,
                        self.studio.color == name,
                        move |a, _, _| {
                            a.studio.request += 1;
                            let index = a.studio.finder.get_or_insert_with(|| {
                                crate::finder::IconIndex::load(
                                    &a.state
                                        .icon_paths
                                        .iter()
                                        .map(|(&k, v)| (k, v.clone()))
                                        .collect::<Vec<_>>(),
                                )
                            });
                            a.studio.color = name.to_string();
                            a.studio.page = 0;
                            a.studio.results =
                                index.by_color(name).into_iter().map(|k| (k, 1.)).collect();
                        },
                    )),
            );
        }
        for (t, tag) in [
            ("猫", "guppy"),
            ("书", "book"),
            ("蘑菇", "mushroom"),
            ("针管", "syringe"),
            ("苍蝇", "fly"),
            ("科技", "tech"),
            ("食物", "food"),
            ("蜘蛛", "spider"),
            ("眼睛", "eye"),
            ("收藏夹", "fav"),
        ] {
            colors = colors.child(act(
                p,
                cx,
                format!("tag-{tag}"),
                t,
                self.studio.color == t,
                move |a, _, _| {
                    a.studio.request += 1;
                    a.studio.results = a
                        .state
                        .catalog
                        .items
                        .iter()
                        .filter(|x| match tag {
                            "fav" => a.studio.favorites.contains(&x.id),
                            "eye" => {
                                x.name_zh.contains('眼') || x.name_en.to_lowercase().contains("eye")
                            }
                            _ => lab()
                                .tags
                                .get(&x.id)
                                .is_some_and(|v| v.iter().any(|s| s == tag)),
                        })
                        .map(|x| (x.id, 1.))
                        .collect();
                    a.studio.page = 0;
                    a.studio.color = t.to_owned();
                },
            ));
        }
        let query = self.studio.query.trim().to_lowercase();
        let v = self
            .studio
            .results
            .iter()
            .copied()
            .filter(|(k, _)| {
                query.is_empty()
                    || item_name(&self.state.catalog, *k)
                        .to_lowercase()
                        .contains(&query)
            })
            .collect::<Vec<_>>();
        let mut results = row();
        for i in range(self.studio.page, v.len(), 24) {
            let (k, score) = v[i];
            let mut cell = div()
                .id(SharedString::from(format!("match{k}")))
                .cursor_pointer()
                .rounded(px(10.))
                .p(px(8.))
                .bg(p.card_alt)
                .hover(move |s| s.bg(p.accent_soft))
                .flex()
                .flex_col()
                .items_center()
                .gap(px(5.))
                .w(px(142.))
                .on_click(cx.listener(move |a, _, _, cx| {
                    a.state.selected_item_id = Some(k);
                    cx.notify();
                }));
            if let Some(im) = self.state.item_image(k) {
                cell = cell.child(img(im).w(px(46.)).h(px(46.)));
            }
            cell = cell.child(label(p, item_name(&self.state.catalog, k)));
            if self.studio.color == "识图" {
                cell = cell.child(label(p, format!("相似度 {:.1}%", score * 100.)));
            }
            results = results.child(cell);
        }
        panel(p).child(heading(p,"本地识图与外观筛选")).child(label(p,"选取图片、粘贴剪贴板图片，或拖入文件。让道具靠近图片中心更容易识别。可选裁剪参数按像素输入 x y 宽 高。"))
        .child(row().child(act(p,cx,"image-open","打开截图",true,|a,_,cx|{
            match platform::pick_file_with_filter_via_powershell("选择道具图片","图片|*.png;*.jpg;*.jpeg;*.webp"){
                Ok(Some(path))=>a.find_image(path,false,cx),Err(e)=>a.studio_error(e),_=>()
            }
        })).child(act(p,cx,"paste-image","粘贴图片",false,|a,_,cx|{
            match platform::clipboard_picture(){Ok(path)=>a.find_image(path,true,cx),Err(e)=>a.studio_error(e)}
        })).child(div().min_w(px(210.)).flex_1().child(Input::new(&self.crop_input).cleanable(true)))).child(colors).child(self.studio_header(p,cx,&format!("候选 · {}",self.studio.color),v.len(),24))
        .when(v.is_empty(),|el|el.child(label(p,if self.studio.color.is_empty(){"可先按颜色、外观或收藏筛选。识图在本机处理，不上传图片。"}else{"暂无匹配结果，请检查筛选词与图标目录。"})))
        .child(results).into_any_element()
    }
    pub(crate) fn dropped_image(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.state.active_tab = ActiveTab::Items;
        self.state.items_view_mode = crate::app_state::ItemsViewMode::Finder;
        self.find_image(path, false, cx)
    }
}
