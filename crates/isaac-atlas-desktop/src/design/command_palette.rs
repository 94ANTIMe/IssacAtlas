//! 全局 `Ctrl+K` 工作站命令中枢（Command Palette）。
//!
//! 支持模糊检索：
//! - 9 个主页面（`01`–`09` 或中文名）
//! - 717 件道具（直达百科并选中 Inspector）
//! - 641 项成就（直达成就解锁链并选中）
//! - 34 名角色（直达角色标记矩阵）
//! - 工作站动作：切换 4 套主题、打开本地识图、创建即时备份、打开提交预览、切换导航布局、切换减少动态、折叠/展开 Inspector。

use gpui_kit::{component::input::Input, prelude::*, *};

use crate::{
    app_state::{AchViewMode, ActiveTab, ItemsViewMode, NavLayout},
    design::{
        editorial::index_number,
        foundation::{kbd_hint, status_badge},
        motion::overlay_reveal,
        tokens::{radius, space, type_scale, EditorialTokens, FONT_MONO},
    },
    style::{AppTheme, Palette},
    ui::AtlasApp,
};

#[derive(Clone)]
pub enum PaletteAction {
    SwitchTab(ActiveTab),
    OpenItem(u32),
    OpenAchievement(u32),
    OpenCharacter(u32),
    SetTheme(AppTheme),
    OpenFinder,
    OpenLab,
    CreateQuickBackup,
    OpenCommitReview,
    ToggleNavLayout,
    CycleReduceMotion,
    ToggleInspector,
}

#[derive(Clone)]
pub struct PaletteItem {
    pub id: String,
    pub group: &'static str,
    pub code: String,
    pub title: String,
    pub subtitle: String,
    pub action: PaletteAction,
}

