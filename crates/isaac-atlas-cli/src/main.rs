use std::fs;
use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use isaac_atlas_core::local_assets::compute_full_catalog_icon_gap;
use isaac_atlas_core::{
    analyze_save, build_synthetic_save, discover_local_machine, load_catalog_from_file,
    load_embedded_catalog, parse_save_file, validate_candidate_catalog, GameVersion, ItemState,
    MarkCompletion, MarkKind, RouteStrategy, SaveSource, SyntheticSaveSpec, SQLITE_SCHEMA_SQL,
};

fn main() -> Result<()> {
    let mut args = pico_args::Arguments::from_env();
    let Some(cmd) = args.subcommand()? else {
        print_help();
        return Ok(());
    };

    match cmd.as_str() {
        "analyze" => cmd_analyze(args),
        "scan" => cmd_scan(args),
        "demo-synthetic" => cmd_demo_synthetic(args),
        "icon-gap" => cmd_icon_gap(args),
        "validate-catalog" => cmd_validate_catalog(args),
        "export-schema" => cmd_export_schema(args),
        "-h" | "--help" | "help" => {
            print_help();
            Ok(())
        }
        other => bail!("未知子命令：{other}（运行 `isaac-atlas help` 查看用法）"),
    }
}

fn print_help() {
    println!(
        r#"IsaacAtlas CLI —— 《以撒的结合：忏悔+》只读存档分析器

用法:
  isaac-atlas analyze --save <DAT路径> [选项]
      --version <rep+|rep>           目标游戏版本（默认 rep+）
      --strategy <q4|q3+|char|multi|all>
                                     推荐策略（默认 q4）
      --quality <0..4>               仅显示指定品质的未解锁道具
      --catalog <JSON路径>           使用外部资料库 JSON（默认内置离线库）
      --format <text|json>           输出格式（默认 text）

  isaac-atlas scan                   扫描本机 Steam 云存档副本与本地无云存档槽位
  isaac-atlas demo-synthetic --out <DAT路径> [--profile fresh|mid|edge-crown]
                                     生成带有效校验和的合成测试存档（不读取真实存档）
  isaac-atlas icon-gap [--catalog <JSON>] [--game-dir <目录>] [--cache-dir <目录>]
                                     按全库资源缺口生成缺图清单（与存档进度无关）
  isaac-atlas validate-catalog --new <JSON> [--old <JSON>]
                                     校验候选资料库的版本、数量与编号关联完整性
  isaac-atlas export-schema --out <SQL>
                                     导出公开资料库 SQLite Schema
"#
    );
}

fn cmd_analyze(mut args: pico_args::Arguments) -> Result<()> {
    let save_path: PathBuf = args
        .value_from_str("--save")
        .context("缺少必填参数 --save <DAT路径>")?;
    let version_str: Option<String> = args.opt_value_from_str("--version")?;
    let strategy_str: Option<String> = args.opt_value_from_str("--strategy")?;
    let quality_filter: Option<u8> = args.opt_value_from_str("--quality")?;
    let catalog_path: Option<PathBuf> = args.opt_value_from_str("--catalog")?;
    let format: String = args
        .opt_value_from_str("--format")?
        .unwrap_or_else(|| "text".into());

    let version = match version_str {
        Some(v) => GameVersion::from_flag(&v)
            .with_context(|| format!("不支持的版本参数：{v}（可用 rep+ 或 rep）"))?,
        None => GameVersion::RepentancePlus,
    };
    let strategy = match strategy_str {
        Some(s) => RouteStrategy::from_flag(&s)
            .with_context(|| format!("不支持的策略参数：{s}（可用 q4/q3+/char/multi/all）"))?,
        None => RouteStrategy::Quality4First,
    };

    let catalog = match catalog_path {
        Some(p) => load_catalog_from_file(&p)?,
        None => load_embedded_catalog()?,
    };
    let save = parse_save_file(&save_path, SaveSource::ExternalImported)?;
    let report = analyze_save(&save, &catalog, version);

    if format.eq_ignore_ascii_case("json") {
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }

    println!("=== IsaacAtlas 只读存档分析报告 ===");
    println!("存档来源：{}（{}）", report.save_source_zh, save.format_version.display_zh());
    println!("存档 SHA-256：{}", report.save_sha256);
    println!(
        "资料库：{}（{} / 完整度：{}）",
        report.data_version,
        report.game_version.display_zh(),
        report.catalog_completeness
    );
    println!(
        "概览：已解锁成就 {} | 图鉴已收集 {} | 待核实 {} | 品质未知 {}",
        report.unlocked_achievements_count,
        report.collected_items_count,
        report.pending_verification_count,
        report.unknown_quality_count
    );

    if !report.warnings.is_empty() {
        println!("\n[提示]");
        for w in &report.warnings {
            println!("  - {w}");
        }
    }

    println!("\n[各品质未解锁清单与解锁方法]");
    for q in (0..=4u8).rev() {
        if let Some(filter_q) = quality_filter {
            if filter_q != q {
                continue;
            }
        }
        let locked: Vec<_> = report
            .items
            .iter()
            .filter(|i| i.state == ItemState::Locked && i.quality == Some(q))
            .collect();
        let stats = report.quality_stats.get(&q);
        let total = stats.map(|s| s.total_verified_known_quality).unwrap_or(0);
        println!("\n--- 品质 {q}（未解锁 {} / 已核实计入 {}）---", locked.len(), total);
        if locked.is_empty() {
            println!("  （当前资料库中无已核实的品质 {q} 未解锁道具）");
        } else {
            for item in locked {
                let ach = item
                    .achievement_id
                    .map(|id| format!("成就 {id}"))
                    .unwrap_or_else(|| "无成就ID".into());
                println!(
                    "  - C{} {} ({}) [{}] | 解锁方法：{}",
                    item.id, item.name_zh, item.name_en, ach, item.unlock_method_zh
                );
            }
        }
    }

    let uncollected_unlocked: Vec<_> = report
        .items
        .iter()
        .filter(|i| {
            i.state == ItemState::UnlockedUncollected
                || (i.state == ItemState::DefaultUnlocked && !i.collected)
        })
        .collect();
    if !uncollected_unlocked.is_empty() {
        println!("\n[已解锁 / 初始可用但图鉴未收集（前 15 项）]");
        for item in uncollected_unlocked.iter().take(15) {
            println!(
                "  - C{} {} [{} | Q{}]",
                item.id,
                item.name_zh,
                item.state.display_zh(),
                item.quality
                    .map(|q| q.to_string())
                    .unwrap_or_else(|| "?".into())
            );
        }
    }

    let pending: Vec<_> = report
        .items
        .iter()
        .filter(|i| i.state == ItemState::PendingVerification)
        .collect();
    if !pending.is_empty() {
        println!("\n[待核实道具（已排除在确定缺项与路线推荐之外）]");
        for item in pending {
            println!(
                "  - C{} {} | 原因：{}",
                item.id, item.name_zh, item.verification_note
            );
        }
    }

    println!("\n[下一局推荐 · {}]", strategy.display_zh());
    let recs = &report.recommendations[&strategy];
    if recs.is_empty() {
        println!("  （当前策略下暂无确定可推荐目标）");
    } else {
        for (idx, r) in recs.iter().enumerate() {
            println!("  {}. {} | 路线：{}", idx + 1, r.title, r.route_label_zh);
            println!("     说明：{}", r.rationale);
            for cond in &r.conditions {
                println!("     条件：{cond}");
            }
        }
    }

    Ok(())
}

