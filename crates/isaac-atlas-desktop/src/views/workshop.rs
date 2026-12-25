//! 「存档工坊」统一视图：快捷修改器 + 备份与槽位克隆管家 + 双存档 PK 对比。

use std::sync::Arc;

use gpui_kit::component::input::Input;
use gpui_kit::{prelude::*, *};
use isaac_atlas_core::{
    model::AchievementDef, EditorPreset, MarkCompletion, MarkKind, SaveSource, UnlockableCategory,
    CHALLENGES,
};

use crate::app_state::{AtlasDesktopState, EditorCategory, WorkshopSubTab};
use crate::motion;
use crate::platform::{backups_dir, open_external};
use crate::style::Palette;
use crate::ui::{mark_short_zh, pill, short_name_glyph, AtlasApp};

fn workshop_achievement_icon(
    state: &AtlasDesktopState,
    ach: &AchievementDef,
) -> Option<Arc<Image>> {
    if ach.reward_kind == "item" {
        if let Some(im) = ach.reward_ref_id.and_then(|id| state.item_image(id)) {
            return Some(im);
        }
    } else if ach.reward_kind == "trinket" {
        if let Some(im) = ach.reward_ref_id.and_then(|id| state.trinket_image(id)) {
            return Some(im);
        }
    }
    if let Some(it) = state
        .catalog
        .items
        .iter()
        .find(|i| i.achievement_id == Some(ach.id))
    {
        if let Some(im) = state.item_image(it.id) {
            return Some(im);
        }
    }
    if let Some(u) = state
        .catalog
        .unlockables
        .iter()
        .find(|u| u.achievement_id == Some(ach.id))
    {
        if let Some(im) = state.unlockable_image(&u.id, u.category, u.numeric_id) {
            return Some(im);
        }
    }
    if let Some(c) = state
        .catalog
        .characters
        .iter()
        .find(|c| c.unlock_achievement_id == Some(ach.id))
    {
        if let Some(im) = state.char_image(c.id) {
            return Some(im);
        }
    }
    if let Some(im) = ach.mark_kind.and_then(|mk| state.boss_image(mk)) {
        return Some(im);
    }
    ach.character_id.and_then(|cid| state.char_image(cid))
}

fn workshop_challenge_icon(
    state: &AtlasDesktopState,
    challenge_id: u32,
    achievement_id: Option<u32>,
    reward_zh: &str,
) -> Option<Arc<Image>> {
    if let Some(aid) = achievement_id {
        if let Some(ach) = state.catalog.achievements.iter().find(|a| a.id == aid) {
            if let Some(im) = workshop_achievement_icon(state, ach) {
                return Some(im);
            }
        }
        if let Some(it) = state
            .catalog
            .items
            .iter()
            .find(|i| i.achievement_id == Some(aid))
        {
            if let Some(im) = state.item_image(it.id) {
                return Some(im);
            }
        }
        if let Some(u) = state
            .catalog
            .unlockables
            .iter()
            .find(|u| u.achievement_id == Some(aid))
        {
            if let Some(im) = state.unlockable_image(&u.id, u.category, u.numeric_id) {
                return Some(im);
            }
        }
        if let Some(c) = state
            .catalog
            .characters
            .iter()
            .find(|c| c.unlock_achievement_id == Some(aid))
        {
            if let Some(im) = state.char_image(c.id) {
                return Some(im);
            }
        }
    }
    match challenge_id {
        7 => return state.unlockable_image("", UnlockableCategory::CardTarot, 0),
        31 => return state.item_image(214).or_else(|| state.char_image(8)),
        32 => {
            return state
                .char_image(1)
                .or_else(|| state.unlockable_image("", UnlockableCategory::Pill, 0))
        }
        34 => return state.char_image(6).or_else(|| state.trinket_image(34)),
        43 => {
            return state
                .unlockable_image("", UnlockableCategory::CardTarot, 0)
                .or_else(|| state.char_image(19))
        }
        44 => return state.item_image(580).or_else(|| state.char_image(16)),
        45 => return state.item_image(721),
        _ => {}
    }
    let cat = if reward_zh.contains("胶囊") || reward_zh.contains("药丸") {
        UnlockableCategory::Pill
    } else if reward_zh.contains("符文") || reward_zh.contains("魂石") {
        UnlockableCategory::RuneSoul
    } else if reward_zh.contains("卡") || reward_zh.contains("牌") {
        UnlockableCategory::CardTarot
    } else {
        UnlockableCategory::PickupOther
    };
    state.unlockable_image("", cat, 0)
}

