use isaac_atlas_core::{save_editor::*, save_parser::SaveLayout, workbench::*, *};
use std::{fs, path::PathBuf};
fn parse(b: &[u8]) -> SaveSnapshot {
    parse_save_bytes(b, SaveSource::ExternalImported, &ChecklistLayout::default()).unwrap()
}
fn fake() -> Vec<u8> {
    build_synthetic_save(&Default::default())
}
#[test]
fn v1_data() {
    let c = counters();
    assert_eq!(c.len(), 523);
    assert_eq!(c[3].goal, Some(100));
    for (i, d) in c.iter().enumerate() {
        assert_eq!(i, d.id as usize);
        assert!(!d.editable || !d.symbol.contains("PROGRESSION"));
    }
    for cid in 0..34 {
        for m in MarkKind::ALL_POST_IT {
            let k = ChecklistLayout::default().counter_index(cid, m).unwrap();
            assert!(c[k].symbol.contains("PROGRESSION"), "{} {}", k, c[k].symbol);
        }
    }
}
#[test]
fn v1_monster_resize_and_tail() {
    let b = fake();
    let s = parse(&b);
    assert_eq!(s.layout, SaveLayout::Plus10);
    let mut p = SavePatch::default();
    p.counters.insert(3, 99);
    p.extra.insert((12, 36), 1);
    p.extra.insert((10, 80), 1);
    p.monsters.insert((0x00a00000, 4), 33);
    let t = SaveTemplate::encode(&p).unwrap();
    assert_eq!(SaveTemplate::decode(&t, &s).unwrap(), p);
    let edited = apply_save_patch_bytes(&b, &p, &Default::default())
        .unwrap()
        .0;
    assert_eq!(b.len() + 8, edited.len());
    let after = parse(&edited);
    assert_eq!(after.event_counters[3], 99);
    assert_eq!(after.extras[&12][36], 1);
    assert_eq!(after.extras[&10][80], 1);
    assert_eq!(after.bestiary[&0x00a00000].values, [0, 0, 0, 33]);
    assert_eq!(
        apply_save_patch_bytes(&edited, &p, &Default::default())
            .unwrap()
            .0,
        edited
    );
    let mut bad = edited.clone();
    let off = after.chunks[10].body_offset + 4;
    bad[off..off + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    let end = bad.len() - 4;
    let crc = checksum::calc_afterbirth_checksum(&bad[16..end]);
    bad[end..].copy_from_slice(&crc.to_le_bytes());
    assert!(parse_save_bytes(&bad, SaveSource::ExternalImported, &Default::default()).is_err());
}
#[test]
fn v1_block_unsafe_and_cross_version() {
    let mut p = SavePatch::default();
    p.achievements.insert(642, true);
    assert!(apply_save_patch_bytes(&fake(), &p, &Default::default()).is_err());
    p.clear();
    p.counters.insert(27, 5);
    assert!(apply_save_patch_bytes(&fake(), &p, &Default::default()).is_err());
    let b = build_synthetic_save(&SyntheticSaveSpec {
        format_version: SaveFormatVersion::Repentance,
        unlocked_achievements: vec![9],
        ..Default::default()
    });
    let plan = MergePlan {
        group: MergeGroup::All,
        replace: false,
        character: None,
    };
    assert!(plan.build(&parse(&fake()), &parse(&b)).is_err());
    let right = build_synthetic_save(&SyntheticSaveSpec {
        unlocked_achievements: vec![9],
        ..Default::default()
    });
    assert_eq!(
        plan.build(&parse(&fake()), &parse(&right))
            .unwrap()
            .achievements
            .get(&9),
        Some(&true)
    );
}
#[test]
fn v1_protect_and_deduplicate() {
    let d = tempfile::tempdir().unwrap();
    let slot = d.path().join("save.dat");
    let backups = d.path().join("backups");
    fs::write(&slot, fake()).unwrap();
    assert!(write_checked(&slot, &fake(), &backups, "test", "incorrect").is_err());
    assert_eq!(fs::read(&slot).unwrap(), fake());
    let pinned = snapshot_file(&slot, &backups, "auto", true).unwrap();
    pin_backup(&backups, &pinned.id).unwrap();
    snapshot_file(&slot, &backups, "auto", true).unwrap();
    assert_eq!(list_backups(&backups).len(), 1);
    create_backup(&slot, &backups, "manual").unwrap();
    for i in 1..53 {
        let b = build_synthetic_save(&SyntheticSaveSpec {
            unlocked_achievements: vec![i],
            ..Default::default()
        });
        fs::write(&slot, b).unwrap();
        snapshot_file(&slot, &backups, "auto", true).unwrap();
    }
    let records = list_backups(&backups);
    assert_eq!(records.len(), 52);
    assert!(records.iter().any(|x| x.pinned && x.id == pinned.id));
    fs::write(&pinned.backup_path, b"bad").unwrap();
    assert!(restore_backup(&pinned, &slot, &backups).is_err());
}
#[test]
fn public_reference_files() {
    let Some(dir) = std::env::var_os("ATLAS_PUBLIC_FIXTURES").map(PathBuf::from) else {
        return;
    };
    for (name, kind) in [
        ("Repentance.sample", SaveLayout::Rep09),
        ("Repentance+.sample", SaveLayout::Plus09),
    ] {
        let b = fs::read(dir.join(name)).unwrap();
        let s = parse(&b);
        assert_eq!(s.layout, kind);
        assert!(!s.bestiary.is_empty());
        if !kind.writable() {
            assert!(
                apply_save_patch_bytes(&b, &SavePatch::default(), &Default::default()).is_err()
            );
            continue;
        }
        let mut p = SavePatch::default();
        assert_eq!(
            apply_save_patch_bytes(&b, &p, &Default::default())
                .unwrap()
                .0,
            b
        );
        p.marks
            .insert((0, MarkKind::MomsHeart), MarkCompletion::Normal);
        let edited = apply_save_patch_bytes(&b, &p, &Default::default())
            .unwrap()
            .0;
        assert_eq!(
            parse(&edited).event_counters[27],
            s.event_counters[27] & !3 | 1
        );
        assert_eq!(parse(&edited).bestiary, s.bestiary);
    }
}
#[test]
fn book_links_and_calculator_examples() {
    use isaac_atlas_core::library::*;
    let c = load_embedded_catalog().unwrap();
    assert_eq!(c.items.len(), 717);
    let expected: std::collections::BTreeSet<_> = c
        .items
        .iter()
        .filter(|it| it.quality_rep_plus >= Some(3))
        .map(|it| it.id)
        .collect();
    assert_eq!(expected.len(), 204);
    assert_eq!(expected, notes().keys().copied().collect());
    assert!(notes()
        .values()
        .all(|s| (40..=80).contains(&s.chars().count())));
    assert_eq!(pairs().len(), 54);
    let mut unique = std::collections::BTreeSet::new();
    for p in pairs() {
        assert!(p.a != p.b && p.source.starts_with("https://") && !p.detail.is_empty());
        for k in [p.a, p.b] {
            assert!(c.items.iter().any(|it| it.id == k));
        }
        assert!(unique.insert((p.a.min(p.b), p.a.max(p.b))));
    }
    for (cat, total) in [
        ("饰品", 188),
        ("胶囊", 50),
        ("逆位牌", 22),
        ("符文与魂石", 28),
        ("卡牌", 47),
        ("怪物", 354),
        ("首领", 133),
        ("套装", 16),
    ] {
        assert_eq!(book().iter().filter(|e| e.category == cat).count(), total);
    }
    for i in 0..12 {
        let (_, _, sample, _) = tool(i);
        let result = calculate(i, sample, &c, None).unwrap_or_else(|e| panic!("{i} {sample}: {e}"));
        assert!(!result.text.is_empty());
    }
    assert_eq!(lab().weights.len(), 717);
    assert_eq!(lab().recipes.len(), 19);
    assert!(seed_number("ABCDI234").is_err());
    assert!(calculate(8, "#2 0 0 0 0 0 0 0 0", &c, None).is_err());
    let k = calculate(8, "#2 1 2 4 6 14 18 1 2", &c, None)
        .unwrap()
        .related;
    assert_eq!(
        k,
        calculate(8, "#2 14 1 2 1 2 6 4 18", &c, None)
            .unwrap()
            .related
    );
    assert!(calculate(11, "118 395", &c, None)
        .unwrap()
        .related
        .contains(&118));
    assert!(calculate(10, "81 81 81", &c, None)
        .unwrap()
        .text
        .contains("已有 1 件"));
}
#[test]
fn mods_are_static_and_separate() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["first", "second"] {
        let m = dir.path().join(name);
        fs::create_dir_all(m.join("content")).unwrap();
        fs::write(
            m.join("content/items.xml"),
            r#"<items><passive id="1" name="duplicate"/></items>"#,
        )
        .unwrap();
        fs::write(
            m.join("main.lua"),
            r#"error("must never run") EID:addCollectible(1,"静态#内容","duplicate")"#,
        )
        .unwrap();
        fs::write(m.join("content/players.xml"), "not xml").unwrap();
    }
    let rows = library::scan_mods(dir.path()).unwrap();
    assert_eq!(rows.len(), 2);
    assert_ne!(rows[0].key, rows[1].key);
    assert!(rows
        .iter()
        .all(|e| e.achievement.is_none() && e.detail.contains("静态 · 内容")));
}
#[test]
fn selective_merge_and_template_rejection() {
    let left = parse(&fake());
    let mut patch = SavePatch::default();
    patch.achievements.insert(1, true);
    patch.collected_items.insert(14, true);
    patch
        .marks
        .insert((0, MarkKind::MomsHeart), MarkCompletion::Normal);
    patch
        .marks
        .insert((1, MarkKind::MomsHeart), MarkCompletion::Hard);
    patch.counters.insert(3, 100);
    patch.shop_donation_coins = Some(500);
    patch.win_streak = Some(5);
    let right = parse(
        &apply_save_patch_bytes(&fake(), &patch, &Default::default())
            .unwrap()
            .0,
    );
    let m = MergePlan {
        group: MergeGroup::Marks,
        replace: false,
        character: Some(1),
    }
    .build(&left, &right)
    .unwrap();
    assert_eq!(m.change_count(), 1);
    assert_eq!(m.marks[&(1, MarkKind::MomsHeart)], MarkCompletion::Hard);
    let all = MergePlan {
        group: MergeGroup::All,
        replace: false,
        character: None,
    };
    assert_eq!(all.build(&left, &right).unwrap().change_count(), 4);
    assert!(all.build(&right, &left).unwrap().is_empty());
    let preview = PatchPreview::build(&left, &patch);
    assert_eq!(preview.changes.len(), patch.change_count());
    for i in 0..preview.changes.len() {
        let mut p = patch.clone();
        p.omit_index(i);
        let mut rows = preview.changes.clone();
        rows.remove(i);
        assert_eq!(rows, PatchPreview::build(&left, &p).changes);
    }
    patch.monsters.insert((1, 1), 88);
    assert!(SaveTemplate::decode(&SaveTemplate::encode(&patch).unwrap(), &left).is_err());
    assert!(SaveTemplate::decode(r#"{"version":2,"patch":{}}"#, &left).is_err());
}
#[test]
fn verified_write_and_rollback_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let f = dir.path().join("save.dat");
    let b = dir.path().join("backups");
    let base = fake();
    let hash = checksum::sha256_hex(&base);
    write_checked(&f, &base, &b, "copy", "").unwrap();
    assert!(write_checked(&f, &base, &b, "must fail", "").is_err());
    let mut p = SavePatch::default();
    p.counters.insert(3, 111);
    p.extra.insert((8, 4), 3);
    let updated = apply_save_patch_bytes(&base, &p, &Default::default())
        .unwrap()
        .0;
    let old = write_checked(&f, &updated, &b, "change", &hash)
        .unwrap()
        .unwrap();
    assert_eq!(fs::read(&old.backup_path).unwrap(), base);
    assert_eq!(parse(&fs::read(&f).unwrap()).extras[&8][4], 3);
    let undo = restore_backup(&old, &f, &b).unwrap().unwrap();
    assert_eq!(fs::read(&f).unwrap(), base);
    assert_eq!(fs::read(&undo.backup_path).unwrap(), updated);
    assert_eq!(list_backups(&b).len(), 2);
}

#[test]
fn challenges_and_reward_repair_agree() {
    let cat = load_embedded_catalog().unwrap();
    let mut patch = SavePatch::default();
    let mut ids = std::collections::BTreeSet::new();
    for ch in CHALLENGES {
        let id = ch.achievement_id.unwrap();
        assert!(ids.insert(id));
        let a = cat.achievements.iter().find(|a| a.id == id).unwrap();
        assert_eq!(a.unlock_method_zh, format!("完成挑战 #{}", ch.id));
        assert!(a.mark_kind.is_none());
        patch.completed_challenges.insert(ch.id, true);
    }
    assert_eq!(ids.len(), 45);
    assert!(!ids.contains(&523));
    let s = parse(
        &apply_save_patch_bytes(&fake(), &patch, &Default::default())
            .unwrap()
            .0,
    );
    assert_eq!(
        ids,
        diagnose(&s, &cat)
            .into_iter()
            .filter_map(|r| r.reward)
            .collect()
    );
}

#[test]
fn mark_reward_requires_every_link_and_correct_difficulty() {
    let c = load_embedded_catalog().unwrap();
    use MarkCompletion::{Hard, Normal, NotBeaten};
    for aid in [167, 318, 392, 296, 541, 253] {
        assert_eq!(
            mark_reward_earned(&c, aid, |_, _| Normal),
            Some(false),
            "#{aid}"
        );
        assert_eq!(mark_reward_earned(&c, aid, |_, _| Hard), Some(true));
    }
    assert_eq!(mark_reward_earned(&c, 192, |_, _| Normal), Some(true));
    for (aid, excluded) in [(548, MarkKind::Isaac), (618, MarkKind::BossRush)] {
        assert_eq!(
            mark_reward_earned(&c, aid, |_, m| if m == excluded { NotBeaten } else { Hard }),
            Some(false)
        );
        assert_eq!(mark_reward_earned(&c, aid, |_, _| Normal), Some(true));
    }
}