fn cmd_scan(_args: pico_args::Arguments) -> Result<()> {
    let result = discover_local_machine();
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}

fn cmd_demo_synthetic(mut args: pico_args::Arguments) -> Result<()> {
    let out: PathBuf = args
        .value_from_str("--out")
        .context("缺少必填参数 --out <DAT路径>")?;
    let profile: String = args
        .opt_value_from_str("--profile")?
        .unwrap_or_else(|| "edge-crown".into());

    let mut spec = SyntheticSaveSpec::default();
    match profile.as_str() {
        "fresh" => {}
        "mid" => {
            spec.unlocked_achievements = vec![29, 433, 474];
            spec.collected_items = vec![105, 118, 182, 562];
            spec.marks = vec![
                (4, MarkKind::Isaac, MarkCompletion::Hard),
                (16, MarkKind::BossRush, MarkCompletion::Hard),
            ];
        }
        "edge-crown" => {
            // 演示验收场景：错误王冠成就(491)已解锁且未收集，但堕化以撒(17)缺祸兽标记！
            spec.unlocked_achievements = vec![29, 433, 474, 491];
            spec.collected_items = vec![105, 118, 562];
            spec.marks = vec![
                (4, MarkKind::Isaac, MarkCompletion::Hard),
                (16, MarkKind::BossRush, MarkCompletion::Hard),
            ];
        }
        other => bail!("不支持的合成存档模板：{other}（可用 fresh|mid|edge-crown）"),
    }

    let bytes = build_synthetic_save(&spec);
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    fs::write(&out, &bytes)?;
    println!("已生成合成测试存档（profile={profile}，{} 字节）：{}", bytes.len(), out.display());
    Ok(())
}

fn cmd_icon_gap(mut args: pico_args::Arguments) -> Result<()> {
    let catalog_path: Option<PathBuf> = args.opt_value_from_str("--catalog")?;
    let game_dir: Option<PathBuf> = args.opt_value_from_str("--game-dir")?;
    let cache_dir: Option<PathBuf> = args.opt_value_from_str("--cache-dir")?;

    let catalog = match catalog_path {
        Some(p) => load_catalog_from_file(&p)?,
        None => load_embedded_catalog()?,
    };
    let missing = compute_full_catalog_icon_gap(
        &catalog,
        game_dir.as_deref(),
        cache_dir.as_deref(),
    );
    println!("{}", serde_json::to_string_pretty(&missing)?);
    Ok(())
}

fn cmd_validate_catalog(mut args: pico_args::Arguments) -> Result<()> {
    let new_path: PathBuf = args
        .value_from_str("--new")
        .context("缺少必填参数 --new <JSON路径>")?;
    let old_path: Option<PathBuf> = args.opt_value_from_str("--old")?;

    let old = match old_path {
        Some(p) => Some(load_catalog_from_file(&p)?),
        None => None,
    };
    let candidate = load_catalog_from_file(&new_path)?;
    let report = validate_candidate_catalog(old.as_ref(), &candidate);
    println!("{}", serde_json::to_string_pretty(&report)?);
    if !report.valid {
        bail!("候选资料库校验未通过");
    }
    Ok(())
}

fn cmd_export_schema(mut args: pico_args::Arguments) -> Result<()> {
    let out: PathBuf = args
        .value_from_str("--out")
        .context("缺少必填参数 --out <SQL路径>")?;
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    fs::write(&out, SQLITE_SCHEMA_SQL)?;
    println!("已导出公开资料库 SQLite Schema：{}", out.display());
    Ok(())
}