impl AtlasApp {
    pub fn open_command_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.command_palette_open = true;
        self.command_palette_index = 0;
        self.command_input
            .update(cx, |state, cx| {
                state.set_value("", window, cx);
                state.focus(window, cx);
            });
        cx.notify();
    }

    pub fn close_command_palette(&mut self, cx: &mut Context<Self>) {
        if self.command_palette_open {
            self.command_palette_open = false;
            self.command_palette_index = 0;
            cx.notify();
        }
    }

    pub fn build_command_palette_items(&self, query: &str) -> Vec<PaletteItem> {
        let q = query.trim().to_lowercase();
        let mut results: Vec<PaletteItem> = Vec::new();

        // 1. 页面导航（01-09）
        for tab in ActiveTab::ALL {
            let code = tab.badge_code();
            let title = tab.label_zh();
            if q.is_empty()
                || code.contains(&q)
                || title.to_lowercase().contains(&q)
                || "导航 页面 tab".contains(&q)
            {
                results.push(PaletteItem {
                    id: format!("cmd-tab-{code}"),
                    group: "页面导航",
                    code: code.to_string(),
                    title: format!("跳转至「{title}」"),
                    subtitle: format!("快捷键 Alt+{code}"),
                    action: PaletteAction::SwitchTab(tab),
                });
            }
        }

        // 2. 高频工作站动作
        let actions: [(&str, &str, &str, &str, String, PaletteAction); 7] = [
            (
                "cmd-lab",
                "动作",
                "02.6",
                "打开道具实验室（伤害/射速/概率/组合计算）",
                "百科全书 · 02.6 道具实验室".to_string(),
                PaletteAction::OpenLab,
            ),
            (
                "cmd-finder",
                "动作",
                "FIND",
                "打开本地识图（截图/颜色匹配道具）",
                "百科全书 · 本地识图".to_string(),
                PaletteAction::OpenFinder,
            ),
            (
                "cmd-commit",
                "事务",
                "DIFF",
                "打开待提交改动差异预览",
                format!("当前待提交 {} 项", self.state.editor_patch.change_count()),
                PaletteAction::OpenCommitReview,
            ),
            (
                "cmd-backup",
                "存档",
                "BAK",
                "立即为当前存档创建手动快照备份",
                "备份至本地快照目录".to_string(),
                PaletteAction::CreateQuickBackup,
            ),
            (
                "cmd-inspector",
                "视图",
                "INSP",
                "折叠或展开右侧上下文 Inspector",
                "快捷键 [ / ]".to_string(),
                PaletteAction::ToggleInspector,
            ),
            (
                "cmd-nav",
                "外观",
                "NAV",
                "切换全局导航布局（水平顶栏 / 左侧边栏）",
                format!("当前：{}", self.state.nav_layout.label_zh()),
                PaletteAction::ToggleNavLayout,
            ),
            (
                "cmd-motion",
                "外观",
                "MOT",
                "切换减少动态模式（跟随系统 / 减少 / 启用）",
                match self.state.prefs.reduce_motion {
                    None => "当前：跟随 Windows 系统".to_string(),
                    Some(true) => "当前：强制减少动态".to_string(),
                    Some(false) => "当前：强制启用克制动效".to_string(),
                },
                PaletteAction::CycleReduceMotion,
            ),
        ];
        for (id, group, code, title, sub, action) in actions {
            if q.is_empty()
                || title.to_lowercase().contains(&q)
                || sub.to_lowercase().contains(&q)
                || code.to_lowercase().contains(&q)
            {
                results.push(PaletteItem {
                    id: id.to_string(),
                    group,
                    code: code.to_string(),
                    title: title.to_string(),
                    subtitle: sub,
                    action,
                });
            }
        }

        // 3. 四套主题切换
        for theme in AppTheme::ALL {
            let label = format!("切换主题：{}", theme.label_zh());
            if q.is_empty()
                || label.to_lowercase().contains(&q)
                || theme.as_str().contains(&q)
                || "主题 theme".contains(&q)
            {
                results.push(PaletteItem {
                    id: format!("cmd-theme-{}", theme.as_str()),
                    group: "主题",
                    code: "THM".into(),
                    title: label,
                    subtitle: if self.state.theme == theme {
                        "当前激活".into()
                    } else {
                        "硬边实色主题".into()
                    },
                    action: PaletteAction::SetTheme(theme),
                });
            }
        }

        // 4. 仅在用户输入查询词时检索 717 道具 / 34 角色 / 641 成就（避免空搜索列表过长）
        if !q.is_empty() {
            let mut item_hits = 0usize;
            for item in &self.state.catalog.items {
                if item_hits >= 14 {
                    break;
                }
                let id_str = format!("c{}", item.id);
                if item.name_zh.to_lowercase().contains(&q)
                    || item.name_en.to_lowercase().contains(&q)
                    || id_str == q
                    || item.id.to_string() == q
                    || item.effect_zh.to_lowercase().contains(&q)
                {
                    results.push(PaletteItem {
                        id: format!("cmd-item-{}", item.id),
                        group: "道具图鉴",
                        code: format!("C{}", item.id),
                        title: item.name_zh.clone(),
                        subtitle: format!(
                            "{} · {}",
                            Palette::quality_label(item.quality_rep_plus),
                            item.name_en
                        ),
                        action: PaletteAction::OpenItem(item.id),
                    });
                    item_hits += 1;
                }
            }

            let mut char_hits = 0usize;
            for ch in &self.state.catalog.characters {
                if char_hits >= 8 {
                    break;
                }
                if ch.name_zh.to_lowercase().contains(&q) || ch.name_en.to_lowercase().contains(&q) {
                    results.push(PaletteItem {
                        id: format!("cmd-char-{}", ch.id),
                        group: "角色标记",
                        code: format!("P{}", ch.id),
                        title: ch.name_zh.clone(),
                        subtitle: if ch.is_tainted {
                            "里人物 · 打开标记矩阵".into()
                        } else {
                            "表人物 · 打开标记矩阵".into()
                        },
                        action: PaletteAction::OpenCharacter(ch.id),
                    });
                    char_hits += 1;
                }
            }

            let mut ach_hits = 0usize;
            for ach in &self.state.catalog.achievements {
                if ach_hits >= 10 {
                    break;
                }
                if ach.name_zh.to_lowercase().contains(&q)
                    || ach.id.to_string() == q
                    || ach.unlock_method_zh.to_lowercase().contains(&q)
                {
                    results.push(PaletteItem {
                        id: format!("cmd-ach-{}", ach.id),
                        group: "成就解锁链",
                        code: format!("#{}", ach.id),
                        title: ach.name_zh.clone(),
                        subtitle: ach.unlock_method_zh.clone(),
                        action: PaletteAction::OpenAchievement(ach.id),
                    });
                    ach_hits += 1;
                }
            }
        }

        results.truncate(28);
        results
    }

    pub fn execute_palette_action(
        &mut self,
        action: PaletteAction,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.command_palette_open = false;
        self.command_palette_index = 0;
        match action {
            PaletteAction::SwitchTab(tab) => {
                self.state.active_tab = tab;
                self.pages.full_object_item = None;
                self.state.bump_motion();
            }
            PaletteAction::OpenItem(id) => {
                self.state.active_tab = ActiveTab::Items;
                self.state.items_view_mode = ItemsViewMode::Browse;
                self.pages.item = Some(id);
                self.pages.inspector_open = true;
                self.pages.full_object_item = None;
                self.state.bump_motion();
            }
            PaletteAction::OpenAchievement(id) => {
                self.state.active_tab = ActiveTab::Achievements;
                self.state.ach_view_mode = AchViewMode::Achievements;
                self.pages.ach = Some(id);
                self.pages.inspector_open = true;
                self.state.bump_motion();
            }
            PaletteAction::OpenCharacter(id) => {
                self.state.active_tab = ActiveTab::Characters;
                self.state.selected_character_id = Some(id);
                self.pages.inspector_open = true;
                self.state.bump_motion();
            }
            PaletteAction::SetTheme(theme) => {
                self.state.set_theme(theme);
            }
            PaletteAction::OpenFinder => {
                self.state.active_tab = ActiveTab::Items;
                self.state.items_view_mode = ItemsViewMode::Finder;
                self.state.bump_motion();
            }
            PaletteAction::OpenLab => {
                self.state.active_tab = ActiveTab::Items;
                self.state.items_view_mode = ItemsViewMode::Lab;
                self.state.bump_motion();
            }
            PaletteAction::CreateQuickBackup => {
                self.state.create_manual_backup();
            }
            PaletteAction::OpenCommitReview => {
                self.to_draft();
            }
            PaletteAction::ToggleNavLayout => {
                let next = match self.state.nav_layout {
                    NavLayout::TopCapsule => NavLayout::Sidebar,
                    NavLayout::Sidebar => NavLayout::TopCapsule,
                };
                self.state.set_nav_layout(next);
            }
            PaletteAction::CycleReduceMotion => {
                let next = match self.state.prefs.reduce_motion {
                    None => Some(true),
                    Some(true) => Some(false),
                    Some(false) => None,
                };
                self.state.set_reduce_motion(next);
                crate::design::motion::sync_reduce_motion(next, cx);
            }
            PaletteAction::ToggleInspector => {
                self.pages.inspector_open = !self.pages.inspector_open;
            }
        }
        cx.notify();
    }

    pub fn render_command_palette(&self, p: Palette, cx: &mut Context<Self>) -> AnyElement {
        let et = EditorialTokens::from_palette(p);
        let query = self.command_input.read(cx).value().to_string();
        let items = self.build_command_palette_items(&query);
        let selected_idx = self
            .command_palette_index
            .min(items.len().saturating_sub(1));
        let reduced = crate::design::motion::is_reduced_motion(cx);

        let mut list = div()
            .id("cmd-palette-list")
            .w_full()
            .max_h(px(380.))
            .overflow_y_scroll()
            .px(space::S2)
            .py(space::S2)
            .flex()
            .flex_col()
            .gap(px(2.));

        if items.is_empty() {
            list = list.child(
                div()
                    .p(space::S6)
                    .text_size(type_scale::BODY)
                    .text_color(p.text_muted)
                    .child("未匹配到页面、道具、成就或工作站命令，请尝试输入编号（如 C105 / #433 / 03）或中文名称。"),
            );
        } else {
            for (idx, item) in items.iter().enumerate() {
                let active = idx == selected_idx;
                let action = item.action.clone();
                list = list.child(
                    div()
                        .id(SharedString::from(item.id.clone()))
                        .w_full()
                        .cursor_pointer()
                        .rounded(px(10.))
                        .px(space::S3)
                        .py(space::S2)
                        .bg(if active { p.card_selected } else { rgba(0x00000000) })
                        .hover(move |s| s.bg(p.card_hover))
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(space::S2)
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.execute_palette_action(action.clone(), w, cx);
                        }))
                        .child(
                            div()
                                .w(px(6.))
                                .h(px(6.))
                                .rounded(radius::DOT)
                                .flex_shrink_0()
                                .bg(if active {
                                    et.accent_primary
                                } else {
                                    rgba(0x00000000)
                                }),
                        )
                        .child(index_number(p, item.code.clone(), active))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(1.))
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(type_scale::BODY)
                                        .font_weight(if active {
                                            FontWeight::BOLD
                                        } else {
                                            FontWeight::MEDIUM
                                        })
                                        .text_color(p.text)
                                        .child(item.title.clone()),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(type_scale::CAPTION)
                                        .text_color(p.text_muted)
                                        .child(item.subtitle.clone()),
                                ),
                        )
                        .child(status_badge(
                            item.group,
                            p.text_secondary,
                            p.card_alt,
                            p.border,
                        )),
                );
            }
        }

        let panel = div()
            .id("cmd-palette-panel")
            .w(px(640.))
            .max_w(relative(0.92))
            .bg(p.card)
            .border_1()
            .border_color(p.border)
            .rounded(radius::OVERLAY)
            .shadow(p.modal_shadows())
            .flex()
            .flex_col()
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
            .child(
                div()
                    .w_full()
                    .px(space::S4)
                    .pt(space::S4)
                    .pb(space::S2)
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(space::S2)
                    .child(index_number(p, "CMD", true))
                    .child(
                        div()
                            .flex_1()
                            .font_family(FONT_MONO)
                            .text_size(type_scale::CAPTION)
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text)
                            .child("ISAACATLAS · 工作站命令中枢"),
                    )
                    .child(kbd_hint(p, "↑↓"))
                    .child(kbd_hint(p, "Enter"))
                    .child(kbd_hint(p, "Esc")),
            )
            .child(
                div()
                    .w_full()
                    .px(space::S4)
                    .pb(space::S2)
                    .child(
                        div()
                            .rounded(radius::SEARCH)
                            .overflow_hidden()
                            .child(Input::new(&self.command_input).cleanable(true)),
                    ),
            )
            .child(list);

        div()
            .id("cmd-palette-backdrop")
            .absolute()
            .inset_0()
            .bg(p.scrim)
            .flex()
            .items_start()
            .justify_center()
            .pt(px(76.))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.close_command_palette(cx);
                }),
            )
            .child(overlay_reveal("cmd-palette-reveal", reduced, panel))
            .into_any_element()
    }
}
