//! 软件热更新（资料库/图标零重启重载与回滚）与冷更新（应用本体便携包校验替换重启与回滚）中心视图。

use gpui_kit::{prelude::*, *};
use isaac_atlas_core::{APP_VERSION, DEFAULT_GITHUB_RELEASES_PAGE_URL, DEFAULT_GITHUB_REPO};

use crate::motion;
use crate::platform::{icons_dir, open_external, update_script_path, updates_dir};
use crate::style::Palette;
use crate::ui::AtlasApp;

impl AtlasApp {
    pub(crate) fn render_update_center(
        &self,
        p: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let cat = &self.state.catalog;
        let running = self.state.running_update.as_deref();
        let checking = self.state.checking_app_update;
        let icons_path = icons_dir();
        let upd_dir_str = updates_dir().to_string_lossy().to_string();
        let script_exists = update_script_path().is_file();
        let total_items = cat.items.len();
        let auto_hot = self.state.prefs.auto_hot_reload_catalog;
        let has_hot_rb = self.state.has_hot_catalog_rollback;
        let check_res = self.state.update_check_result.clone();
        let last_cold = self.state.last_cold_update.clone();
        let cold_rollbacks = self.state.cold_rollbacks.clone();

        // 左侧 Bento：热更新（零重启）
        let hot_card = div()
            .relative()
            .flex_1()
            .min_w(px(330.))
            .p(px(18.))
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
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text)
                                    .child("热更新（无需重启）"),
                            )
                            .child(motion::vektor_status_pill(
                                "零重启生效",
                                p.success,
                                p.success_soft,
                                p.success,
                            )),
                    )
                    .child(motion::vektor_status_pill(
                        cat.meta.data_version.clone(),
                        p.info,
                        p.info_soft,
                        p.info,
                    )),
            )
            .child({
                let items_n = self.state.icon_count_present;
                let chars_n = self.state.icon_cache_raw.chars.len();
                let bosses_n = self.state.icon_cache_raw.bosses.len();
                let trinkets_n = self.state.icon_cache_raw.trinkets.len();
                let unlockables_n = self.state.icon_cache_raw.unlockables.len();
                let total_icons = items_n + chars_n + bosses_n + trinkets_n + unlockables_n;
                let mini_tile = |label: &'static str, val: String, col: Rgba| {
                    div()
                        .flex_1()
                        .min_w(px(74.))
                        .px(px(8.))
                        .py(px(6.))
                        .rounded(px(8.))
                        .bg(p.card)
                        .border_1()
                        .border_color(p.border)
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(10.))
                                .text_color(p.text_muted)
                                .truncate()
                                .child(label),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(col)
                                .truncate()
                                .child(val),
                        )
                };
                div()
                    .p(px(10.))
                    .rounded(px(11.))
                    .bg(p.card_alt)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .flex_col()
                    .gap(px(8.))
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
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.text_secondary)
                                    .child(format!(
                                        "资料库：道具 {} · 掉落物 {} · 角色 {} · 成就 {}",
                                        total_items,
                                        cat.unlockables.len(),
                                        cat.characters.len(),
                                        cat.achievements.len(),
                                    )),
                            )
                            .child(motion::vektor_status_pill(
                                format!("预载图标 {total_icons} 张"),
                                p.success,
                                p.success_soft,
                                p.success,
                            )),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap(px(6.))
                            .child(mini_tile(
                                "道具图标",
                                format!("{items_n}/{total_items}"),
                                p.accent,
                            ))
                            .child(mini_tile(
                                "角色图标",
                                format!("{chars_n}/{}", cat.characters.len()),
                                p.info,
                            ))
                            .child(mini_tile("首领图标", format!("{bosses_n}"), p.danger))
                            .child(mini_tile("饰品图标", format!("{trinkets_n}"), p.warning))
                            .child(mini_tile(
                                "掉落物图标",
                                format!("{unlockables_n}"),
                                p.success,
                            )),
                    )
            })
            .child(
                div()
                    .text_xs()
                    .text_color(p.text_muted)
                    .truncate()
                    .child(format!("当前来源：{}", self.state.catalog_origin)),
            )
            .child(
                div()
                    .id("upd-toggle-auto-hot")
                    .cursor_pointer()
                    .px(px(10.))
                    .py(px(6.))
                    .rounded(px(9.))
                    .bg(if auto_hot { p.success_soft } else { p.card_alt })
                    .border_1()
                    .border_color(if auto_hot { p.success } else { p.border })
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if auto_hot { p.success } else { p.text_secondary })
                    .on_click(cx.listener(|this, _, _w, cx| {
                        this.state.toggle_auto_hot_reload();
                        cx.notify();
                    }))
                    .child(if auto_hot {
                        "✓ 已开启：后台自动监听 data/synced_catalog.json 并零重启热重载"
                    } else {
                        "○ 已关闭：仅手动触发时重载资料库"
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(7.))
                    .child(self.topbar_action_btn(
                        "set-update-catalog",
                        if running == Some("catalog") {
                            "在线同步资料中..."
                        } else {
                            "在线热更新资料"
                        },
                        running.is_some() || !script_exists,
                        true,
                        p,
                        cx,
                        |this, cx| this.trigger_update_script("catalog", cx),
                    ))
                    .child(self.topbar_action_btn(
                        "set-hot-import-json",
                        "导入本地 .json 热更新",
                        false,
                        false,
                        p,
                        cx,
                        |this, cx| this.open_hot_catalog_picker(cx),
                    ))
                    .child(self.topbar_action_btn(
                        "set-update-icons",
                        if running == Some("icons") {
                            "补全图标中..."
                        } else {
                            "热刷新/补全图标"
                        },
                        running.is_some() || !script_exists,
                        false,
                        p,
                        cx,
                        |this, cx| this.trigger_update_script("icons", cx),
                    ))
                    .when(has_hot_rb, |el| {
                        el.child(
                            div()
                                .id("set-hot-rollback")
                                .cursor_pointer()
                                .px(px(12.))
                                .py(px(7.))
                                .rounded(px(999.))
                                .bg(p.warning_soft)
                                .border_1()
                                .border_color(p.warning)
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(p.warning)
                                .hover(|s| s.bg(p.card_hover))
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.state.hot_rollback_catalog_now();
                                    cx.notify();
                                }))
                                .child("热回滚上一版资料"),
                        )
                    })
                    .child(
                        div()
                            .id("open-icons-dir")
                            .cursor_pointer()
                            .px(px(12.))
                            .py(px(7.))
                            .rounded(px(999.))
                            .bg(p.card_alt)
                            .border_1()
                            .border_color(p.border)
                            .text_xs()
                            .text_color(p.text_secondary)
                            .hover(|s| s.bg(p.card_hover))
                            .on_click(move |_, _, _| {
                                let dir = icons_path.clone();
                                let _ = std::fs::create_dir_all(&dir);
                                open_external(&dir.to_string_lossy());
                            })
                            .child("打开图标目录"),
                    ),
            );

        // 右侧 Bento：冷更新（应用本体升级 & 回滚）
        let cold_card = div()
            .relative()
            .flex_1()
            .min_w(px(330.))
            .p(px(18.))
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
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_base()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.text)
                                    .child("冷更新（程序本体升级）"),
                            )
                            .child(motion::vektor_status_pill(
                                format!("当前 v{APP_VERSION}"),
                                p.accent,
                                p.accent_soft,
                                p.accent,
                            )),
                    )
                    .child(
                        div()
                            .id("open-updates-dir")
                            .cursor_pointer()
                            .px(px(10.))
                            .py(px(4.))
                            .rounded(px(999.))
                            .bg(p.card_alt)
                            .border_1()
                            .border_color(p.border)
                            .text_xs()
                            .text_color(p.text_secondary)
                            .hover(|s| s.bg(p.card_hover))
                            .on_click(move |_, _, _| {
                                let _ = std::fs::create_dir_all(&upd_dir_str);
                                open_external(&upd_dir_str);
                            })
                            .child("更新/回滚目录"),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(p.text_secondary)
                    .child("已内置官方 GitHub Releases 升级源，无需填写任何链接；点击检查即可比对最新便携包，自动校验 SHA-256、备份旧版并重启替换，失败自动还原。"),
            )
            .child(
                div()
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(10.))
                    .bg(p.card_alt)
                    .border_1()
                    .border_color(p.border)
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.text_secondary)
                            .child(format!("内置升级源：GitHub Releases（{DEFAULT_GITHUB_REPO}）")),
                    )
                    .child(
                        div()
                            .id("open-github-releases")
                            .cursor_pointer()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.info)
                            .hover(|s| s.text_color(p.accent))
                            .on_click(|_, _, _| open_external(DEFAULT_GITHUB_RELEASES_PAGE_URL))
                            .child("查看 Releases ↗"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap(px(7.))
                    .child(self.topbar_action_btn(
                        "set-cold-check",
                        if checking {
                            "检查新版本中..."
                        } else {
                            "检查在线新版本"
                        },
                        checking || !script_exists,
                        true,
                        p,
                        cx,
                        |this, cx| this.trigger_app_update_check(cx),
                    ))
                    .child(self.topbar_action_btn(
                        "set-cold-local-zip",
                        "选择本地新版 .zip 冷更新",
                        !script_exists,
                        false,
                        p,
                        cx,
                        |this, cx| this.open_cold_zip_picker(cx),
                    )),
            )
            // 在线检查结果卡片
            .when_some(check_res, |el, res| {
                let zip_url = res.manifest.portable_zip_url.clone();
                let zip_sha = res.manifest.portable_zip_sha256.clone();
                let to_ver = res.remote_version.clone();
                el.child(
                    div()
                        .p(px(12.))
                        .rounded(px(10.))
                        .bg(if res.has_app_update {
                            p.info_soft
                        } else {
                            p.card_alt
                        })
                        .border_1()
                        .border_color(if res.has_app_update { p.info } else { p.border })
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(p.text)
                                        .child(if res.has_app_update {
                                            format!(
                                                "发现新版本：v{} → v{}",
                                                res.current_version, res.remote_version
                                            )
                                        } else {
                                            format!(
                                                "已是最新版本（当前 v{} / 远端 v{}）",
                                                res.current_version, res.remote_version
                                            )
                                        }),
                                )
                                .when(!res.manifest.published_at.is_empty(), |row| {
                                    row.child(
                                        div()
                                            .text_xs()
                                            .text_color(p.text_muted)
                                            .child(res.manifest.published_at),
                                    )
                                }),
                        )
                        .when(!res.manifest.release_notes.is_empty(), |box_el| {
                            box_el.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .children(res.manifest.release_notes.into_iter().take(5).map(
                                        |line| {
                                            div()
                                                .text_xs()
                                                .text_color(p.text_secondary)
                                                .child(format!("• {line}"))
                                        },
                                    )),
                            )
                        })
                        .when_some(zip_url.filter(|u| !u.trim().is_empty()), |box_el, url| {
                            box_el.child(
                                div()
                                    .id("set-cold-download-apply")
                                    .cursor_pointer()
                                    .self_start()
                                    .px(px(14.))
                                    .py(px(6.))
                                    .rounded(px(999.))
                                    .bg(p.accent)
                                    .text_xs()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(p.on_accent)
                                    .hover(|s| s.bg(p.accent_hover))
                                    .on_click(cx.listener(move |this, _, _w, cx| {
                                        this.trigger_cold_update_and_quit(
                                            url.clone(),
                                            zip_sha.clone(),
                                            to_ver.clone(),
                                            cx,
                                        );
                                    }))
                                    .child("下载校验并重启升级"),
                            )
                        }),
                )
            })
            // 冷回滚快照列表
            .when(!cold_rollbacks.is_empty(), |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(5.))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(p.text_muted)
                                .child("可回滚的旧程序快照（重启生效）："),
                        )
                        .children(cold_rollbacks.into_iter().take(3).map(|rb| {
                            let rb_path = rb.dir_path.clone();
                            let rb_ver = rb.from_version.clone();
                            div()
                                .px(px(10.))
                                .py(px(6.))
                                .rounded(px(9.))
                                .bg(p.card_alt)
                                .border_1()
                                .border_color(p.border)
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(p.text_secondary)
                                        .child(format!("v{} · {}", rb.from_version, rb.created_at)),
                                )
                                .child(
                                    div()
                                        .id(SharedString::from(format!("cold-rb-{}", rb.id)))
                                        .cursor_pointer()
                                        .px(px(9.))
                                        .py(px(3.))
                                        .rounded(px(999.))
                                        .bg(p.warning_soft)
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.warning)
                                        .hover(|s| s.bg(p.card_hover))
                                        .on_click(cx.listener(move |this, _, _w, cx| {
                                            this.trigger_cold_rollback_and_quit(
                                                rb_path.clone(),
                                                rb_ver.clone(),
                                                cx,
                                            );
                                        }))
                                        .child("回滚并重启"),
                                )
                        })),
                )
            });

        div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .when_some(last_cold, |el, st| {
                el.child(
                    div()
                        .p(px(12.))
                        .rounded(px(12.))
                        .bg(if st.success {
                            p.success_soft
                        } else {
                            p.danger_soft
                        })
                        .border_1()
                        .border_color(if st.success { p.success } else { p.danger })
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(if st.success { p.success } else { p.danger })
                                .child(format!("[{}] {}", st.timestamp, st.message)),
                        )
                        .child(
                            div()
                                .id("cold-status-dismiss")
                                .cursor_pointer()
                                .px(px(8.))
                                .py(px(3.))
                                .rounded(px(999.))
                                .bg(p.card)
                                .text_xs()
                                .text_color(p.text_muted)
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.state.last_cold_update = None;
                                    cx.notify();
                                }))
                                .child("知道了"),
                        ),
                )
            })
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .items_start()
                    .gap(px(14.))
                    .child(hot_card)
                    .child(cold_card),
            )
    }
}