impl AtlasApp {
    pub(crate) fn render_workshop(
        &mut self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let sub = self.state.workshop_tab;
        let backups_count = self.state.backups.len();
        let feedback = self.state.editor_feedback.clone();

        let review=(self.pages.review||self.state.pending_write.is_some())&&!self.state.editor_patch.is_empty();
        let body: AnyElement = if review {
            div().id("review-changes").flex_1().min_h_0().overflow_y_scroll().child(self.draft_panel(p,cx)).into_any_element()
        } else if sub==WorkshopSubTab::Advanced {self.data_sheet(p,cx)}
        else {
        let pane:AnyElement=match sub {
            WorkshopSubTab::Advanced|WorkshopSubTab::Health|WorkshopSubTab::Extras|WorkshopSubTab::Archive=>self.render_studio_workshop(p,cx),
            WorkshopSubTab::Editor => self.render_workshop_editor(p, cx).into_any_element(),
            WorkshopSubTab::Backups => self.render_workshop_backups(p, cx).into_any_element(),
            WorkshopSubTab::Compare => self.render_workshop_compare(p, cx).into_any_element(),
        };

        div().id(SharedString::from(format!("work-pane-{sub:?}"))).flex_1().min_h_0().overflow_y_scroll()
          .child(div().flex().flex_col().gap(px(10.)).when(sub==WorkshopSubTab::Editor,|el|el.child(self.draft_panel(p,cx))).child(pane)).into_any_element()
        };
        let et = crate::design::tokens::EditorialTokens::from_palette(p);
        div().size_full().min_h_0()
            .flex()
            .flex_col()
            .gap(px(10.))
            // 开放式流式子页签条（去四边硬框与垂直分割墙）
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap(px(4.))
                    .children([
                        ("03.1", WorkshopSubTab::Advanced, "数据工作台".to_string()),
                        ("03.2", WorkshopSubTab::Editor, "快捷模板".to_string()),
                        ("03.3", WorkshopSubTab::Extras, "怪物与扩展".to_string()),
                        ("03.4", WorkshopSubTab::Health, "诊断与合并".to_string()),
                        ("03.5", WorkshopSubTab::Archive, "时间机器".to_string()),
                        ("03.6", WorkshopSubTab::Backups, format!("备份克隆 ({backups_count})")),
                        ("03.7", WorkshopSubTab::Compare, "双档对比".to_string()),
                    ].into_iter().map(|(code, tab, label)| {
                        let active = tab == sub;
                        div()
                            .id(SharedString::from(format!("ws-tab-{tab:?}")))
                            .cursor_pointer()
                            .py(px(7.))
                            .px(px(11.))
                            .rounded(px(9.))
                            .bg(if active { p.card } else { rgba(0x00000000) })
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(5.))
                            .hover(|s| if active { s } else { s.bg(p.card_hover) })
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.studio_search.update(cx, |v, c| v.set_value("", w, c));
                                this.studio_value.update(cx, |v, c| v.set_value("", w, c));
                                this.studio.page = 0;
                                this.pages.review = false;
                                this.state.pending_write = None;
                                this.pages.editing = None;
                                this.state.workshop_tab = tab;
                                if matches!(tab, WorkshopSubTab::Backups | WorkshopSubTab::Archive) {
                                    this.state.refresh_backups();
                                }
                                cx.notify();
                            }))
                            .when(active, |el| {
                                el.child(div().w(px(5.)).h(px(5.)).rounded(px(999.)).bg(et.accent_primary))
                            })
                            .child(
                                div()
                                    .font_family(crate::design::tokens::FONT_MONO)
                                    .text_size(px(10.))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if active { et.accent_primary } else { p.text_muted })
                                    .child(code),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(if active { FontWeight::BOLD } else { FontWeight::MEDIUM })
                                    .text_color(if active { p.text } else { p.text_secondary })
                                    .child(label),
                            )
                    })),
            )
            // 操作反馈横幅（柔和无硬框）
            .when_some(feedback, |el, (ok, msg)| {
                el.child(
                    div()
                        .px(px(14.))
                        .py(px(9.))
                        .rounded(px(12.))
                        .bg(if ok { p.success_soft } else { p.danger_soft })
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(10.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if ok { p.success } else { p.danger })
                                .child(msg),
                        )
                        .child(
                            div()
                                .id("ws-fb-dismiss")
                                .cursor_pointer()
                                .px(px(9.))
                                .py(px(4.))
                                .rounded(px(7.))
                                .bg(p.card)
                                .text_xs()
                                .text_color(p.text_secondary)
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.state.editor_feedback = None;
                                    cx.notify();
                                }))
                                .child("知道了"),
                        ),
                )
            })
            .child(body)
            .child(self.commit_bar(p,cx,review))
    }

    // ------------------------------------------------------------------
    // 子页签 1：快捷存档修改器
    // ------------------------------------------------------------------

    fn render_workshop_editor(
        &mut self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if self.state.active_snapshot.is_none() {
            return div()
                .relative()
                .p(px(28.))
                .rounded(px(16.))
                .bg(p.card)
                .border_1()
                .border_color(p.border)
                .shadow(p.card_shadows())
                .flex()
                .flex_col()
                .items_center()
                .gap(px(10.))
                .child(motion::vektor_top_rim(0.0, p.comet_accent, 16.0))
                .child(
                    div()
                        .text_base()
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.text)
                        .child("请先在左侧选择一份本机存档，或导入 .dat 文件"),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.text_secondary)
                        .child("载入已支持的忏悔+ 存档后可预览和提交修改，覆写前自动备份。"),
                )
                .into_any_element();
        }

        let isaac_running = self.state.isaac_running;
        let is_cloud = self.state.active_save_source == Some(SaveSource::SteamCloudLocalCopy);
        let changes = self.state.editor_patch.change_count();
        let summary_lines = self.state.editor_patch.summary_lines();
        let cat = self.state.editor_category;

        let active_path = self.state.active_save_path.clone();
        let alt_slots: Vec<(u8, std::path::PathBuf)> = [1u8, 2, 3]
            .into_iter()
            .filter_map(|s| {
                let sp = self.state.sibling_slot_path(s)?;
                if active_path.as_deref() == Some(sp.as_path()) {
                    None
                } else {
                    Some((s, sp))
                }
            })
            .collect();

        let editor_body: AnyElement = match cat {
            EditorCategory::Marks => self.render_editor_marks(p, cx).into_any_element(),
            EditorCategory::Counters => self.render_editor_counters(p, cx).into_any_element(),
            EditorCategory::Achievements => {
                self.render_editor_achievements(p, cx).into_any_element()
            }
            EditorCategory::Items => self.render_editor_items(p, cx).into_any_element(),
            EditorCategory::Challenges => self.render_editor_challenges(p, cx).into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            // 顶部安全护栏 + 提交操作条
            .child(
                div()
                    .relative()
                    .p(px(16.))
                    .rounded(px(16.))
                    .bg(p.card)
                    .border_1()
                    .border_color(if isaac_running { p.danger } else { p.border })
                    .shadow(p.card_shadows())
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(motion::vektor_top_rim(
                        0.0,
                        if isaac_running {
                            p.danger
                        } else {
                            p.comet_accent
                        },
                        16.0,
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(if isaac_running {
                                        motion::vektor_status_pill(
                                            "isaac-ng.exe 运行中 · 已阻止覆写当前档",
                                            p.danger,
                                            p.danger_soft,
                                            p.danger,
                                        )
                                    } else {
                                        motion::vektor_status_pill(
                                            "游戏未运行 · 安全写入就绪",
                                            p.success,
                                            p.success_soft,
                                            p.success,
                                        )
                                    })
                                    .when(is_cloud, |el| {
                                        el.child(motion::vektor_status_pill(
                                            "Steam 云存档：关闭游戏再写 · 进游戏 Stats→Secrets 按 Alt+F2 同步成就",
                                            p.warning,
                                            p.warning_soft,
                                            p.warning,
                                        ))
                                    })
                                    .child(motion::vektor_status_pill(
                                        format!("待提交改动：{changes} 项"),
                                        if changes > 0 { p.accent } else { p.text_muted },
                                        if changes > 0 {
                                            p.accent_soft
                                        } else {
                                            p.neutral_soft
                                        },
                                        if changes > 0 { p.accent } else { p.border },
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(6.))
                                    .when(changes > 0, |el| {
                                        el.child(
                                            div()
                                                .id("ed-discard")
                                                .cursor_pointer()
                                                .px(px(10.))
                                                .py(px(6.))
                                                .rounded(px(999.))
                                                .bg(p.card_alt)
                                                .border_1()
                                                .border_color(p.border)
                                                .text_xs()
                                                .text_color(p.text_secondary)
                                                .hover(|s| s.bg(p.card_hover))
                                                .on_click(cx.listener(|this, _, _w, cx| {
                                                    this.state.editor_patch.clear();this.state.merge_draft=false;this.state.pending_write=None;
                                                    this.state.editor_feedback = None;
                                                    cx.notify();
                                                }))
                                                .child("撤销草稿"),
                                        )
                                    })
                                    // 另存到空/其他槽位（安全推荐）
                                    .children(alt_slots.into_iter().map(|(slot_num, sp)| {
                                        let disabled = changes == 0 || isaac_running;
                                        div()
                                            .id(SharedString::from(format!(
                                                "ed-save-slot-{slot_num}"
                                            )))
                                            .cursor(if disabled {
                                                CursorStyle::Arrow
                                            } else {
                                                CursorStyle::PointingHand
                                            })
                                            .px(px(11.))
                                            .py(px(6.))
                                            .rounded(px(999.))
                                            .bg(p.card_alt)
                                            .border_1()
                                            .border_color(if disabled {
                                                p.border
                                            } else {
                                                p.info
                                            })
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(if disabled { p.text_muted } else { p.info })
                                            .when(!disabled, |btn| {
                                                btn.hover(|s| s.bg(p.info_soft)).on_click(
                                                    cx.listener(move |this, _, _w, cx| {
                                                        this.state.commit_editor_patch_to_path(
                                                            &sp,
                                                            false,
                                                            &format!(
                                                                "另存修改结果至槽位 {slot_num} 前的自动备份"
                                                            ),
                                                        );
                                                        cx.notify();
                                                    }),
                                                )
                                            })
                                            .child(format!("存到槽位 {slot_num}"))
                                    }))
                                    // 另存为任意副本
                                    .child({
                                        let disabled = changes == 0;
                                        div()
                                            .id("ed-save-as")
                                            .cursor(if disabled {
                                                CursorStyle::Arrow
                                            } else {
                                                CursorStyle::PointingHand
                                            })
                                            .px(px(12.))
                                            .py(px(6.))
                                            .rounded(px(999.))
                                            .bg(p.card_alt)
                                            .border_1()
                                            .border_color(if disabled {
                                                p.border
                                            } else {
                                                p.border_strong
                                            })
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(if disabled { p.text_muted } else { p.text })
                                            .when(!disabled, |btn| {
                                                btn.hover(|s| s.bg(p.card_hover)).on_click(
                                                    cx.listener(|this, _, _w, cx| {
                                                        this.open_save_as_picker(cx);
                                                    }),
                                                )
                                            })
                                            .child("另存为副本...")
                                    })
                                    // 自动备份并覆写当前存档
                                    .child({
                                        let disabled = changes == 0 || isaac_running;
                                        div()
                                            .id("ed-commit-overwrite")
                                            .cursor(if disabled {
                                                CursorStyle::Arrow
                                            } else {
                                                CursorStyle::PointingHand
                                            })
                                            .px(px(14.))
                                            .py(px(6.))
                                            .rounded(px(999.))
                                            .bg(if disabled { p.accent_soft } else { p.accent })
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(if disabled {
                                                p.accent
                                            } else {
                                                p.on_accent
                                            })
                                            .when(!disabled, |btn| {
                                                btn.hover(|s| s.bg(p.accent_hover)).on_click(
                                                    cx.listener(|this, _, _w, cx| {
                                                        if let Some(path) =
                                                            this.state.active_save_path.clone()
                                                        {
                                                            this.state.commit_editor_patch_to_path(
                                                                &path,
                                                                true,
                                                                "快捷修改器覆写前的自动备份",
                                                            );
                                                            cx.notify();
                                                        }
                                                    }),
                                                )
                                            })
                                            .child("预览并写入当前档")
                                    }),
                            ),
                    )
                    .when(!summary_lines.is_empty(), |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap(px(6.))
                                .children(
                                    summary_lines
                                        .into_iter()
                                        .map(|l| pill(&l, p.accent, p.accent_soft)),
                                ),
                        )
                    }),
            )
            // 一键预设 Bento（严格等宽三列，避免 2+1 孤立折行）
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_stretch()
                    .gap(px(10.))
                    .children([
                        EditorPreset::UnlockAllCharacters,
                        EditorPreset::MaxDonationMachines,
                        EditorPreset::DeadGodTestSave,
                    ].into_iter().map(|preset| {
                        div()
                            .id(SharedString::from(format!("ed-preset-{preset:?}")))
                            .relative()
                            .flex_1()
                            .min_w(px(190.))
                            .cursor_pointer()
                            .p(px(12.))
                            .rounded(px(14.))
                            .bg(p.card)
                            .border_1()
                            .border_color(p.border)
                            .shadow(p.card_shadows())
                            .hover(|s| s.bg(p.card_hover).border_color(p.accent))
                            .active(|s| s.bg(p.card_active))
                            .on_click(cx.listener(move |this, _, _w, cx| {
                                this.state.apply_editor_preset(preset);
                                cx.notify();
                            }))
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(motion::vektor_top_rim(0.0, p.comet_accent, 14.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text)
                                            .child(preset.label_zh()),
                                    )
                                    .child(motion::vektor_status_pill(
                                        "载入草稿",
                                        p.accent,
                                        p.accent_soft,
                                        p.accent,
                                    )),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .line_height(relative(1.35))
                                    .child(preset.desc_zh()),
                            )
                    })),
            )
            // 编辑模块切换栏
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(px(6.))
                            .children([
                                (EditorCategory::Marks, "角色通关红标"),
                                (EditorCategory::Counters, "捐款机 / 伊甸币 / 连胜"),
                                (EditorCategory::Challenges, "45 项挑战"),
                                (EditorCategory::Items, "图鉴道具收集"),
                                (EditorCategory::Achievements, "641 项成就"),
                            ].into_iter().map(|(c, lbl)| {
                                let active = c == cat;
                                div()
                                    .id(SharedString::from(format!("ed-cat-{c:?}")))
                                    .cursor_pointer()
                                    .px(px(12.))
                                    .py(px(6.))
                                    .rounded(px(999.))
                                    .bg(if active { p.accent } else { p.card })
                                    .border_1()
                                    .border_color(if active { p.accent } else { p.border })
                                    .text_xs()
                                    .font_weight(if active {
                                        FontWeight::BOLD
                                    } else {
                                        FontWeight::MEDIUM
                                    })
                                    .text_color(if active {
                                        p.on_accent
                                    } else {
                                        p.text_secondary
                                    })
                                    .hover(|s| if active { s } else { s.bg(p.card_hover) })
                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                        this.state.editor_category = c;
                                        cx.notify();
                                    }))
                                    .child(lbl)
                            })),
                    )
                    .child({
                        let linked = self.state.editor_link_mark_achievements;
                        div()
                            .id("ed-link-ach-toggle")
                            .cursor_pointer()
                            .px(px(10.))
                            .py(px(5.))
                            .rounded(px(999.))
                            .bg(if linked { p.success_soft } else { p.card })
                            .border_1()
                            .border_color(if linked { p.success } else { p.border })
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if linked { p.success } else { p.text_secondary })
                            .on_click(cx.listener(|this, _, _w, cx| {
                                this.state.editor_link_mark_achievements =
                                    !this.state.editor_link_mark_achievements;
                                cx.notify();
                            }))
                            .child(if linked {
                                "✓ 改红标/挑战时自动联动对应奖励成就"
                            } else {
                                "○ 仅修改标记本身（不联动成就）"
                            })
                    }),
            )
            .child(editor_body)
            .into_any_element()
    }

    fn render_editor_marks(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let sel_cid = self.state.editor_selected_char_id;
        let chars: Vec<(u32, String, bool)> = self
            .state
            .catalog
            .characters
            .iter()
            .map(|c| (c.id, c.name_zh.clone(), c.is_tainted))
            .collect();
        let sel_name = chars
            .iter()
            .find(|c| c.0 == sel_cid)
            .map(|c| c.1.clone())
            .unwrap_or_else(|| format!("角色 #{sel_cid}"));
        let sel_hard_cnt = MarkKind::ALL_POST_IT
            .iter()
            .filter(|&&m| self.state.effective_mark(sel_cid, m).is_hard())
            .count();

        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(14.))
            // 顶部紧凑型全宽角色选择条（约 3-4 行紧凑芯片，彻底消除左右分栏留白）
            .child(
                div()
                    .relative()
                    .w_full()
                    .p(px(14.))
                    .rounded(px(14.))
                    .bg(p.card)
                    .border_1()
                    .border_color(p.border)
                    .shadow(p.card_shadows())
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(motion::vektor_top_rim(0.0, p.comet_accent, 14.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text_muted)
                                    .child("选择角色（34 名表/里角色）"),
                            )
                            .child(motion::vektor_status_pill(
                                format!("当前：{sel_name} · {sel_hard_cnt}/12"),
                                if sel_hard_cnt == 12 { p.success } else { p.accent },
                                if sel_hard_cnt == 12 {
                                    p.success_soft
                                } else {
                                    p.accent_soft
                                },
                                if sel_hard_cnt == 12 { p.success } else { p.accent },
                            )),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(px(5.))
                            .children(chars.into_iter().map(|(cid, name, tainted)| {
                                let active = cid == sel_cid;
                                let hard_cnt = MarkKind::ALL_POST_IT
                                    .iter()
                                    .filter(|&&m| self.state.effective_mark(cid, m).is_hard())
                                    .count();
                                let full_hard = hard_cnt == 12;
                                let (cnt_fg, cnt_bg, cnt_border) = if full_hard {
                                    (p.success, p.success_soft, p.success)
                                } else if active {
                                    (p.accent, p.accent_soft, p.accent)
                                } else {
                                    (p.text_muted, p.card, p.border)
                                };
                                div()
                                    .id(SharedString::from(format!("ed-char-{cid}")))
                                    .cursor_pointer()
                                    .px(px(7.))
                                    .py(px(4.))
                                    .rounded(px(8.))
                                    .bg(if active {
                                        p.card_selected
                                    } else {
                                        p.card_alt
                                    })
                                    .border_1()
                                    .border_color(if active { p.accent } else { p.border })
                                    .hover(|s| if active { s } else { s.bg(p.card_hover) })
                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                        this.state.editor_selected_char_id = cid;
                                        cx.notify();
                                    }))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(5.))
                                    .child(match self.state.char_image(cid) {
                                        Some(icon) => img(icon)
                                            .w(px(18.))
                                            .h(px(18.))
                                            .flex_shrink_0()
                                            .object_fit(ObjectFit::Contain)
                                            .into_any_element(),
                                        None => div()
                                            .w(px(18.))
                                            .h(px(18.))
                                            .flex_shrink_0()
                                            .rounded(px(4.))
                                            .bg(p.card)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(9.5))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text_muted)
                                            .child(short_name_glyph(&name))
                                            .into_any_element(),
                                    })
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(if active {
                                                FontWeight::BOLD
                                            } else {
                                                FontWeight::MEDIUM
                                            })
                                            .text_color(if active {
                                                p.accent
                                            } else if tainted {
                                                p.text
                                            } else {
                                                p.text_secondary
                                            })
                                            .whitespace_nowrap()
                                            .child(name),
                                    )
                                    .child(motion::vektor_status_pill(
                                        format!("{hard_cnt}/12"),
                                        cnt_fg,
                                        cnt_bg,
                                        cnt_border,
                                    ))
                            })),
                    ),
            )
            // 底部全宽 12 标记点选面板（严格 4×3 等宽网格，零右侧锯齿与底部空白）
            .child(
                div()
                    .relative()
                    .w_full()
                    .p(px(16.))
                    .rounded(px(14.))
                    .bg(p.card)
                    .border_1()
                    .border_color(p.border)
                    .shadow(p.card_shadows())
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(motion::vektor_top_rim(0.0, p.comet_accent, 14.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(match self.state.char_image(sel_cid) {
                                        Some(icon) => img(icon)
                                            .w(px(36.))
                                            .h(px(36.))
                                            .flex_shrink_0()
                                            .object_fit(ObjectFit::Contain)
                                            .into_any_element(),
                                        None => div()
                                            .w(px(36.))
                                            .h(px(36.))
                                            .flex_shrink_0()
                                            .rounded(px(8.))
                                            .bg(p.card_alt)
                                            .border_1()
                                            .border_color(p.border)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_sm()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text_muted)
                                            .child(short_name_glyph(&sel_name))
                                            .into_any_element(),
                                    })
                                    .child(
                                        div()
                                            .text_base()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text)
                                            .child(format!("{sel_name} · 12 项通关标记")),
                                    )
                                    .child(motion::vektor_status_pill(
                                        format!("{sel_hard_cnt} / 12 红标"),
                                        if sel_hard_cnt == 12 { p.success } else { p.danger },
                                        if sel_hard_cnt == 12 {
                                            p.success_soft
                                        } else {
                                            p.danger_soft
                                        },
                                        if sel_hard_cnt == 12 { p.success } else { p.danger },
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .id("ed-char-all-hard")
                                            .cursor_pointer()
                                            .px(px(10.))
                                            .py(px(5.))
                                            .rounded(px(999.))
                                            .bg(p.danger_soft)
                                            .border_1()
                                            .border_color(p.danger)
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.danger)
                                            .hover(|s| s.bg(p.card_hover))
                                            .on_click(cx.listener(move |this, _, _w, cx| {
                                                this.state.set_char_all_marks(
                                                    sel_cid,
                                                    MarkCompletion::Hard,
                                                );
                                                cx.notify();
                                            }))
                                            .child("全部困难红标"),
                                    )
                                    .child(
                                        div()
                                            .id("ed-char-clear-all")
                                            .cursor_pointer()
                                            .px(px(10.))
                                            .py(px(5.))
                                            .rounded(px(999.))
                                            .bg(p.card_alt)
                                            .border_1()
                                            .border_color(p.border)
                                            .text_xs()
                                            .text_color(p.text_secondary)
                                            .hover(|s| s.bg(p.card_hover))
                                            .on_click(cx.listener(move |this, _, _w, cx| {
                                                this.state.set_char_all_marks(
                                                    sel_cid,
                                                    MarkCompletion::NotBeaten,
                                                );
                                                cx.notify();
                                            }))
                                            .child("全部清空"),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.text_muted)
                            .child("点击任意标记卡片循环切换：未通关 → 困难红标 → 普通 → 未通关。"),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .children(MarkKind::ALL_POST_IT.chunks(4).map(|row_marks| {
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .flex()
                                    .flex_row()
                                    .items_stretch()
                                    .gap(px(8.))
                                    .children(row_marks.iter().copied().map(|mk| {
                                        let eff = self.state.effective_mark(sel_cid, mk);
                                        let dirty = self
                                            .state
                                            .editor_patch
                                            .marks
                                            .contains_key(&(sel_cid, mk));
                                        let (fg, bg) = p.mark_colors(eff);
                                        let pill_border = match eff {
                                            MarkCompletion::NotBeaten => p.border,
                                            _ => fg,
                                        };
                                        let status_txt = match eff {
                                            MarkCompletion::Hard => "困难红标",
                                            MarkCompletion::Normal => "普通",
                                            MarkCompletion::NotBeaten => "未通关",
                                        };
                                        div()
                                            .id(SharedString::from(format!(
                                                "ed-mk-{sel_cid}-{mk:?}"
                                            )))
                                            .flex_1()
                                            .min_w_0()
                                            .cursor_pointer()
                                            .p(px(11.))
                                            .rounded(px(12.))
                                            .bg(bg)
                                            .border_1()
                                            .border_color(if dirty { p.accent } else { p.border })
                                            .hover(|s| s.border_color(p.accent))
                                            .on_click(cx.listener(move |this, _, _w, cx| {
                                                this.state.cycle_draft_mark(sel_cid, mk);
                                                cx.notify();
                                            }))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(9.))
                                            .child(match self.state.boss_image(mk) {
                                                Some(icon) => img(icon)
                                                    .w(px(28.))
                                                    .h(px(28.))
                                                    .flex_shrink_0()
                                                    .object_fit(ObjectFit::Contain)
                                                    .into_any_element(),
                                                None => div()
                                                    .w(px(28.))
                                                    .h(px(28.))
                                                    .flex_shrink_0()
                                                    .rounded(px(6.))
                                                    .bg(p.card)
                                                    .border_1()
                                                    .border_color(p.border)
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .text_size(px(10.))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(fg)
                                                    .child(short_name_glyph(mark_short_zh(mk)))
                                                    .into_any_element(),
                                            })
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .flex()
                                                    .flex_col()
                                                    .items_start()
                                                    .gap(px(4.))
                                                    .child(
                                                        div()
                                                            .w_full()
                                                            .text_xs()
                                                            .font_weight(FontWeight::BOLD)
                                                            .text_color(p.text)
                                                            .truncate()
                                                            .child(mark_short_zh(mk)),
                                                    )
                                                    .child(motion::vektor_status_pill(
                                                        if dirty {
                                                            format!("{status_txt} *")
                                                        } else {
                                                            status_txt.to_string()
                                                        },
                                                        fg,
                                                        p.card,
                                                        pill_border,
                                                    )),
                                            )
                                    }))
                            })),
                    ),
            )
    }

    fn render_editor_counters(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let orig = self
            .state
            .active_snapshot
            .as_ref()
            .map(|s| s.stats.clone())
            .unwrap_or_default();
        let eff = self.state.effective_stats();

        let step_btn = |id: &'static str, label: &'static str, handler: fn(&mut AtlasApp)| {
            div()
                .id(id)
                .cursor_pointer()
                .px(px(9.))
                .py(px(5.))
                .rounded(px(8.))
                .bg(p.card_alt)
                .border_1()
                .border_color(p.border)
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.text)
                .hover(|s| s.bg(p.card_hover).border_color(p.accent))
                .on_click(cx.listener(move |this, _, _w, cx| {
                    handler(this);
                    cx.notify();
                }))
                .child(label)
        };

        let card_shell = |title: &'static str,
                          note: &'static str,
                          orig_str: String,
                          cur_str: String,
                          dirty: bool,
                          progress: Option<f32>,
                          buttons: Vec<Stateful<Div>>| {
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .h_full()
                .p(px(16.))
                .rounded(px(14.))
                .bg(p.card)
                .border_1()
                .border_color(if dirty { p.accent } else { p.border })
                .shadow(p.card_shadows())
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(motion::vektor_top_rim(
                    0.0,
                    if dirty { p.accent } else { p.comet_accent },
                    14.0,
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text)
                                .child(title),
                        )
                        .child(motion::vektor_status_pill(
                            format!("原值 {orig_str}"),
                            p.text_muted,
                            p.neutral_soft,
                            p.border,
                        )),
                )
                .child(
                    div()
                        .text_2xl()
                        .font_weight(FontWeight::BOLD)
                        .text_color(if dirty { p.accent } else { p.text })
                        .child(cur_str),
                )
                .when_some(progress, |el, ratio| {
                    el.child(
                        div()
                            .w_full()
                            .h(px(5.))
                            .rounded(px(999.))
                            .bg(p.card_alt)
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(ratio.clamp(0.0, 1.0)))
                                    .rounded(px(999.))
                                    .bg(if dirty { p.accent } else { p.warning }),
                            ),
                    )
                })
                .child(div().text_xs().text_color(p.text_muted).child(note))
                .child(
                    div()
                        .mt_auto()
                        .pt(px(8.))
                        .border_t_1()
                        .border_color(p.border)
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .gap(px(6.))
                        .children(buttons),
                )
        };

        let cards = [
            card_shell(
                "商店捐款机（0–999）",
                "最高限制 999 防止进游戏投币满 1000 炸机清零。",
                orig.shop_donation_coins.to_string(),
                format!("{} 金币", eff.shop_donation_coins),
                self.state.editor_patch.shop_donation_coins.is_some(),
                Some(eff.shop_donation_coins as f32 / 999.0),
                vec![
                    step_btn("ed-sd-m100", "-100", |a| {
                        let v = a.state.effective_stats().shop_donation_coins;
                        a.state.set_draft_shop_donation(v.saturating_sub(100));
                    }),
                    step_btn("ed-sd-m10", "-10", |a| {
                        let v = a.state.effective_stats().shop_donation_coins;
                        a.state.set_draft_shop_donation(v.saturating_sub(10));
                    }),
                    step_btn("ed-sd-p10", "+10", |a| {
                        let v = a.state.effective_stats().shop_donation_coins;
                        a.state.set_draft_shop_donation(v.saturating_add(10));
                    }),
                    step_btn("ed-sd-p100", "+100", |a| {
                        let v = a.state.effective_stats().shop_donation_coins;
                        a.state.set_draft_shop_donation(v.saturating_add(100));
                    }),
                    step_btn("ed-sd-999", "拉满 999", |a| {
                        a.state.set_draft_shop_donation(999);
                    }),
                ],
            ),
            card_shell(
                "贪婪捐款机（0–1000）",
                "设 999 进贪婪再投 1 枚稳触解锁店主，或直接设 1000。",
                orig.greed_donation_coins.to_string(),
                format!("{} 金币", eff.greed_donation_coins),
                self.state.editor_patch.greed_donation_coins.is_some(),
                Some(eff.greed_donation_coins as f32 / 1000.0),
                vec![
                    step_btn("ed-gd-m100", "-100", |a| {
                        let v = a.state.effective_stats().greed_donation_coins;
                        a.state.set_draft_greed_donation(v.saturating_sub(100));
                    }),
                    step_btn("ed-gd-p100", "+100", |a| {
                        let v = a.state.effective_stats().greed_donation_coins;
                        a.state.set_draft_greed_donation(v.saturating_add(100));
                    }),
                    step_btn("ed-gd-999", "设 999", |a| {
                        a.state.set_draft_greed_donation(999);
                    }),
                    step_btn("ed-gd-1000", "拉满 1000", |a| {
                        a.state.set_draft_greed_donation(1000);
                    }),
                ],
            ),
            card_shell(
                "伊甸代币（Eden Tokens）",
                "用于开局游玩表伊甸与堕化伊甸。",
                orig.eden_tokens.to_string(),
                format!("{} 枚", eff.eden_tokens),
                self.state.editor_patch.eden_tokens.is_some(),
                None,
                vec![
                    step_btn("ed-et-m10", "-10", |a| {
                        let v = a.state.effective_stats().eden_tokens;
                        a.state.set_draft_eden_tokens(v.saturating_sub(10));
                    }),
                    step_btn("ed-et-p10", "+10", |a| {
                        let v = a.state.effective_stats().eden_tokens;
                        a.state.set_draft_eden_tokens(v.saturating_add(10));
                    }),
                    step_btn("ed-et-p100", "+100", |a| {
                        let v = a.state.effective_stats().eden_tokens;
                        a.state.set_draft_eden_tokens(v.saturating_add(100));
                    }),
                    step_btn("ed-et-999", "设 999", |a| {
                        a.state.set_draft_eden_tokens(999);
                    }),
                ],
            ),
            card_shell(
                "当前连胜 / 最高连胜",
                "支持修复误退导致的负连胜或微调连胜计数。",
                format!("{} / {}", orig.win_streak, orig.best_streak),
                format!("{} / {}", eff.win_streak, eff.best_streak),
                self.state.editor_patch.win_streak.is_some()
                    || self.state.editor_patch.best_streak.is_some(),
                None,
                vec![
                    step_btn("ed-ws-0", "连胜归零", |a| {
                        a.state.set_draft_win_streak(0);
                    }),
                    step_btn("ed-ws-p1", "连胜 +1", |a| {
                        let v = a.state.effective_stats().win_streak;
                        a.state.set_draft_win_streak(v + 1);
                    }),
                    step_btn("ed-ws-p5", "连胜 +5", |a| {
                        let v = a.state.effective_stats().win_streak;
                        a.state.set_draft_win_streak(v + 5);
                    }),
                    step_btn("ed-bs-sync", "最高连胜同步", |a| {
                        let v = a.state.effective_stats().win_streak.max(0) as u32;
                        let best = a.state.effective_stats().best_streak.max(v);
                        a.state.set_draft_best_streak(best);
                    }),
                ],
            ),
        ];

        let [c0, c1, c2, c3] = cards;

        // 严格 2×2 等宽等高网格，彻底消除 3+1 孤立行
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .items_stretch()
                    .gap(px(12.))
                    .child(c0)
                    .child(c1),
            )
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .items_stretch()
                    .gap(px(12.))
                    .child(c2)
                    .child(c3),
            )
    }

    fn render_editor_challenges(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .p(px(14.))
            .rounded(px(14.))
            .bg(p.card)
            .border_1()
            .border_color(p.border)
            .shadow(p.card_shadows())
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(motion::vektor_top_rim(0.0, p.comet_accent, 14.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.text)
                            .child("点击任意挑战卡片切换完成状态（45 项）"),
                    )
                    .child(
                        div()
                            .id("ed-ch-all-done")
                            .cursor_pointer()
                            .px(px(10.))
                            .py(px(5.))
                            .rounded(px(999.))
                            .bg(p.success_soft)
                            .border_1()
                            .border_color(p.success)
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.success)
                            .on_click(cx.listener(|this, _, _w, cx| {
                                for c in CHALLENGES {
                                    if !this.state.effective_challenge_completed(c.id) {
                                        this.state.toggle_draft_challenge(c.id);
                                    }
                                }
                                cx.notify();
                            }))
                            .child("一键全部完成"),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .children(CHALLENGES.chunks(3).map(|chunk| {
                        let fillers = 3usize.saturating_sub(chunk.len());
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .items_stretch()
                            .gap(px(8.))
                            .children(chunk.iter().map(|ch| {
                                let cid = ch.id;
                                let done = self.state.effective_challenge_completed(cid);
                                let dirty =
                                    self.state.editor_patch.completed_challenges.contains_key(&cid);
                                div()
                                    .id(SharedString::from(format!("ed-ch-{cid}")))
                                    .flex_1()
                                    .min_w_0()
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(8.))
                                    .rounded(px(10.))
                                    .bg(if done { p.success_soft } else { p.card_alt })
                                    .border_1()
                                    .border_color(if dirty {
                                        p.accent
                                    } else if done {
                                        p.success
                                    } else {
                                        p.border
                                    })
                                    .hover(|s| s.border_color(p.accent))
                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                        this.state.toggle_draft_challenge(cid);
                                        cx.notify();
                                    }))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(
                                                match workshop_challenge_icon(
                                                    &self.state,
                                                    cid,
                                                    ch.achievement_id,
                                                    ch.reward_zh,
                                                ) {
                                                    Some(icon) => img(icon)
                                                        .w(px(22.))
                                                        .h(px(22.))
                                                        .flex_shrink_0()
                                                        .object_fit(ObjectFit::Contain)
                                                        .into_any_element(),
                                                    None => div()
                                                        .w(px(22.))
                                                        .h(px(22.))
                                                        .flex_shrink_0()
                                                        .rounded(px(5.))
                                                        .bg(p.card)
                                                        .border_1()
                                                        .border_color(p.border)
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .text_size(px(9.5))
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(p.text_muted)
                                                        .child(format!("{cid:02}"))
                                                        .into_any_element(),
                                                },
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .text_xs()
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(p.text)
                                                    .truncate()
                                                    .child(format!("#{cid:02} {}", ch.name_zh)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(if done { p.success } else { p.text_muted })
                                            .child(if done { "✓" } else { "○" }),
                                    )
                            }))
                            .children((0..fillers).map(|_| div().flex_1().min_w_0()))
                    })),
            )
    }

    fn render_editor_items(&mut self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let kw = self.state.editor_search_query.trim().to_ascii_lowercase();
        let filtered: Vec<_> = self
            .state
            .catalog
            .items
            .iter()
            .filter(|i| {
                kw.is_empty()
                    || i.name_zh.to_ascii_lowercase().contains(&kw)
                    || i.name_en.to_ascii_lowercase().contains(&kw)
                    || i.id.to_string().contains(&kw)
            })
            .cloned()
            .collect();
        let per_page = 39usize;
        let total_pages = filtered.len().div_ceil(per_page).max(1);
        let page = self.state.editor_item_page.min(total_pages - 1);
        self.state.editor_item_page = page;
        let slice = &filtered[page * per_page..((page + 1) * per_page).min(filtered.len())];

        div()
            .relative()
            .p(px(14.))
            .rounded(px(14.))
            .bg(p.card)
            .border_1()
            .border_color(p.border)
            .shadow(p.card_shadows())
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(motion::vektor_top_rim(0.0, p.comet_accent, 14.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(220.))
                            .rounded(px(8.))
                            .bg(p.input_bg)
                            .child(Input::new(&self.editor_search_input).cleanable(true)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .id("ed-item-prev")
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(5.))
                                    .rounded(px(8.))
                                    .bg(p.card_alt)
                                    .text_xs()
                                    .text_color(p.text)
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.state.editor_item_page =
                                            this.state.editor_item_page.saturating_sub(1);
                                        cx.notify();
                                    }))
                                    .child("上一页"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child(format!("{}/{total_pages}", page + 1)),
                            )
                            .child(
                                div()
                                    .id("ed-item-next")
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(5.))
                                    .rounded(px(8.))
                                    .bg(p.card_alt)
                                    .text_xs()
                                    .text_color(p.text)
                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                        if this.state.editor_item_page + 1 < total_pages {
                                            this.state.editor_item_page += 1;
                                        }
                                        cx.notify();
                                    }))
                                    .child("下一页"),
                            ),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .children(slice.chunks(3).map(|chunk| {
                        let fillers = 3usize.saturating_sub(chunk.len());
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .items_stretch()
                            .gap(px(6.))
                            .children(chunk.iter().map(|item| {
                                let iid = item.id;
                                let collected = self.state.effective_item_collected(iid);
                                let dirty =
                                    self.state.editor_patch.collected_items.contains_key(&iid);
                                div()
                                    .id(SharedString::from(format!("ed-it-{iid}")))
                                    .flex_1()
                                    .min_w_0()
                                    .cursor_pointer()
                                    .px(px(9.))
                                    .py(px(7.))
                                    .rounded(px(10.))
                                    .bg(if collected { p.success_soft } else { p.card_alt })
                                    .border_1()
                                    .border_color(if dirty {
                                        p.accent
                                    } else if collected {
                                        p.success
                                    } else {
                                        p.border
                                    })
                                    .hover(|s| s.border_color(p.accent))
                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                        this.state.toggle_draft_item_collected(iid);
                                        cx.notify();
                                    }))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .gap(px(6.))
                                    .child(match self.state.item_image(iid) {
                                        Some(icon) => img(icon)
                                            .w(px(22.))
                                            .h(px(22.))
                                            .flex_shrink_0()
                                            .object_fit(ObjectFit::Contain)
                                            .into_any_element(),
                                        None => div()
                                            .w(px(22.))
                                            .h(px(22.))
                                            .flex_shrink_0()
                                            .rounded(px(5.))
                                            .bg(p.card)
                                            .border_1()
                                            .border_color(p.border)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(px(9.))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.text_muted)
                                            .child(format!("{iid}"))
                                            .into_any_element(),
                                    })
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_xs()
                                            .text_color(p.text)
                                            .truncate()
                                            .child(format!("C{iid} {}", item.name_zh)),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(if collected {
                                                p.success
                                            } else {
                                                p.text_muted
                                            })
                                            .child(if collected { "✓" } else { "○" }),
                                    )
                            }))
                            .children((0..fillers).map(|_| div().flex_1().min_w_0()))
                    })),
            )
    }

    fn render_editor_achievements(
        &mut self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let kw = self.state.editor_search_query.trim().to_ascii_lowercase();
        let filtered: Vec<_> = self
            .state
            .catalog
            .achievements
            .iter()
            .filter(|a| {
                kw.is_empty()
                    || a.name_zh.to_ascii_lowercase().contains(&kw)
                    || a.name_en
                        .as_deref()
                        .unwrap_or("")
                        .to_ascii_lowercase()
                        .contains(&kw)
                    || a.id.to_string().contains(&kw)
            })
            .cloned()
            .collect();
        let per_page = 36usize;
        let total_pages = filtered.len().div_ceil(per_page).max(1);
        let page = self.state.editor_ach_page.min(total_pages - 1);
        self.state.editor_ach_page = page;
        let slice = &filtered[page * per_page..((page + 1) * per_page).min(filtered.len())];

        div()
            .relative()
            .p(px(14.))
            .rounded(px(14.))
            .bg(p.card)
            .border_1()
            .border_color(p.border)
            .shadow(p.card_shadows())
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(motion::vektor_top_rim(0.0, p.comet_accent, 14.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(220.))
                            .rounded(px(8.))
                            .bg(p.input_bg)
                            .child(Input::new(&self.editor_search_input).cleanable(true)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .id("ed-ach-prev")
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(5.))
                                    .rounded(px(8.))
                                    .bg(p.card_alt)
                                    .text_xs()
                                    .text_color(p.text)
                                    .on_click(cx.listener(|this, _, _w, cx| {
                                        this.state.editor_ach_page =
                                            this.state.editor_ach_page.saturating_sub(1);
                                        cx.notify();
                                    }))
                                    .child("上一页"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child(format!("{}/{total_pages}", page + 1)),
                            )
                            .child(
                                div()
                                    .id("ed-ach-next")
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(5.))
                                    .rounded(px(8.))
                                    .bg(p.card_alt)
                                    .text_xs()
                                    .text_color(p.text)
                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                        if this.state.editor_ach_page + 1 < total_pages {
                                            this.state.editor_ach_page += 1;
                                        }
                                        cx.notify();
                                    }))
                                    .child("下一页"),
                            ),
                    ),
            )
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .children(slice.chunks(2).map(|chunk| {
                        let fillers = 2usize.saturating_sub(chunk.len());
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .flex_row()
                            .items_stretch()
                            .gap(px(6.))
                            .children(chunk.iter().map(|ach| {
                                let aid = ach.id;
                                let unlocked = self.state.effective_achievement(aid);
                                let dirty = self.state.editor_patch.achievements.contains_key(&aid);
                                div()
                                    .id(SharedString::from(format!("ed-ach-{aid}")))
                                    .flex_1()
                                    .min_w_0()
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(7.))
                                    .rounded(px(10.))
                                    .bg(if unlocked { p.success_soft } else { p.card_alt })
                                    .border_1()
                                    .border_color(if dirty {
                                        p.accent
                                    } else if unlocked {
                                        p.success
                                    } else {
                                        p.border
                                    })
                                    .hover(|s| s.border_color(p.accent))
                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                        this.state.toggle_draft_achievement(aid);
                                        cx.notify();
                                    }))
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(
                                                match workshop_achievement_icon(&self.state, ach) {
                                                    Some(icon) => img(icon)
                                                        .w(px(22.))
                                                        .h(px(22.))
                                                        .flex_shrink_0()
                                                        .object_fit(ObjectFit::Contain)
                                                        .into_any_element(),
                                                    None => div()
                                                        .w(px(22.))
                                                        .h(px(22.))
                                                        .flex_shrink_0()
                                                        .rounded(px(5.))
                                                        .bg(p.card)
                                                        .border_1()
                                                        .border_color(p.border)
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .text_size(px(9.))
                                                        .font_weight(FontWeight::BOLD)
                                                        .text_color(p.text_muted)
                                                        .child(format!("#{aid}"))
                                                        .into_any_element(),
                                                },
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .text_xs()
                                                    .text_color(p.text)
                                                    .truncate()
                                                    .child(format!("#{aid} {}", ach.name_zh)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(if unlocked {
                                                p.success
                                            } else {
                                                p.text_muted
                                            })
                                            .child(if unlocked { "✓" } else { "○" }),
                                    )
                            }))
                            .children((0..fillers).map(|_| div().flex_1().min_w_0()))
                    })),
            )
    }

    // ------------------------------------------------------------------
    // 子页签 2：备份管家与槽位克隆
    // ------------------------------------------------------------------

    fn render_workshop_backups(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let has_save = self.state.active_save_path.is_some();
        let backups = self.state.backups.clone();
        let bk_dir_str = backups_dir().to_string_lossy().to_string();

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            // 顶部快捷动作：手动快照 + 槽位克隆
            .child(
                div()
                    .relative()
                    .p(px(16.))
                    .rounded(px(16.))
                    .bg(p.card)
                    .border_1()
                    .border_color(p.border)
                    .shadow(p.card_shadows())
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .child(motion::vektor_top_rim(0.0, p.comet_accent, 16.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text)
                                    .child("时间戳快照备份 & 槽位一键克隆"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child("可以把 1 号主档完整克隆到 2/3 号槽位当实验档，所有覆写前都会先自动留档。"),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(px(6.))
                            .child(
                                div()
                                    .id("bk-create-now")
                                    .cursor(if has_save {
                                        CursorStyle::PointingHand
                                    } else {
                                        CursorStyle::Arrow
                                    })
                                    .px(px(12.))
                                    .py(px(6.))
                                    .rounded(px(999.))
                                    .bg(if has_save { p.accent } else { p.accent_soft })
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if has_save { p.on_accent } else { p.accent })
                                    .when(has_save, |el| {
                                        el.hover(|s| s.bg(p.accent_hover)).on_click(cx.listener(
                                            |this, _, _w, cx| {
                                                this.state.create_manual_backup();
                                                cx.notify();
                                            },
                                        ))
                                    })
                                    .child("立即备份当前存档"),
                            )
                            .children([1u8, 2, 3].into_iter().map(|slot| {
                                div()
                                    .id(SharedString::from(format!("bk-clone-{slot}")))
                                    .cursor(if has_save {
                                        CursorStyle::PointingHand
                                    } else {
                                        CursorStyle::Arrow
                                    })
                                    .px(px(10.))
                                    .py(px(6.))
                                    .rounded(px(999.))
                                    .bg(p.card_alt)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(if has_save { p.text } else { p.text_muted })
                                    .when(has_save, |el| {
                                        el.hover(|s| s.bg(p.card_hover).border_color(p.accent))
                                            .on_click(cx.listener(move |this, _, _w, cx| {
                                                this.state.clone_current_save_to_slot(slot);
                                                cx.notify();
                                            }))
                                    })
                                    .child(format!("克隆到槽位 {slot}"))
                            }))
                            .child(
                                div()
                                    .id("bk-open-dir")
                                    .cursor_pointer()
                                    .px(px(10.))
                                    .py(px(6.))
                                    .rounded(px(999.))
                                    .bg(p.card_alt)
                                    .border_1()
                                    .border_color(p.border)
                                    .text_xs()
                                    .text_color(p.text_secondary)
                                    .hover(|s| s.bg(p.card_hover))
                                    .on_click(move |_, _, _| {
                                        let _ = std::fs::create_dir_all(&bk_dir_str);
                                        open_external(&bk_dir_str);
                                    })
                                    .child("打开备份目录"),
                            ),
                    ),
            )
            // 历史备份清单
            .child(
                div()
                    .relative()
                    .p(px(16.))
                    .rounded(px(16.))
                    .bg(p.card)
                    .border_1()
                    .border_color(p.border)
                    .shadow(p.card_shadows())
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(motion::vektor_top_rim(0.0, p.comet_accent, 16.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text)
                                    .child("历史备份列表"),
                            )
                            .child(motion::vektor_status_pill(
                                format!("共 {} 份", backups.len()),
                                p.info,
                                p.info_soft,
                                p.info,
                            )),
                    )
                    .when(backups.is_empty(), |el| {
                        el.child(
                            div()
                                .py(px(24.))
                                .text_center()
                                .text_xs()
                                .text_color(p.text_muted)
                                .child("尚无备份。点击上方「立即备份当前存档」，或在快捷修改器执行写入时自动生成。"),
                        )
                    })
                    .children(backups.into_iter().map(|bk| {
                        let id_restore = bk.id.clone();
                        let id_del = bk.id.clone();
                        div()
                            .p(px(12.))
                            .rounded(px(12.))
                            .bg(p.card_alt)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(10.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(px(220.))
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_row()
                                            .flex_wrap()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(motion::vektor_status_pill(
                                                bk.created_label,
                                                p.info,
                                                p.info_soft,
                                                p.info,
                                            ))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(p.text)
                                                    .child(bk.source_filename),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(p.text_muted)
                                                    .child(format!("{} B", bk.file_size)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_secondary)
                                            .child(bk.note),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("bk-res-{}", bk.id)))
                                            .cursor_pointer()
                                            .px(px(10.))
                                            .py(px(5.))
                                            .rounded(px(999.))
                                            .bg(p.accent_soft)
                                            .border_1()
                                            .border_color(p.accent)
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(p.accent)
                                            .hover(|s| s.bg(p.card_hover))
                                            .on_click(cx.listener(move |this, _, _w, cx| {
                                                this.state.restore_backup_by_id(&id_restore);
                                                cx.notify();
                                            }))
                                            .child("一键恢复"),
                                    )
                                    .child(
                                        div()
                                            .id(SharedString::from(format!("bk-del-{}", bk.id)))
                                            .cursor_pointer()
                                            .px(px(9.))
                                            .py(px(5.))
                                            .rounded(px(999.))
                                            .bg(p.card)
                                            .border_1()
                                            .border_color(p.border)
                                            .text_xs()
                                            .text_color(p.danger)
                                            .hover(|s| s.bg(p.danger_soft))
                                            .on_click(cx.listener(move |this, _, _w, cx| {
                                                this.state.delete_backup_by_id(&id_del);
                                                cx.notify();
                                            }))
                                            .child("删除"),
                                    ),
                            )
                    })),
            )
    }

    // ------------------------------------------------------------------
    // 子页签 3：双存档对比（好友 PK）
    // ------------------------------------------------------------------

    fn render_workshop_compare(&self, p: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let local_slots: Vec<(String, std::path::PathBuf)> = self
            .state
            .discovery
            .accounts
            .iter()
            .flat_map(|acc| {
                acc.slots.iter().filter(|s| s.exists).map(|s| {
                    (
                        format!("{} · 槽位{}", acc.label.chars().take(8).collect::<String>(), s.slot),
                        s.path.clone(),
                    )
                })
            })
            .collect();

        let cmp = self.state.comparison.clone();

        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            // 选择对比存档栏
            .child(
                div()
                    .relative()
                    .p(px(16.))
                    .rounded(px(16.))
                    .bg(p.card)
                    .border_1()
                    .border_color(p.border)
                    .shadow(p.card_shadows())
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(motion::vektor_top_rim(0.0, p.comet_accent, 16.0))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text)
                                    .child("选择对比存档（本机其他槽位或朋友的 .dat）"),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .id("cmp-pick-file")
                                            .cursor_pointer()
                                            .px(px(12.))
                                            .py(px(6.))
                                            .rounded(px(999.))
                                            .bg(p.accent)
                                            .text_xs()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(p.on_accent)
                                            .hover(|s| s.bg(p.accent_hover))
                                            .on_click(cx.listener(|this, _, _w, cx| {
                                                this.open_compare_file_picker(cx);
                                            }))
                                            .child("导入对比 .dat 文件"),
                                    )
                                    .when(cmp.is_some(), |el| {
                                        el.child(
                                            div()
                                                .id("cmp-clear")
                                                .cursor_pointer()
                                                .px(px(10.))
                                                .py(px(6.))
                                                .rounded(px(999.))
                                                .bg(p.card_alt)
                                                .text_xs()
                                                .text_color(p.text_secondary)
                                                .on_click(cx.listener(|this, _, _w, cx| {
                                                    this.state.clear_compare_save();
                                                    cx.notify();
                                                }))
                                                .child("清除对比"),
                                        )
                                    }),
                            ),
                    )
                    .when(!local_slots.is_empty(), |el| {
                        el.child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap(px(6.))
                                .children(local_slots.into_iter().enumerate().map(|(idx, (lbl, sp))| {
                                    let lbl_click = lbl.clone();
                                    div()
                                        .id(SharedString::from(format!("cmp-slot-{idx}")))
                                        .cursor_pointer()
                                        .px(px(10.))
                                        .py(px(5.))
                                        .rounded(px(999.))
                                        .bg(p.card_alt)
                                        .border_1()
                                        .border_color(p.border)
                                        .text_xs()
                                        .text_color(p.text_secondary)
                                        .hover(|s| s.bg(p.card_hover).border_color(p.accent))
                                        .on_click(cx.listener(move |this, _, _w, cx| {
                                            this.state.load_compare_save(&sp, lbl_click.clone());
                                            cx.notify();
                                        }))
                                        .child(format!("对比：{lbl}"))
                                })),
                        )
                    }),
            )
            // 对比正文
            .when_some(cmp, |el, report| {
                let pk_metric = |title: &'static str, lv: String, rv: String, l_win: bool, r_win: bool| {
                    div()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .p(px(12.))
                        .rounded(px(12.))
                        .bg(p.card_alt)
                        .border_1()
                        .border_color(p.border)
                        .overflow_hidden()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .left_0()
                                .right_0()
                                .h(px(1.))
                                .bg(p.hairline),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.text_muted)
                                .truncate()
                                .child(title),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .text_base()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if l_win { p.success } else { p.text })
                                        .child(lv),
                                )
                                .child(div().text_xs().text_color(p.text_muted).child("VS"))
                                .child(
                                    div()
                                        .text_base()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(if r_win { p.info } else { p.text })
                                        .child(rv),
                                ),
                        )
                };

                let pk_tiles = [
                    pk_metric(
                        "Dead God 综合进度",
                        format!("{:.1}%", report.left_dead_god_pct),
                        format!("{:.1}%", report.right_dead_god_pct),
                        report.left_dead_god_pct > report.right_dead_god_pct,
                        report.right_dead_god_pct > report.left_dead_god_pct,
                    ),
                    pk_metric(
                        "已解锁成就",
                        format!("{}", report.left_achievements),
                        format!("{}", report.right_achievements),
                        report.left_achievements > report.right_achievements,
                        report.right_achievements > report.left_achievements,
                    ),
                    pk_metric(
                        "图鉴已收集",
                        format!("{}", report.left_collected),
                        format!("{}", report.right_collected),
                        report.left_collected > report.right_collected,
                        report.right_collected > report.left_collected,
                    ),
                    pk_metric(
                        "困难红标数",
                        format!("{}", report.left_hard_marks),
                        format!("{}", report.right_hard_marks),
                        report.left_hard_marks > report.right_hard_marks,
                        report.right_hard_marks > report.left_hard_marks,
                    ),
                    pk_metric(
                        "Q4 道具已解锁",
                        format!("{}", report.left_q4_unlocked),
                        format!("{}", report.right_q4_unlocked),
                        report.left_q4_unlocked > report.right_q4_unlocked,
                        report.right_q4_unlocked > report.left_q4_unlocked,
                    ),
                    pk_metric(
                        "45 项挑战",
                        format!("{}", report.left_challenges),
                        format!("{}", report.right_challenges),
                        report.left_challenges > report.right_challenges,
                        report.right_challenges > report.left_challenges,
                    ),
                ];
                let [m0, m1, m2, m3, m4, m5] = pk_tiles;

                let item_chip_box = |title: String,
                                     accent: Rgba,
                                     items: Vec<isaac_atlas_core::CompareItemBrief>,
                                     tag: &'static str| {
                    div()
                        .relative()
                        .flex_1()
                        .min_w(px(240.))
                        .p(px(14.))
                        .rounded(px(14.))
                        .bg(p.card)
                        .border_1()
                        .border_color(p.border)
                        .shadow(p.card_shadows())
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(motion::vektor_top_rim(0.0, accent, 14.0))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_color(accent)
                                .child(title),
                        )
                        .when(items.is_empty(), |box_el| {
                            box_el.child(
                                div()
                                    .text_xs()
                                    .text_color(p.text_muted)
                                    .child("无差异项"),
                            )
                        })
                        .when(!items.is_empty(), |box_el| {
                            box_el.child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .flex_wrap()
                                    .gap(px(6.))
                                    .children(items.into_iter().take(18).map(|it| {
                                        let iid = it.id;
                                        let (qfg, qbg) = p.quality_colors(it.quality);
                                        div()
                                            .id(SharedString::from(format!("cmp-{tag}-{iid}")))
                                            .cursor_pointer()
                                            .px(px(8.))
                                            .py(px(4.))
                                            .rounded(px(8.))
                                            .bg(p.card_alt)
                                            .border_1()
                                            .border_color(p.border)
                                            .hover(|s| s.border_color(p.accent))
                                            .on_click(cx.listener(move |this, _, _w, cx| {
                                                this.state.selected_item_id = Some(iid);
                                                cx.notify();
                                            }))
                                            .flex()
                                            .flex_row()
                                            .items_center()
                                            .gap(px(5.))
                                            .child(match self.state.item_image(iid) {
                                                Some(icon) => img(icon)
                                                    .w(px(20.))
                                                    .h(px(20.))
                                                    .flex_shrink_0()
                                                    .object_fit(ObjectFit::Contain)
                                                    .into_any_element(),
                                                None => div()
                                                    .w(px(20.))
                                                    .h(px(20.))
                                                    .flex_shrink_0()
                                                    .rounded(px(4.))
                                                    .bg(qbg)
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .text_size(px(9.))
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(qfg)
                                                    .child(format!("{iid}"))
                                                    .into_any_element(),
                                            })
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(p.text)
                                                    .child(it.name_zh),
                                            )
                                            .child(pill(
                                                Palette::quality_label(it.quality),
                                                qfg,
                                                qbg,
                                            ))
                                    })),
                            )
                        })
                };

                el.child(
                    div()
                        .relative()
                        .p(px(16.))
                        .rounded(px(16.))
                        .bg(p.card)
                        .border_1()
                        .border_color(p.border)
                        .shadow(p.card_shadows())
                        .flex()
                        .flex_col()
                        .gap(px(12.))
                        .child(motion::vektor_top_rim(0.0, p.comet_accent, 16.0))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .child(motion::vektor_status_pill(
                                    format!("左：{}", report.left_label),
                                    p.success,
                                    p.success_soft,
                                    p.success,
                                ))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.text)
                                        .child("双档全维度 PK 记分板"),
                                )
                                .child(motion::vektor_status_pill(
                                    format!("右：{}", report.right_label),
                                    p.info,
                                    p.info_soft,
                                    p.info,
                                )),
                        )
                        // 严格 3×2 等宽网格，彻底消除 5+1 孤立拉宽
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .flex_col()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .w_full()
                                        .min_w_0()
                                        .flex()
                                        .flex_row()
                                        .items_stretch()
                                        .gap(px(8.))
                                        .child(m0)
                                        .child(m1)
                                        .child(m2),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .min_w_0()
                                        .flex()
                                        .flex_row()
                                        .items_stretch()
                                        .gap(px(8.))
                                        .child(m3)
                                        .child(m4)
                                        .child(m5),
                                ),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_start()
                        .gap(px(12.))
                        .child(item_chip_box(
                            format!("仅左方已解锁 Q3/Q4 ({})", report.left_only_high_items.len()),
                            p.success,
                            report.left_only_high_items,
                            "lo",
                        ))
                        .child(item_chip_box(
                            format!("仅右方已解锁 Q3/Q4 ({})", report.right_only_high_items.len()),
                            p.info,
                            report.right_only_high_items,
                            "ro",
                        ))
                        .child(item_chip_box(
                            format!("双方共同未解锁 Q3/Q4 ({})", report.both_missing_high_items.len()),
                            p.warning,
                            report.both_missing_high_items,
                            "bm",
                        )),
                )
                // 34 名角色困难红标对比表（严格 3 列等宽网格，末行补齐隐形占位）
                .child(
                    div()
                        .relative()
                        .p(px(16.))
                        .rounded(px(16.))
                        .bg(p.card)
                        .border_1()
                        .border_color(p.border)
                        .shadow(p.card_shadows())
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(motion::vektor_top_rim(0.0, p.comet_accent, 16.0))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text)
                                .child("34 名角色困难红标对比（左 vs 右）"),
                        )
                        .child(
                            div()
                                .w_full()
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .children(report.character_rows.chunks(3).map(|chunk| {
                                    let fillers = 3usize.saturating_sub(chunk.len());
                                    div()
                                        .w_full()
                                        .min_w_0()
                                        .flex()
                                        .flex_row()
                                        .items_stretch()
                                        .gap(px(6.))
                                        .children(chunk.iter().map(|row| {
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .px(px(10.))
                                                .py(px(6.))
                                                .rounded(px(10.))
                                                .bg(p.card_alt)
                                                .border_1()
                                                .border_color(p.border)
                                                .flex()
                                                .flex_row()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(6.))
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .flex()
                                                        .flex_row()
                                                        .items_center()
                                                        .gap(px(5.))
                                                        .child(
                                                            if let Some(icon) = self
                                                                .state
                                                                .char_image(row.character_id)
                                                            {
                                                                img(icon)
                                                                    .w(px(20.))
                                                                    .h(px(20.))
                                                                    .flex_shrink_0()
                                                                    .object_fit(ObjectFit::Contain)
                                                                    .into_any_element()
                                                            } else {
                                                                div()
                                                                    .w(px(20.))
                                                                    .h(px(20.))
                                                                    .flex_shrink_0()
                                                                    .rounded(px(4.))
                                                                    .bg(p.card)
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .text_xs()
                                                                    .text_color(p.text_muted)
                                                                    .child(short_name_glyph(
                                                                        &row.name_zh,
                                                                    ))
                                                                    .into_any_element()
                                                            },
                                                        )
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .text_xs()
                                                                .text_color(p.text)
                                                                .truncate()
                                                                .child(row.name_zh.clone()),
                                                        ),
                                                )
                                                .child(motion::vektor_status_pill(
                                                    format!(
                                                        "{} : {}",
                                                        row.left_hard, row.right_hard
                                                    ),
                                                    if row.left_hard > row.right_hard {
                                                        p.success
                                                    } else if row.right_hard > row.left_hard {
                                                        p.info
                                                    } else {
                                                        p.text_muted
                                                    },
                                                    if row.left_hard > row.right_hard {
                                                        p.success_soft
                                                    } else if row.right_hard > row.left_hard {
                                                        p.info_soft
                                                    } else {
                                                        p.card
                                                    },
                                                    if row.left_hard > row.right_hard {
                                                        p.success
                                                    } else if row.right_hard > row.left_hard {
                                                        p.info
                                                    } else {
                                                        p.border
                                                    },
                                                ))
                                        }))
                                        .children((0..fillers).map(|_| div().flex_1().min_w_0()))
                                })),
                        ),
                )
            })
    }
}
