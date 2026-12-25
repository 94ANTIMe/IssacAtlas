//! 《以撒的结合：忏悔》(The Binding of Isaac: Repentance / Repentance+) 核心数值与机制计算器。
//!
//! 纯 Rust `std` 实现，无外部依赖，可直接作为独立模块集成到前端或终端工具中。
//! 覆盖 7 项机制：伤害、射速、幸运、交易房、星象房、献祭房、主动充能。

/// 可用计算器元数据列表：`(工具中文名, 参数提示及范围（空格分割）, 示例数字输入, 来源网址)`。
pub const TOOLS: &[(&str, &str, &str, &str)] = &[
    (
        "伤害计算",
        "角色倍率(0.1~5) 常规伤害加成(-0.83~200) [固定伤害加成(0~200) 道具总倍率(0.05~50)]，空格分割",
        "1 1.5 2 1.5",
        "https://bindingofisaacrebirth.wiki.gg/wiki/Damage",
    ),
    (
        "射速计算",
        "常规射速加成(-5~20) [突破软上限加成(-5~50) 射速倍率(0.1~10)]，空格分割",
        "1.4 0.5 1",
        "https://bindingofisaacrebirth.wiki.gg/wiki/Tears",
    ),
    (
        "幸运触发率",
        "道具编号(0全部/1严厉的爱/2圣光/3断魂椒/4鸟眼椒/5苹果/6安乐死/7小魔角/8邪眼裂口/9强力安眠药/10拟寄生物/11洛基的角/12妈妈的眼睛/13鼻窦炎) 面板幸运(-20~50) [泪滴饰品(0/1)]，空格分割",
        "0 5",
        "https://bindingofisaacrebirth.wiki.gg/wiki/Luck",
    ),
    (
        "交易房概率",
        "本层无红心伤(0/1) 头目无红心伤(0/1) 近层开房(0无/1上层/2前两层) 额外加成%(0~200) 天使状态(0未解锁/1跳过未进/2常规50%/3圣餐) 强加成数(0~2) 弱加成数(0~3) [山羊头(0/1)]，空格分割",
        "1 1 0 0 2 0 1",
        "https://bindingofisaacrebirth.wiki.gg/wiki/Devil_Room",
    ),
    (
        "星象房概率",
        "跳过宝箱房数(0~6) 已进过星象房(0/1) 魔力八号球(0/1) 水晶球(0/1) 望远镜片(0/1) 腊肠(0/1)，空格分割",
        "2 0 1 0 0 0",
        "https://bindingofisaacrebirth.wiki.gg/wiki/Planetarium",
    ),
    (
        "献祭房收益",
        "已献祭次数(0~20) 计划再献祭次数(1~20) [本局已恶魔交易(0/1)]，空格分割",
        "0 7 0",
        "https://bindingofisaacrebirth.wiki.gg/wiki/Sacrifice_Room",
    ),
    (
        "主动充能",
        "最大充能格数(1~12) 9伏特(0/1) 7号电池(0/1) 4.5伏特(0/1) 蓄电池(0/1) [当前层数Stage(1~13)]，空格分割",
        "6 1 1 0 0 5",
        "https://bindingofisaacrebirth.wiki.gg/wiki/Activated_collectibles",
    ),
];

/// 按索引执行对应机制计算，返回面向中文用户的详细计算说明；输入非法时返回中文错误提示。
pub fn calculate(index: usize, input: &str) -> Result<String, String> {
    match index {
        0 => calc_damage(input),
        1 => calc_tears(input),
        2 => calc_luck(input),
        3 => calc_deal_room(input),
        4 => calc_planetarium(input),
        5 => calc_sacrifice_room(input),
        6 => calc_active_charge(input),
        _ => Err(format!(
            "无效的工具索引：{index}（有效范围为 0~{}）",
            TOOLS.len().saturating_sub(1)
        )),
    }
}

// ============================================================================
// 通用参数解析与校验辅助函数
// ============================================================================

fn split_tokens(input: &str) -> Vec<&str> {
    input
        .split(|c: char| c.is_whitespace() || c == ',' || c == '，' || c == ';' || c == '；')
        .filter(|s| !s.is_empty())
        .collect()
}

fn parse_f64_in_range(token: &str, name: &str, min: f64, max: f64) -> Result<f64, String> {
    let val = token
        .parse::<f64>()
        .map_err(|_| format!("参数「{name}」无法解析为数字：'{token}'"))?;
    if !val.is_finite() {
        return Err(format!("参数「{name}」必须是有限实数，不能为 NaN 或无穷大"));
    }
    if val < min || val > max {
        return Err(format!(
            "参数「{name}」超出范围：{val}（允许范围 {min} ~ {max}）"
        ));
    }
    Ok(val)
}

fn parse_u32_in_range(token: &str, name: &str, min: u32, max: u32) -> Result<u32, String> {
    let val = token
        .parse::<u32>()
        .map_err(|_| format!("参数「{name}」无法解析为非负整数：'{token}'"))?;
    if val < min || val > max {
        return Err(format!(
            "参数「{name}」超出范围：{val}（允许范围 {min} ~ {max}）"
        ));
    }
    Ok(val)
}

fn parse_bool_flag(token: &str, name: &str) -> Result<bool, String> {
    match parse_u32_in_range(token, name, 0, 1)? {
        0 => Ok(false),
        1 => Ok(true),
        _ => unreachable!(),
    }
}

// ============================================================================
// 0. 伤害计算器 (Damage)
// ============================================================================

fn effective_damage(char_mult: f64, total_dmg_ups: f64, flat_dmg: f64, item_mult: f64) -> f64 {
    let base_char_dmg = 3.5 * char_mult;
    let radicand = (total_dmg_ups * 1.2 + 1.0).max(0.0);
    let scaled = base_char_dmg * radicand.sqrt();
    let raw = (scaled + flat_dmg) * item_mult;
    raw.max(0.5)
}

fn calc_damage(input: &str) -> Result<String, String> {
    let tokens = split_tokens(input);
    if tokens.len() < 2 || tokens.len() > 4 {
        return Err(
            "伤害计算需要 2~4 个参数：角色倍率 常规伤害加成 [固定伤害加成] [道具总倍率]。\n示例：1 1.5 2 1.5"
                .to_string(),
        );
    }

    let char_mult = parse_f64_in_range(tokens[0], "角色倍率", 0.1, 5.0)?;
    let total_dmg_ups = parse_f64_in_range(tokens[1], "常规伤害加成", -0.83, 200.0)?;
    let flat_dmg = if tokens.len() >= 3 {
        parse_f64_in_range(tokens[2], "固定伤害加成", 0.0, 200.0)?
    } else {
        0.0
    };
    let item_mult = if tokens.len() >= 4 {
        parse_f64_in_range(tokens[3], "道具总倍率", 0.05, 50.0)?
    } else {
        1.0
    };

    let base_char_dmg = 3.5 * char_mult;
    let radicand = (total_dmg_ups * 1.2 + 1.0).max(0.0);
    let sqrt_factor = radicand.sqrt();
    let scaled_dmg = base_char_dmg * sqrt_factor;
    let before_item_mult = scaled_dmg + flat_dmg;
    let raw_final = before_item_mult * item_mult;
    let final_dmg = raw_final.max(0.5);

    // 边际收益：在当前基础上额外 +1.0 常规伤害 vs +1.0 固定伤害
    let next_std_dmg = effective_damage(char_mult, total_dmg_ups + 1.0, flat_dmg, item_mult);
    let next_flat_dmg = effective_damage(char_mult, total_dmg_ups, flat_dmg + 1.0, item_mult);
    let marginal_std = next_std_dmg - final_dmg;
    let marginal_flat = next_flat_dmg - final_dmg;

    let mut out = String::new();
    out.push_str("【伤害计算结果（忏悔标准有效伤害模型）】\n");
    out.push_str(&format!(
        "输入条件：角色倍率 ×{char_mult:.2}｜常规伤害加成 {total_dmg_ups:+.2}｜固定伤害加成 +{flat_dmg:.2}｜道具总倍率 ×{item_mult:.2}\n"
    ));
    out.push_str("计算公式：\n");
    out.push_str("  EffectiveDmg = max(0.5, (3.5 × 角色倍率 × sqrt(常规加成 × 1.2 + 1) + 固定加成) × 道具总倍率)\n");
    out.push_str("分步计算：\n");
    out.push_str(&format!(
        "  1. 角色基础伤害 = 3.50 × {char_mult:.2} = {base_char_dmg:.3}\n"
    ));
    out.push_str(&format!(
        "  2. 递减开方系数 = sqrt({total_dmg_ups:.2} × 1.2 + 1) = sqrt({radicand:.4}) ≈ {sqrt_factor:.4}\n"
    ));
    out.push_str(&format!(
        "  3. 开方后伤害   = {base_char_dmg:.3} × {sqrt_factor:.4} ≈ {scaled_dmg:.3}\n"
    ));
    out.push_str(&format!(
        "  4. 加固定伤害   = {scaled_dmg:.3} + {flat_dmg:.2} = {before_item_mult:.3}\n"
    ));
    out.push_str(&format!(
        "  5. 乘道具倍率   = {before_item_mult:.3} × {item_mult:.2} ≈ {raw_final:.3}"
    ));
    if raw_final < 0.5 {
        out.push_str("（触发 0.50 伤害下限保护）\n");
    } else {
        out.push('\n');
    }
    out.push_str(&format!(
        "\n最终有效伤害：约 {final_dmg:.2}（面板数值通常保留两位小数，存在浮点微差）\n"
    ));
    out.push_str(&format!(
        "当前边际收益：再拿 +1.0 常规伤害 ≈ +{marginal_std:.2}；再拿 +1.0 固定伤害 ≈ +{marginal_flat:.2}\n"
    ));
    out.push_str("\n适用范围与特殊情形：\n");
    out.push_str("• 常见角色倍率：以撒/抹大拉/???/游魂 1.00；该隐/店长 1.20；犹大 1.35；夏娃(常态) 0.75；阿撒泻勒 1.50；堕化失落者 1.30。\n");
    out.push_str("• 倍率不叠加特例：柯吉猫的头(×1.5)、魔法蘑菇(×1.5)、彼列之书+殉道者之血(×1.5) 三者互不叠加，请只计入一次 ×1.5。\n");
    out.push_str("• 独立倍率道具：圣心(×2.3)、巨人独眼(×2.0，另+4常规)、夏娃的睫毛膏(×2.0)、光之王冠(满红心×2.0)、豆奶(×0.2)、杏仁奶(×0.3) 通常独立相乘。\n");
    out.push_str("• 固定伤害代表：饰品「弯羊角」(+2.0)、「吐根酊」(+40.0) 绕过开方递减；部分特殊道具（如金钱=力量、眼球突出近距衰减、硫磺火多段、天秤座、谷底石）实际单次或秒伤不等于单一泪弹面板。\n");

    Ok(out)
}

// ============================================================================
// 1. 射速计算器 (Tears / Fire Rate)
// ============================================================================

/// 忏悔版基础射速延迟公式（保留浮点，不向下取整）。
fn raw_tear_delay(total_tears: f64) -> (f64, &'static str) {
    let neg_threshold = -10.0 / 13.0; // ≈ -0.76923（Wiki 常简记为 -0.77）
    if total_tears >= 0.0 {
        let d = 16.0 - 6.0 * (total_tears * 1.3 + 1.0).sqrt();
        (d, "T ≥ 0：Delay = 16 - 6 × sqrt(1.3 × T + 1)")
    } else if total_tears > neg_threshold {
        let d = 16.0 - 6.0 * (total_tears * 1.3 + 1.0).sqrt() - 6.0 * total_tears;
        (
            d,
            "-10/13 < T < 0：Delay = 16 - 6 × sqrt(1.3 × T + 1) - 6 × T",
        )
    } else {
        let d = 16.0 - 6.0 * total_tears;
        (d, "T ≤ -10/13：Delay = 16 - 6 × T")
    }
}

fn calc_tears(input: &str) -> Result<String, String> {
    let tokens = split_tokens(input);
    if tokens.is_empty() || tokens.len() > 3 {
        return Err(
            "射速计算需要 1~3 个参数：常规射速加成 [突破软上限加成] [射速倍率]。\n示例：1.4 0.5 1"
                .to_string(),
        );
    }

    let total_tears = parse_f64_in_range(tokens[0], "常规射速加成", -5.0, 20.0)?;
    let flat_fire_rate = if tokens.len() >= 2 {
        parse_f64_in_range(tokens[1], "突破软上限加成", -5.0, 50.0)?
    } else {
        0.0
    };
    let tears_mult = if tokens.len() >= 3 {
        parse_f64_in_range(tokens[2], "射速倍率", 0.1, 10.0)?
    } else {
        1.0
    };

    let (raw_delay, branch_desc) = raw_tear_delay(total_tears);
    let capped_delay = raw_delay.max(5.0);
    let soft_cap_hit = raw_delay <= 5.0;
    let base_fire_rate = 30.0 / (capped_delay + 1.0);

    // 常规顺序：软上限后的基础发/秒 + 突破上限直接加成，再乘倍率，最后受 120 发/秒硬上限约束
    let after_flat = (base_fire_rate + flat_fire_rate).max(0.01);
    let raw_final_rate = after_flat * tears_mult;
    let hard_cap_hit = raw_final_rate >= 120.0;
    let final_rate = raw_final_rate.clamp(0.01, 120.0);
    let equiv_delay = 30.0 / final_rate - 1.0;

    // 软上限阈值 T_cap = ((11/6)^2 - 1) / 1.3 ≈ 1.816239
    let t_cap = ((11.0_f64 / 6.0_f64).powi(2) - 1.0) / 1.3;
    let remain_to_soft_cap = (t_cap - total_tears).max(0.0);

    let mut out = String::new();
    out.push_str("【射速计算结果（忏悔浮点延迟模型）】\n");
    out.push_str(&format!(
        "输入条件：常规射速加成 {total_tears:+.2}｜突破软上限加成 {flat_fire_rate:+.2} 发/秒｜射速倍率 ×{tears_mult:.2}\n"
    ));
    out.push_str(&format!("适用分段公式：{branch_desc}\n"));
    out.push_str("分步计算：\n");
    out.push_str(&format!(
        "  1. 常规公式延迟 = {raw_delay:.3} 帧{}\n",
        if soft_cap_hit {
            "（触及常规软上限 5.00 帧，常规部分锁为 5.00 帧）"
        } else {
            ""
        }
    ));
    out.push_str(&format!(
        "  2. 常规基础射速 = 30 / ({capped_delay:.3} + 1) ≈ {base_fire_rate:.2} 发/秒\n"
    ));
    out.push_str(&format!(
        "  3. 叠加突破上限 = {base_fire_rate:.2} + ({flat_fire_rate:+.2}) = {after_flat:.2} 发/秒\n"
    ));
    out.push_str(&format!(
        "  4. 乘以射速倍率 = {after_flat:.2} × {tears_mult:.2} ≈ {raw_final_rate:.2} 发/秒{}\n",
        if hard_cap_hit {
            "（触及忏悔硬上限 120.00 发/秒）"
        } else {
            ""
        }
    ));
    out.push_str(&format!(
        "\n最终面板射速：约 {final_rate:.2} 发/秒（等效 MaxFireDelay ≈ {equiv_delay:.2} 帧）\n"
    ));
    if soft_cap_hit {
        out.push_str("软上限状态：常规射速加成已达软上限（T ≈ 1.82，基础 5.00 发/秒），继续拿普通射速上升道具不再提升基础部分。\n");
    } else {
        out.push_str(&format!(
            "距离 5.00 软上限：还需约 +{remain_to_soft_cap:.2} 常规射速加成（例如约 {} 个 +0.70 常规射速道具）。\n",
            (remain_to_soft_cap / 0.7).ceil() as u32
        ));
    }
    out.push_str("\n适用范围与特殊情形：\n");
    out.push_str("• 忏悔版本与旧版差异：忏悔中 MaxFireDelay 保留浮点数（不再向下取整为整数帧），面板直接显示每秒泪弹数，硬上限为 120.00 发/秒（Delay = -0.75）。\n");
    out.push_str("• 突破软上限常见来源：双鱼座/妈妈的香水/柯吉猫的身体/摩羯座(+0.5)、饰品巨蟹(+1.0)、饰品曲别针等。\n");
    out.push_str("• 常见倍率道具：豆奶(×5.5)、杏仁奶(×4.0)、内眼(×0.51)、变异蜘蛛(×0.42)、巨人独眼(×0.42)、硫磺火(×0.33)、夏娃的睫毛膏(×0.66)。\n");
    out.push_str("• 近似说明：同时持有「突破上限加成」与「射速倍率」时，游戏内不同道具的先后生效顺序存在个例差异（如部分降速倍率在特定加值前结算），请以实机面板为准。\n");

    Ok(out)
}

// ============================================================================
// 2. 幸运触发率计算器 (Luck)
// ============================================================================

#[derive(Clone, Copy)]
enum LuckFormula {
    /// P = 1 / max(min_denom, base_denom - coeff * luck)
    InvLinear {
        base_denom: f64,
        coeff: f64,
        min_denom: f64,
        cap_luck: f64,
    },
    /// P = clamp(base + step * luck, 0, max_p)
    Linear {
        base: f64,
        step: f64,
        max_p: f64,
        cap_luck: f64,
    },
    /// 固定概率，不受幸运影响
    Constant(f64),
}

struct LuckItem {
    id: u32,
    name_zh: &'static str,
    name_en: &'static str,
    effect: &'static str,
    formula_desc: &'static str,
    formula: LuckFormula,
    note: &'static str,
}

const LUCK_ITEMS: &[LuckItem] = &[
    LuckItem {
        id: 1,
        name_zh: "严厉的爱",
        name_en: "Tough Love",
        effect: "发射牙齿泪弹，造成 3.2× 角色伤害",
        formula_desc: "1 / max(1, 10 - L)",
        formula: LuckFormula::InvLinear {
            base_denom: 10.0,
            coeff: 1.0,
            min_denom: 1.0,
            cap_luck: 9.0,
        },
        note: "0 幸运 10%，幸运 ≥ 9 必触发(100%)；饰品「咬碎器 Jaw Breaker」采用相同触发机制。",
    },
    LuckItem {
        id: 2,
        name_zh: "圣光",
        name_en: "Holy Light",
        effect: "击中时降下圣光柱，造成 3× 角色伤害",
        formula_desc: "min(50%, 1 / max(2, 10 - 0.9 × L))",
        formula: LuckFormula::InvLinear {
            base_denom: 10.0,
            coeff: 0.9,
            min_denom: 2.0,
            cap_luck: 8.89,
        },
        note: "0 幸运 10%，约 8.89（面板 9）幸运达到 50% 上限，无法堆至 100%。",
    },
    LuckItem {
        id: 3,
        name_zh: "断魂椒",
        name_en: "Ghost Pepper",
        effect: "发射幽灵蓝火，阻挡敌方弹幕并造成持续伤害",
        formula_desc: "min(50%, 1 / max(2, 12 - L))",
        formula: LuckFormula::InvLinear {
            base_denom: 12.0,
            coeff: 1.0,
            min_denom: 2.0,
            cap_luck: 10.0,
        },
        note: "0 幸运约 8.33%，幸运 ≥ 10 达到 50% 上限；配「完美主义(+10 幸运)」即满上限。",
    },
    LuckItem {
        id: 4,
        name_zh: "鸟眼椒",
        name_en: "Bird's Eye",
        effect: "发射红色火焰，可挡 4 次弹幕/伤害或持续 10 秒",
        formula_desc: "min(50%, 1 / max(2, 12 - L))",
        formula: LuckFormula::InvLinear {
            base_denom: 12.0,
            coeff: 1.0,
            min_denom: 2.0,
            cap_luck: 10.0,
        },
        note: "触发公式与断魂椒一致：0 幸运约 8.33%，幸运 ≥ 10 封顶 50%。",
    },
    LuckItem {
        id: 5,
        name_zh: "苹果！",
        name_en: "Apple!",
        effect: "发射刀片泪弹，造成 4× 角色伤害（附带射速+0.3）",
        formula_desc: "1 / max(1, 15 - L)",
        formula: LuckFormula::InvLinear {
            base_denom: 15.0,
            coeff: 1.0,
            min_denom: 1.0,
            cap_luck: 14.0,
        },
        note: "0 幸运约 6.67%，幸运 ≥ 14 必触发(100%)。",
    },
    LuckItem {
        id: 6,
        name_zh: "安乐死",
        name_en: "Euthanasia",
        effect: "发射黑色针筒：秒杀普通怪并爆出 10 颗泪弹；头目 3× 伤害",
        formula_desc: "min(25%, 1 / max(4, 30 - 2 × L))",
        formula: LuckFormula::InvLinear {
            base_denom: 30.0,
            coeff: 2.0,
            min_denom: 4.0,
            cap_luck: 13.0,
        },
        note: "忏悔 / 忏悔+ 按 0 幸运 3.33%、幸运 13 封顶 25% 计（部分旧版本胎衣+上限规则不同）。",
    },
    LuckItem {
        id: 7,
        name_zh: "小魔角",
        name_en: "Little Horn",
        effect: "召唤巨角恶魔手：秒杀普通怪，对头目造成固定 36 点伤害",
        formula_desc: "min(20%, 1 / max(5, 20 - L))",
        formula: LuckFormula::InvLinear {
            base_denom: 20.0,
            coeff: 1.0,
            min_denom: 5.0,
            cap_luck: 15.0,
        },
        note: "0 幸运 5%，幸运 ≥ 15 封顶 20%。",
    },
    LuckItem {
        id: 8,
        name_zh: "邪眼裂口",
        name_en: "Ocular Rift",
        effect: "落地生成黑洞裂隙，吸引敌人/弹幕并每秒造成 3× 伤害",
        formula_desc: "min(20%, 1 / max(5, 20 - L))",
        formula: LuckFormula::InvLinear {
            base_denom: 20.0,
            coeff: 1.0,
            min_denom: 5.0,
            cap_luck: 15.0,
        },
        note: "忏悔+ EID 标准为 0 幸运 5%、幸运 15 封顶 20%。",
    },
    LuckItem {
        id: 9,
        name_zh: "强力安眠药",
        name_en: "Knockout Drops",
        effect: "发射拳头泪弹，强力击退并混乱敌人（撞墙附加伤害）",
        formula_desc: "1 / max(1, 10 - L)",
        formula: LuckFormula::InvLinear {
            base_denom: 10.0,
            coeff: 1.0,
            min_denom: 1.0,
            cap_luck: 9.0,
        },
        note: "0 幸运 10%，幸运 ≥ 9 必触发(100%)。",
    },
    LuckItem {
        id: 10,
        name_zh: "拟寄生物",
        name_en: "Parasitoid",
        effect: "发射虫卵，生成减速水迹与 1~2 只蓝蜘蛛/蓝苍蝇",
        formula_desc: "min(50%, 1 / max(2, 7 - L))",
        formula: LuckFormula::InvLinear {
            base_denom: 7.0,
            coeff: 1.0,
            min_denom: 2.0,
            cap_luck: 5.0,
        },
        note: "0 幸运约 14.29%（EID 简写 15%），幸运 ≥ 5 封顶 50%。",
    },
    LuckItem {
        id: 11,
        name_zh: "洛基的角",
        name_en: "Loki's Horns",
        effect: "同时向四个正交方向发射泪弹",
        formula_desc: "clamp(25% + 5% × L, 0%, 100%)",
        formula: LuckFormula::Linear {
            base: 0.25,
            step: 0.05,
            max_p: 1.0,
            cap_luck: 15.0,
        },
        note: "忏悔中为线性增长：0 幸运 25%，幸运 ≥ 15 达 100%，幸运 ≤ -5 降至 0%。",
    },
    LuckItem {
        id: 12,
        name_zh: "妈妈的眼睛",
        name_en: "Mom's Eye",
        effect: "额外向脑后发射 1 颗泪弹",
        formula_desc: "clamp(50% + 10% × L, 0%, 100%)",
        formula: LuckFormula::Linear {
            base: 0.50,
            step: 0.10,
            max_p: 1.0,
            cap_luck: 5.0,
        },
        note: "0 幸运 50%，幸运 ≥ 5 必向后发射(100%)。",
    },
    LuckItem {
        id: 13,
        name_zh: "鼻窦炎",
        name_en: "Sinus Infection",
        effect: "发射粘性鼻屎，粘附敌人每秒造成 1× 伤害持续 10 秒",
        formula_desc: "固定 20%（不受幸运影响）",
        formula: LuckFormula::Constant(0.20),
        note: "重要反例：鼻窦炎在忏悔中固定 20%，不受幸运值或泪滴饰品加成。",
    },
];

fn eval_luck_formula(formula: LuckFormula, eff_luck: f64) -> (f64, Option<f64>) {
    match formula {
        LuckFormula::InvLinear {
            base_denom,
            coeff,
            min_denom,
            cap_luck,
        } => {
            // 负幸运会增大分母从而降低触发率；部分道具实机以整数截断，浮点幸运存在微小阶跃
            let denom = (base_denom - coeff * eff_luck).max(min_denom);
            let p = (1.0 / denom).clamp(0.0, 1.0 / min_denom);
            let need = (cap_luck - eff_luck).max(0.0);
            (p, Some(need))
        }
        LuckFormula::Linear {
            base,
            step,
            max_p,
            cap_luck,
        } => {
            let p = (base + step * eff_luck).clamp(0.0, max_p);
            let need = (cap_luck - eff_luck).max(0.0);
            (p, Some(need))
        }
        LuckFormula::Constant(c) => (c, None),
    }
}

fn calc_luck(input: &str) -> Result<String, String> {
    let tokens = split_tokens(input);
    if tokens.len() < 2 || tokens.len() > 3 {
        return Err(
            "幸运计算需要 2~3 个参数：道具编号(0~13) 面板幸运(-20~50) [泪滴饰品(0/1)]。\n示例：0 5 或 1 5 1"
                .to_string(),
        );
    }

    let item_id = parse_u32_in_range(tokens[0], "道具编号", 0, 13)?;
    let raw_luck = parse_f64_in_range(tokens[1], "面板幸运", -20.0, 50.0)?;
    let has_teardrop = if tokens.len() >= 3 {
        parse_bool_flag(tokens[2], "泪滴饰品")?
    } else {
        false
    };

    let eff_luck = raw_luck + if has_teardrop { 3.0 } else { 0.0 };

    let mut out = String::new();
    out.push_str("【幸运触发率计算结果（按具体道具）】\n");
    out.push_str(&format!(
        "输入条件：面板幸运 {raw_luck:+.2}｜泪滴饰品 {}｜泪弹特效等效幸运 {eff_luck:+.2}\n",
        if has_teardrop {
            "持有(+3等效幸运)"
        } else {
            "未持有"
        }
    ));

    if item_id == 0 {
        out.push_str("\n全部内置道具触发率一览：\n");
        for item in LUCK_ITEMS {
            let (p, need) = eval_luck_formula(item.formula, eff_luck);
            let cap_info = match need {
                None => "固定概率，不受幸运影响".to_string(),
                Some(n) if n <= 1e-6 => "已达上限".to_string(),
                Some(n) => format!("距上限还差 {n:.2} 幸运"),
            };
            out.push_str(&format!(
                "  [{:>2}] {}（{}）：约 {:>6.2}%｜公式 {}｜{}\n",
                item.id,
                item.name_zh,
                item.name_en,
                p * 100.0,
                item.formula_desc,
                cap_info
            ));
        }
    } else {
        let item = LUCK_ITEMS
            .iter()
            .find(|i| i.id == item_id)
            .ok_or_else(|| format!("未找到道具编号：{item_id}"))?;
        let (p, need) = eval_luck_formula(item.formula, eff_luck);
        out.push_str(&format!(
            "\n目标道具：[{}] {}（{}）\n",
            item.id, item.name_zh, item.name_en
        ));
        out.push_str(&format!("道具效果：{}\n", item.effect));
        out.push_str(&format!("触发公式：{}\n", item.formula_desc));
        out.push_str(&format!("当前触发概率：约 {:.2}%\n", p * 100.0));
        match need {
            None => out.push_str("上限进度：该道具为固定概率，不随幸运变化。\n"),
            Some(n) if n <= 1e-6 => out.push_str("上限进度：已达到该道具最高触发率上限。\n"),
            Some(n) => out.push_str(&format!("上限进度：距满上限还需 +{n:.2} 等效幸运。\n")),
        }
        out.push_str(&format!("道具备注：{}\n", item.note));
    }

    out.push_str("\n适用范围与特殊情形：\n");
    out.push_str("• 泪滴饰品 (Teardrop Charm)：不改变面板幸运，但对泪弹特效判定等效 +3 幸运（对鼻窦炎等固定概率道具无效）。\n");
    out.push_str("• 完美主义 (Perfection)：连续 3 层头目无伤获得，提供 +10 幸运（受伤即碎），可直接顶满严厉的爱/圣光/断魂椒/鸟眼椒/强力安眠药/拟寄生物/妈妈的眼睛。\n");
    out.push_str("• 负幸运与小数幸运：部分道具源码对幸运做整数向下取整或分段保底，小数幸运与深负幸运下的真实值可能存在小幅阶跃，勿作伪精确解读。\n");
    out.push_str("• 多特效与非泪弹武器：多个泪弹特效一般独立判定，但硫磺火、科技、妈刀等特殊武器存在单独触发频率或按帧判定，不直接等同于单颗泪弹概率。\n");
    out.push_str("• 清理房间掉落：幸运也提升清房掉物率，但具体掉落类型受楼层、饰品与种子权重影响，本工具不虚构清房掉物精确表。\n");

    Ok(out)
}

// ============================================================================
// 3. 交易房概率计算器 (Devil Room / Angel Room)
// ============================================================================

fn calc_deal_room(input: &str) -> Result<String, String> {
    let tokens = split_tokens(input);
    if tokens.len() < 7 || tokens.len() > 8 {
        return Err(
            "交易房概率需要 7~8 个参数：本层无红心伤(0/1) 头目无红心伤(0/1) 近层开房(0无/1上层/2前两层) 额外加成%(0~200) 天使状态(0~3) 强加成数(0~2) 弱加成数(0~3) [山羊头(0/1)]。\n示例：1 1 0 0 2 0 1"
                .to_string(),
        );
    }

    let no_floor_red_dmg = parse_bool_flag(tokens[0], "本层无红心伤")?;
    let no_boss_red_dmg = parse_bool_flag(tokens[1], "头目无红心伤")?;
    let recent_deal = parse_u32_in_range(tokens[2], "近层开房", 0, 2)?;
    let extra_pct = parse_f64_in_range(tokens[3], "额外加成%", 0.0, 200.0)?;
    let angel_state = parse_u32_in_range(tokens[4], "天使状态", 0, 3)?;
    let strong_bonuses = parse_u32_in_range(tokens[5], "强加成数", 0, 2)?;
    let weak_bonuses = parse_u32_in_range(tokens[6], "弱加成数", 0, 3)?;
    let has_goat_head = if tokens.len() >= 8 {
        parse_bool_flag(tokens[7], "山羊头")?
    } else {
        false
    };

    // 第一步：总开房率 P_deal
    let base = 0.01;
    let floor_bonus = if no_floor_red_dmg { 0.99 } else { 0.0 };
    let boss_bonus = if no_boss_red_dmg { 0.35 } else { 0.0 };
    let extra_bonus = extra_pct / 100.0;
    let raw_sum = base + floor_bonus + boss_bonus + extra_bonus;

    let (recent_mult, recent_desc) = match recent_deal {
        0 => (1.0, "近两层未开过交易房（×1.00）"),
        1 => (0.25, "上一层刚开过交易房（×0.25）"),
        2 => (0.50, "前两层开过交易房、上一层未开（×0.50）"),
        _ => unreachable!(),
    };

    let guaranteed_door = has_goat_head || angel_state == 3;
    let p_deal = if guaranteed_door {
        1.0
    } else {
        (raw_sum * recent_mult).clamp(0.0, 1.0)
    };

    // 第二步：天使房转换率 P(Angel | Deal)
    let (p_angel_given_deal, angel_desc, angel_formula_line) = match angel_state {
        0 => (
            0.0,
            "未满足天使房前置（首次开恶魔门前，或已做耗血恶魔交易且无祝福/豁免）",
            "P(天使|开门) = 0%（需先开过恶魔门且不做耗血交易，或获得献祭/忏悔室祝福、美德之书、圣餐）".to_string(),
        ),
        1 => (
            1.0,
            "跳过首个恶魔房且未踏入（忏悔保底天使线）",
            "P(天使|开门) = 100%（忏悔规则：看到恶魔门但完全不进入，下次开启的交易门必为天使房）".to_string(),
        ),
        2 => {
            let fail = 0.5_f64
                * 0.5_f64.powi(strong_bonuses as i32)
                * 0.75_f64.powi(weak_bonuses as i32);
            let p = (1.0 - fail).clamp(0.0, 1.0);
            (
                p,
                "常规天使房线（独立掷硬币检定）",
                format!(
                    "P(天使|开门) = 1 - 0.5 × 0.5^{strong_bonuses} × 0.75^{weak_bonuses} = 1 - {fail:.4} = {:.2}%",
                    p * 100.0
                ),
            )
        }
        3 => (
            1.0,
            "持有圣餐 (Eucharist)",
            "P(天使|开门) = 100% 且总开房率锁定 100%（必开天使房）".to_string(),
        ),
        _ => unreachable!(),
    };

    let hud_angel = p_deal * p_angel_given_deal;
    let hud_devil = p_deal * (1.0 - p_angel_given_deal);

    let mut out = String::new();
    out.push_str("【交易房概率计算结果（恶魔房 / 天使房）】\n");
    out.push_str("输入条件：\n");
    out.push_str(&format!(
        "  • 本层无红心伤：{}（+{:.0}%）｜头目无红心伤：{}（+{:.0}%）\n",
        if no_floor_red_dmg { "是" } else { "否" },
        floor_bonus * 100.0,
        if no_boss_red_dmg { "是" } else { "否" },
        boss_bonus * 100.0,
    ));
    out.push_str(&format!("  • 近层开房状态：{recent_desc}\n"));
    out.push_str(&format!(
        "  • 道具/行为额外加成：+{extra_pct:.1}%｜山羊头：{}\n",
        if has_goat_head {
            "持有(必开门)"
        } else {
            "未持有"
        }
    ));
    out.push_str(&format!(
        "  • 天使房状态：{angel_desc}（强加成 {strong_bonuses} 项，弱加成 {weak_bonuses} 项）\n"
    ));

    out.push_str("\n一、总开房率公式与计算：\n");
    if guaranteed_door {
        out.push_str("  公式：持有山羊头或圣餐 → P_deal = 100.00%（不受红心伤与近层衰减影响）\n");
    } else {
        out.push_str("  公式：P_deal = clamp((1% + 本层无伤99% + 头目无伤35% + 额外加成%) × 近层乘数, 0%, 100%)\n");
        out.push_str(&format!(
            "  代入：({:.2}% + {:.2}% + {:.2}% + {:.2}%) × {:.2} = {:.2}% → 封顶后 {:.2}%\n",
            base * 100.0,
            floor_bonus * 100.0,
            boss_bonus * 100.0,
            extra_bonus * 100.0,
            recent_mult,
            raw_sum * recent_mult * 100.0,
            p_deal * 100.0
        ));
    }

    out.push_str("\n二、天使房转换率公式与计算：\n");
    out.push_str(&format!("  {angel_formula_line}\n"));

    out.push_str("\n三、面板显示概率（Found HUD 口径）：\n");
    out.push_str(&format!("  • 总交易门开启概率：{:.2}%\n", p_deal * 100.0));
    out.push_str(&format!(
        "  • 恶魔房显示概率 = P_deal × (1 - P_angel) = {:.2}%\n",
        hud_devil * 100.0
    ));
    out.push_str(&format!(
        "  • 天使房显示概率 = P_deal × P_angel       = {:.2}%\n",
        hud_angel * 100.0
    ));

    if no_floor_red_dmg && !no_boss_red_dmg {
        out.push_str("\n提示：输入了「本层无红心伤=1」但「头目无红心伤=0」，实战中头目受红心伤必然同时破坏本层无红心伤，请核对输入。\n");
    }

    out.push_str("\n适用范围与特殊情形：\n");
    out.push_str("• 适用楼层：第 2 层（地下室 II）起至子宫 II 有效；第 1 层自然开房率为 0%（不含迷宫诅咒、传送与红箱子）。\n");
    out.push_str("• 常见额外加成%：五芒星首件 +10%（次件 +5%）、黑蜡烛 +15%、启示录 +17.5%、彼列之书 +12.5%、腊肠 +6.9%、炸死普通乞丐 +35%、炸死店主 +10%。\n");
    out.push_str("• 强加成（50% 独立检定）：本层捐款机捐满 10 枚硬币、献祭房第 5 次「感觉受到了祝福！」、普通忏悔版饰品「念珠段 Rosary Bead」。\n");
    out.push_str("• 弱加成（25% 独立检定）：钥匙碎片 1、钥匙碎片 2、美德之书（美德之书亦使首次交易门必为天使房）。\n");
    out.push_str("• 版本与特殊修正：忏悔+ 中「念珠段」改为直接将恶魔房替换为天使房；献祭房第 3 次祝福为 +15% 独立检定；忏悔室祝福每次叠加 +10%（上限 10 次）且可豁免已恶魔交易限制；魂心/黑心/骨心/自残卖血机掉血均不算红心受伤；二元性 (Duality) 会同时刷出两扇门。\n");

    Ok(out)
}

// ============================================================================
// 4. 星象房概率计算器 (Planetarium)
// ============================================================================

fn calc_planetarium(input: &str) -> Result<String, String> {
    let tokens = split_tokens(input);
    if tokens.len() != 6 {
        return Err(
            "星象房概率需要 6 个参数：跳过宝箱房数(0~6) 已进过星象房(0/1) 魔力八号球(0/1) 水晶球(0/1) 望远镜片(0/1) 腊肠(0/1)。\n示例：2 0 1 0 0 0"
                .to_string(),
        );
    }

    let skipped = parse_u32_in_range(tokens[0], "跳过宝箱房数", 0, 6)?;
    let entered = parse_bool_flag(tokens[1], "已进过星象房")?;
    let magic_8_ball = parse_bool_flag(tokens[2], "魔力八号球")?;
    let crystal_ball = parse_bool_flag(tokens[3], "水晶球")?;
    let telescope_lens = parse_bool_flag(tokens[4], "望远镜片")?;
    let sausage = parse_bool_flag(tokens[5], "腊肠")?;

    let mut out = String::new();
    out.push_str("【星象房尝试生成概率计算结果】\n");
    out.push_str(&format!(
        "输入条件：跳过宝箱房 {skipped} 个｜已进过星象房 {}｜魔力八号球 {}｜水晶球 {}｜望远镜片 {}｜腊肠 {}\n",
        if entered { "是" } else { "否" },
        if magic_8_ball { "有" } else { "无" },
        if crystal_ball { "有" } else { "无" },
        if telescope_lens { "有" } else { "无" },
        if sausage { "有" } else { "无" },
    ));

    let final_pct: f64;
    if entered {
        let base = 1.0;
        let lens_base = if telescope_lens { 9.0 } else { 0.0 };
        final_pct = base + lens_base;
        out.push_str("\n计算公式（本局已进入过星象房后）：\n");
        out.push_str("  P = 1% + (望远镜片永久基础 +9%)\n");
        out.push_str(&format!(
            "  代入：1.0% + {lens_base:.1}% = {final_pct:.1}%\n"
        ));
        out.push_str("说明：首次进入星象房后，跳过宝箱房、魔力八号球、水晶球、腊肠与望远镜片的「首次前额外 +15%」均不再叠加。\n");
    } else {
        let base = 1.0;
        let skip_bonus = (skipped as f64) * 20.0;
        let magic_bonus = if magic_8_ball { 15.0 } else { 0.0 };
        let crystal_bonus = if crystal_ball {
            if skipped >= 1 {
                100.0
            } else {
                15.0
            }
        } else {
            0.0
        };
        let lens_bonus = if telescope_lens { 9.0 + 15.0 } else { 0.0 };
        let sausage_bonus = if sausage { 6.9 } else { 0.0 };

        let raw_sum = base + skip_bonus + magic_bonus + crystal_bonus + lens_bonus + sausage_bonus;
        final_pct = raw_sum.min(100.0);

        out.push_str("\n计算公式（本局尚未进入星象房）：\n");
        out.push_str(
            "  P = min(100%, 基础1% + 跳过宝箱房×20% + 魔力八号球 + 水晶球 + 望远镜片 + 腊肠)\n",
        );
        out.push_str("分项明细：\n");
        out.push_str("  • 基础概率：+1.0%\n");
        out.push_str(&format!(
            "  • 跳过宝箱房：{skipped} × 20% = +{skip_bonus:.1}%\n"
        ));
        if magic_8_ball {
            out.push_str("  • 魔力八号球：+15.0%（多件不叠加）\n");
        }
        if crystal_ball {
            if skipped >= 1 {
                out.push_str("  • 水晶球（已跳过至少 1 个宝箱房）：直接 +100.0%\n");
            } else {
                out.push_str("  • 水晶球（尚未跳过宝箱房）：+15.0%\n");
            }
        }
        if telescope_lens {
            out.push_str("  • 望远镜片：基础 +9.0% + 首次进入前额外 +15.0% = +24.0%\n");
        }
        if sausage {
            out.push_str("  • 腊肠：+6.9%\n");
        }
        out.push_str(&format!(
            "  • 合计：{raw_sum:.1}% → 封顶后 {final_pct:.1}%\n"
        ));
    }

    out.push_str(&format!("\n下层星象房尝试生成概率：{final_pct:.1}%\n"));
    out.push_str("\n适用范围与特殊情形：\n");
    out.push_str("• 解锁前提：需先在单局中拾取 3 件带「星星(stars)」标签的道具解锁星象房。\n");
    out.push_str(&format!(
        "• 可生成章节：常规仅第 1~3 章（含支线）；当前第 4 章（子宫/尸宫）{}生成星象房。\n",
        if telescope_lens {
            "因持有望远镜片而【允许】"
        } else {
            "【不能】"
        }
    ));
    out.push_str("• 「尝试生成」非必出：即使概率为 100%，若该层地图可用死胡同门位不足，星象房仍可能因空间冲突未生成。\n");
    out.push_str("• 迷宫诅咒 (Curse of the Labyrinth)：XL 层含 2 个宝箱房，全部不进可一次计为跳过 2 个宝箱房；进入额外宝箱房（如红钥匙）会扣减 20%。\n");

    Ok(out)
}

// ============================================================================
// 5. 献祭房收益计算器 (Sacrifice Room)
// ============================================================================

fn sacrifice_step_desc(step: u32, devil_deal_taken: bool) -> String {
    match step {
        1 | 2 => "50% 掉落 1 枚普通硬币（不会升级为 5/10 分）；50% 无奖励".to_string(),
        3 => "66.7% (2/3) 触发「你感觉受到了祝福！」（本层天使房额外 +15% 检定）；33.3% (1/3) 无奖励".to_string(),
        4 => "50% 生成 1 个随机宝箱（普通/金/红箱）；50% 无奖励".to_string(),
        5 => "33.3% (1/3) 掉落 3 枚普通硬币；66.7% (2/3) 触发「你感觉受到了祝福！」（本层天使房额外 +50% 检定）".to_string(),
        6 => "33.3% (1/3) 传送至天使房（若本层已进过恶魔房则传回恶魔房）；66.7% (2/3) 生成 1 个随机宝箱".to_string(),
        7 => {
            if devil_deal_taken {
                "【已恶魔交易特殊判定】若已解锁「赎罪 Redemption」，50% 优先生成「赎罪」；未触发时按常规 33.3% 天使房道具 / 66.7% 1 颗魂心判定（即常规分支下天使道具约 16.7%、魂心约 33.3%）".to_string()
            } else {
                "33.3% (1/3) 生成 1 件天使房道具池道具；66.7% (2/3) 掉落 1 颗魂心".to_string()
            }
        }
        8 => "100% 刷出 7 枚即爆滑稽炸弹（Troll Bombs），注意躲避".to_string(),
        9 => "100% 召唤天使头目「乌列 Uriel」（击败掉落钥匙碎片 1，已持有则不重复掉碎片）".to_string(),
        10 => "50% 掉落 7 颗魂心；50% 掉落 30 枚普通硬币".to_string(),
        11 => "100% 召唤天使头目「加百列 Gabriel」（击败掉落钥匙碎片 2，已持有则不重复掉碎片）".to_string(),
        _ => "50% 立即传送至「暗室 Dark Room」；50% 无效果".to_string(),
    }
}

fn calc_sacrifice_room(input: &str) -> Result<String, String> {
    let tokens = split_tokens(input);
    if tokens.len() < 2 || tokens.len() > 3 {
        return Err(
            "献祭房收益需要 2~3 个参数：已献祭次数(0~20) 计划再献祭次数(1~20) [本局已恶魔交易(0/1)]。\n示例：0 7 0"
                .to_string(),
        );
    }

    let current = parse_u32_in_range(tokens[0], "已献祭次数", 0, 20)?;
    let planned = parse_u32_in_range(tokens[1], "计划再献祭次数", 1, 20)?;
    let devil_deal_taken = if tokens.len() >= 3 {
        parse_bool_flag(tokens[2], "本局已恶魔交易")?
    } else {
        false
    };

    let start_step = current + 1;
    let end_step = current + planned;

    let mut out = String::new();
    out.push_str("【献祭房逐次收益与概率计算结果】\n");
    out.push_str(&format!(
        "输入条件：当前已献祭 {current} 次｜计划再献祭 {planned} 次（第 {start_step} ~ {end_step} 次）｜本局已恶魔交易：{}\n",
        if devil_deal_taken { "是" } else { "否" }
    ));
    out.push_str(&format!(
        "地刺固定血量消耗：{planned} 整颗心（不含第 8 次炸弹与第 9/11 次天使战可能承受的额外伤害）\n"
    ));

    out.push_str("\n逐次收益明细：\n");
    let mut bless_fail_prob = 1.0_f64;
    let mut has_bless_step = false;
    let mut dark_room_rolls = 0_u32;
    let mut hits_tp_deal = false;
    let mut hits_angel_item = false;
    let mut hits_troll_bombs = false;
    let mut hits_uriel = false;
    let mut hits_10th = false;
    let mut hits_gabriel = false;

    for step in start_step..=end_step {
        out.push_str(&format!(
            "  第 {:>2} 次：{}\n",
            step,
            sacrifice_step_desc(step, devil_deal_taken)
        ));
        match step {
            3 | 5 => {
                has_bless_step = true;
                bless_fail_prob *= 1.0 / 3.0;
            }
            6 => hits_tp_deal = true,
            7 => hits_angel_item = true,
            8 => hits_troll_bombs = true,
            9 => hits_uriel = true,
            10 => hits_10th = true,
            11 => hits_gabriel = true,
            s if s >= 12 => dark_room_rolls += 1,
            _ => {}
        }
    }

    out.push_str("\n区间关键节点汇总：\n");
    if has_bless_step {
        let p_bless = (1.0 - bless_fail_prob) * 100.0;
        out.push_str(&format!(
            "  • 至少触发 1 次「感觉受到了祝福！」：{p_bless:.2}%\n"
        ));
    }
    if hits_tp_deal {
        out.push_str("  • 第 6 次传送至天使/恶魔房：33.33%（否则 66.67% 得随机宝箱）\n");
    }
    if hits_angel_item {
        if devil_deal_taken {
            out.push_str("  • 第 7 次关键掉落（已恶魔交易且解锁赎罪）：50.00% 赎罪 / 约 16.67% 天使道具 / 约 33.33% 魂心\n");
        } else {
            out.push_str("  • 第 7 次关键掉落：33.33% 天使房道具 / 66.67% 1 颗魂心\n");
        }
    }
    if hits_troll_bombs {
        out.push_str("  • 第 8 次必定生成 7 个滑稽炸弹（注意走位避伤）。\n");
    }
    if hits_uriel {
        out.push_str("  • 第 9 次必战乌列（可获取钥匙碎片 1）。\n");
    }
    if hits_10th {
        out.push_str("  • 第 10 次大奖：50.00% 得 7 颗魂心（续航大回血）/ 50.00% 得 30 枚硬币。\n");
    }
    if hits_gabriel {
        out.push_str("  • 第 11 次必战加百列（可获取钥匙碎片 2）。\n");
    }
    if dark_room_rolls > 0 {
        let p_dark = (1.0 - 0.5_f64.powi(dark_room_rolls as i32)) * 100.0;
        out.push_str(&format!(
            "  • 第 12+ 次传送至暗室（共判定 {dark_room_rolls} 次）：累计至少触发 1 次概率 = 1 - 0.5^{dark_room_rolls} = {p_dark:.2}%\n"
        ));
    }
    if !has_bless_step
        && !hits_tp_deal
        && !hits_angel_item
        && !hits_troll_bombs
        && !hits_uriel
        && !hits_10th
        && !hits_gabriel
        && dark_room_rolls == 0
    {
        out.push_str("  • 本区间仅包含第 1~2 次或第 4 次常规小奖（硬币/宝箱）。\n");
    }

    out.push_str("\n适用范围与特殊情形：\n");
    out.push_str("• 计数按单层独立计算，下层后献祭房次数归零。\n");
    out.push_str("• 飞行无法免疫献祭房地刺；无敌帧、神圣斗篷/木十字架破盾格挡均不计入献祭次数。\n");
    out.push_str("• 献祭房所有随机分支由本局种子预设决定；第 1/2/5/10 次掉落的硬币不会自然升级为 5 分或 10 分。\n");
    out.push_str("• 踩地刺导致的红心受伤会正常触发本层红心伤判定（影响恶魔/天使房自然开房率），魂心/黑心抵挡则不影响。\n");

    Ok(out)
}

// ============================================================================
// 6. 主动充能计算器 (Active Item Recharge)
// ============================================================================

fn stage_name(stage: u32) -> &'static str {
    match stage {
        1 => "地下室 I / 支线 1 层",
        2 => "地下室 II / 支线 2 层",
        3 => "洞穴 I / 矿坑 I",
        4 => "洞穴 II / 矿坑 II",
        5 => "深渊 I / 陵墓 I",
        6 => "深渊 II / 陵墓 II",
        7 => "子宫 I / 尸宫 I",
        8 => "子宫 II / 尸宫 II",
        9 => "蓝子宫 (???) / 死寂",
        10 => "阴间 / 教堂",
        11 => "暗室 / 宝箱",
        12 => "虚空 (The Void)",
        13 => "家 (Home)",
        _ => "未知层",
    }
}

fn calc_active_charge(input: &str) -> Result<String, String> {
    let tokens = split_tokens(input);
    if tokens.len() < 5 || tokens.len() > 6 {
        return Err(
            "主动充能需要 5~6 个参数：最大充能格数(1~12) 9伏特(0/1) 7号电池(0/1) 4.5伏特(0/1) 蓄电池(0/1) [当前层数Stage(1~13)]。\n示例：6 1 1 0 0 5"
                .to_string(),
        );
    }

    let max_charge = parse_u32_in_range(tokens[0], "最大充能格数", 1, 12)?;
    let has_9v = parse_bool_flag(tokens[1], "9伏特")?;
    let has_aaa = parse_bool_flag(tokens[2], "7号电池")?;
    let has_45v = parse_bool_flag(tokens[3], "4.5伏特")?;
    let has_battery = parse_bool_flag(tokens[4], "蓄电池")?;
    let stage = if tokens.len() >= 6 {
        parse_u32_in_range(tokens[5], "当前层数Stage", 1, 13)?
    } else {
        1
    };

    let mut out = String::new();
    out.push_str("【主动道具充能计算结果（忏悔机制）】\n");
    out.push_str(&format!(
        "输入条件：基础最大充能 {max_charge} 格｜9伏特 {}｜7号电池 {}｜4.5伏特 {}｜蓄电池 {}｜当前层数 Stage {stage}（{}）\n",
        if has_9v { "有" } else { "无" },
        if has_aaa { "有" } else { "无" },
        if has_45v { "有" } else { "无" },
        if has_battery { "有" } else { "无" },
        stage_name(stage),
    ));

    let total_capacity = if has_battery {
        max_charge * 2
    } else {
        max_charge
    };
    out.push_str(&format!(
        "最大储能上限：{total_capacity} 格（{}）\n",
        if has_battery {
            format!("主槽 {max_charge} 格 + 蓄电池过载槽 {max_charge} 格，可连放 2 次")
        } else {
            format!("单槽 {max_charge} 格")
        }
    ));

    if has_45v {
        // 4.5伏特模式：清房不充能，改为按伤害充能；7号电池失效
        let dmg_per_bar = 40 + 20 * stage;
        let bars_per_cycle = if has_9v && max_charge >= 2 {
            max_charge - 1
        } else {
            max_charge
        };
        let dmg_per_cycle = dmg_per_bar * bars_per_cycle;
        let dmg_overcharge = dmg_per_bar * max_charge;

        out.push_str("\n充能模式：【4.5伏特伤害充能模式】（清理房间不再充能）\n");
        out.push_str("  公式：每 1 格所需有效伤害 = 40 + 20 × Stage\n");
        out.push_str(&format!(
            "  当前层每格所需伤害：40 + 20 × {stage} = {dmg_per_bar} 点有效伤害\n"
        ));
        if has_9v && max_charge >= 2 {
            out.push_str(&format!(
                "  单次循环充满需求（9伏特用后返还 1 格）：{bars_per_cycle} 格 = {dmg_per_cycle} 点有效伤害\n"
            ));
        } else if has_9v && max_charge == 1 {
            out.push_str(&format!(
                "  单次循环充满需求（1 格主动）：1 格 = {dmg_per_cycle} 点有效伤害（与 9 伏特 15 秒定时充能可并存，空房间不计时）\n"
            ));
        } else {
            out.push_str(&format!(
                "  单次循环充满需求：{bars_per_cycle} 格 = {dmg_per_cycle} 点有效伤害\n"
            ));
        }
        if has_battery {
            out.push_str(&format!(
                "  蓄电池额外过载槽充满需再造成：{max_charge} 格 = {dmg_overcharge} 点有效伤害\n"
            ));
        }
        if has_aaa {
            out.push_str("  冲突提示：持有 4.5 伏特时，饰品「7号电池」被覆盖失效。\n");
        }
        out.push_str("  注意：对敌人造成的溢出致死伤害不计入 4.5 伏特充能累计。\n");
    } else if max_charge == 1 && has_9v {
        // 1 格主动 + 9 伏特：转为 15 秒战斗定时充能
        out.push_str("\n充能模式：【9伏特 1 格主动特殊转换——定时充能】\n");
        out.push_str("  • 1 格充能的主动道具在持有 9 伏特时，会变为「战斗中每 15 秒自动充满」的定时充能模式（仅在房间内存在敌人时倒计时，空房间不充能）。\n");
        out.push_str("  • 清理 1 个普通房间仍可直接充满 1 格。\n");
        if has_aaa {
            out.push_str("  • 饰品「7号电池」无法将 1 格主动降至 0 格，清房仍至少需要 1 间。\n");
        }
        if has_battery {
            out.push_str(
                "  • 持有蓄电池时，可继续过载存满第 2 格（满双格后使用 1 次不会额外返电）。\n",
            );
        }
    } else {
        // 常规清理房间充能模式
        let after_9v_need = if has_9v && max_charge >= 2 {
            max_charge - 1
        } else {
            max_charge
        };
        // 7号电池：清房结算后若恰好差 1 格则补满最后 1 格，但不能把需求降到 0 间
        let normal_rooms = if has_aaa {
            after_9v_need.saturating_sub(1).max(1)
        } else {
            after_9v_need
        };
        // 大房间每间给 2 格；结算后若差 1 格（且未满）由 7 号电池补 1 格
        // 即 k 个大房间提供 2*k 格，若 has_aaa 且 2*k == after_9v_need - 1 则可补满
        let large_rooms = if has_aaa {
            // 需要满足 2*k >= after_9v_need - 1 且 k >= 1
            after_9v_need.saturating_sub(1).div_ceil(2).max(1)
        } else {
            after_9v_need.div_ceil(2).max(1)
        };

        out.push_str("\n充能模式：【常规清理房间充能模式】\n");
        out.push_str(&format!(
            "  • 使用后待补格数：{} 格{}\n",
            after_9v_need,
            if has_9v {
                "（9伏特用后立即返还 1 格）"
            } else {
                ""
            }
        ));
        if has_aaa {
            out.push_str("  • 7号电池机制：清理房间结算后若距充满仅差 1 格，则自动补满最后 1 格（最低仍需清 1 间房）。\n");
        }
        out.push_str(&format!(
            "  • 充满 1 次所需普通房间：{normal_rooms} 间（普通房每间 +1 格）\n"
        ));
        out.push_str(&format!(
            "  • 充满 1 次所需大房间：  {large_rooms} 间（2×2 / 2×1 / L型大房每间 +2 格）\n"
        ));

        if has_battery {
            // 过载槽：9伏特不返还过载槽，7号电池也不触发过载槽（仅主槽差1格时触发）
            let over_normal = max_charge;
            let over_large = max_charge.div_ceil(2);
            out.push_str(&format!(
                "  • 蓄电池过载槽（第 2 次充能）：需再清 {over_normal} 个普通房或 {over_large} 个大房\n"
            ));
            if has_9v {
                out.push_str("  • 蓄电池 + 9伏特特例：双槽全满时使用 1 次，剩余为满主槽，9伏特不会溢出返还充能。\n");
            }
        }
    }

    out.push_str("\n其他常用充能参考与适用范围：\n");
    out.push_str("• 修女服 (Habit)：每受 1 次伤回复 1 格充能；跨接电缆 (Jumper Cables)：每击杀 15 名敌人回复 1 格。\n");
    out.push_str("• 车载电池 (Car Battery)：触发主动道具效果两次，不增加充能格数；发夹饰品 (Hairpin)：进头目房瞬间充满主槽。\n");
    out.push_str("• 特殊类型未纳入本模型：原生定时充能（如蓝色蜡烛/回旋镖，9伏特使其冷却减半）、贪婪模式波次充能、以及无格数无限触发类主动。\n");

    Ok(out)
}

// ============================================================================
// 单元测试（每项机制至少 2 个测试 + 接口与边界测试）
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tools_metadata_and_all_examples_succeed() {
        assert_eq!(TOOLS.len(), 7);
        for (idx, (name, hint, example, url)) in TOOLS.iter().enumerate() {
            assert!(!name.is_empty(), "工具 {idx} 名称为空");
            assert!(!hint.is_empty(), "工具 {idx} 参数提示为空");
            assert!(!example.is_empty(), "工具 {idx} 示例为空");
            assert!(url.starts_with("https://"), "工具 {idx} 来源网址格式不对");
            let res = calculate(idx, example);
            assert!(
                res.is_ok(),
                "工具 {idx}（{name}）示例输入 '{example}' 失败：{res:?}"
            );
        }
        assert!(calculate(7, "1").is_err());
    }

    // --- 0. 伤害计算器测试 ---
    #[test]
    fn test_damage_isaac_default_and_judas() {
        // 以撒初始：3.5 * 1.0 * sqrt(1) = 3.50
        let out = calculate(0, "1 0").unwrap();
        assert!(out.contains("约 3.50"));
        // 犹大初始：3.5 * 1.35 = 4.725 -> 4.73
        let judas = calculate(0, "1.35 0").unwrap();
        assert!(judas.contains("4.725"));
    }

    #[test]
    fn test_damage_curved_horn_and_crickets_head() {
        // 以撒 + 常规0.5(柯吉猫的头) + 弯羊角2.0 + 柯吉猫的头×1.5
        // (3.5 * sqrt(0.5*1.2 + 1) + 2.0) * 1.5 = (3.5 * sqrt(1.6) + 2.0) * 1.5 ≈ 9.64
        let val = effective_damage(1.0, 0.5, 2.0, 1.5);
        assert!((val - 9.64078).abs() < 0.01, "实际值 {val}");
        let out = calculate(0, "1 0.5 2 1.5").unwrap();
        assert!(out.contains("约 9.64"));
        assert!(out.contains("互不叠加"));
    }

    #[test]
    fn test_damage_floor_and_validation() {
        // 极低倍率触发 0.5 下限保护
        let out = calculate(0, "0.75 -0.8 0 0.2").unwrap();
        assert!(out.contains("0.50"));
        assert!(calculate(0, "1").is_err());
        assert!(calculate(0, "1 NaN").is_err());
    }

    // --- 1. 射速计算器测试 ---
    #[test]
    fn test_tears_base_and_soft_cap() {
        // T = 0 -> Delay = 10 -> 30/11 ≈ 2.73 发/秒
        let base = calculate(1, "0").unwrap();
        assert!(base.contains("10.000 帧"));
        assert!(base.contains("约 2.73 发/秒"));

        // T = 2.0 -> 触及 5.00 帧软上限 -> 5.00 发/秒
        let cap = calculate(1, "2").unwrap();
        assert!(cap.contains("软上限"));
        assert!(cap.contains("约 5.00 发/秒"));
    }

    #[test]
    fn test_tears_negative_and_soy_milk_cap_break() {
        // T = -1.0 (<= -10/13): Delay = 16 - 6*(-1) = 22 -> 30/23 ≈ 1.30 发/秒
        let neg = calculate(1, "-1").unwrap();
        assert!(neg.contains("22.000 帧"));
        assert!(neg.contains("约 1.30 发/秒"));

        // 满软上限 5.00 + 巨蟹 +1.0 = 6.00，再乘豆奶 ×5.5 = 33.00 发/秒
        let soy = calculate(1, "2 1 5.5").unwrap();
        assert!(soy.contains("约 33.00 发/秒"));
        assert!(calculate(1, "2 50 5").unwrap().contains("120.00 发/秒"));
    }

    // --- 2. 幸运计算器测试 ---
    #[test]
    fn test_luck_specific_items_verified_values() {
        // 严厉的爱：0 幸运 10%，幸运 9 达 100%
        let tl0 = calculate(2, "1 0").unwrap();
        assert!(tl0.contains("10.00%"));
        let tl9 = calculate(2, "1 9").unwrap();
        assert!(tl9.contains("100.00%"));
        assert!(tl9.contains("已达到该道具最高触发率上限"));

        // 安乐死：0 幸运 3.33%，幸运 13 封顶 25%
        let eu0 = calculate(2, "6 0").unwrap();
        assert!(eu0.contains("3.33%"));
        let eu13 = calculate(2, "6 13").unwrap();
        assert!(eu13.contains("25.00%"));

        // 鼻窦炎：固定 20%，不受幸运和泪滴影响
        let si = calculate(2, "13 20 1").unwrap();
        assert!(si.contains("20.00%"));
        assert!(si.contains("固定概率"));
    }

    #[test]
    fn test_luck_teardrop_charm_and_all_list() {
        // 严厉的爱 + 面板 5 幸运 + 泪滴饰品(+3 -> 8) => 1/(10-8) = 50%
        let td = calculate(2, "1 5 1").unwrap();
        assert!(td.contains("50.00%"));

        // 洛基的角：0 幸运 25%，15 幸运 100%，-5 幸运 0%
        assert!(calculate(2, "11 0").unwrap().contains("25.00%"));
        assert!(calculate(2, "11 15").unwrap().contains("100.00%"));
        assert!(calculate(2, "11 -5").unwrap().contains("0.00%"));

        // 全部列表模式
        let all = calculate(2, "0 10").unwrap();
        assert!(all.contains("断魂椒"));
        assert!(all.contains("圣光"));
        assert!(all.contains("鼻窦炎"));
    }

    // --- 3. 交易房概率计算器测试 ---
    #[test]
    fn test_deal_room_recent_decay_and_angel_checks() {
        // 无红心伤 + 上一层刚开过(×0.25) + 常规天使线 + 1 弱加成(钥匙碎片1)
        // raw_sum = 0.01 + 0.99 + 0.35 = 1.35 -> 1.35 * 0.25 = 33.75%
        // angel|deal = 1 - 0.5 * 0.75 = 62.5%
        // hud_angel = 33.75% * 0.625 = 21.09375% -> 21.09%
        // hud_devil = 33.75% * 0.375 = 12.65625% -> 12.66%
        let out = calculate(3, "1 1 1 0 2 0 1").unwrap();
        assert!(out.contains("33.75%"));
        assert!(out.contains("62.50%"));
        assert!(out.contains("21.09%"));
        assert!(out.contains("12.66%"));
    }

    #[test]
    fn test_deal_room_skip_first_devil_and_eucharist() {
        // 跳过首个恶魔房未踏入(状态1) + 山羊头 => 总开房 100%，天使 100%，恶魔 0%
        let skip = calculate(3, "0 0 1 0 1 0 0 1").unwrap();
        assert!(skip.contains("总交易门开启概率：100.00%"));
        assert!(skip.contains("天使房显示概率 = P_deal × P_angel       = 100.00%"));
        assert!(skip.contains("恶魔房显示概率 = P_deal × (1 - P_angel) = 0.00%"));

        // 圣餐(状态3)：即便受红心伤仍 100% 天使房
        let euch = calculate(3, "0 0 1 0 3 0 0").unwrap();
        assert!(euch.contains("总交易门开启概率：100.00%"));
        assert!(euch.contains("100.00%"));
    }

    // --- 4. 星象房概率计算器测试 ---
    #[test]
    fn test_planetarium_before_and_after_entry() {
        // 跳过 2 宝箱 + 魔力八号球 + 腊肠 = 1 + 40 + 15 + 6.9 = 62.9%
        let out = calculate(4, "2 0 1 0 0 1").unwrap();
        assert!(out.contains("62.9%"));

        // 已进过星象房：无望远镜片 1.0%，有望远镜片 10.0%
        let after_no_lens = calculate(4, "3 1 1 1 0 1").unwrap();
        assert!(after_no_lens.contains("1.0%"));
        let after_lens = calculate(4, "3 1 1 1 1 1").unwrap();
        assert!(after_lens.contains("10.0%"));
    }

    #[test]
    fn test_planetarium_crystal_ball_and_telescope_lens() {
        // 未跳宝箱 + 水晶球 = 1 + 15 = 16.0%
        let cb0 = calculate(4, "0 0 0 1 0 0").unwrap();
        assert!(cb0.contains("16.0%"));

        // 跳 1 宝箱 + 水晶球 => 100.0%
        let cb1 = calculate(4, "1 0 0 1 0 0").unwrap();
        assert!(cb1.contains("100.0%"));

        // 未跳宝箱 + 望远镜片 => 1 + 9 + 15 = 25.0%，且允许子宫/尸宫生成
        let lens = calculate(4, "0 0 0 0 1 0").unwrap();
        assert!(lens.contains("25.0%"));
        assert!(lens.contains("【允许】"));
    }

    // --- 5. 献祭房收益计算器测试 ---
    #[test]
    fn test_sacrifice_room_bless_and_redemption() {
        // 从 0 次献祭到 7 次，未恶魔交易：跨过第 3、5 次，至少一次祝福概率 = 1 - (1/3)^2 = 88.89%
        let out = calculate(5, "0 7 0").unwrap();
        assert!(out.contains("88.89%"));
        assert!(out.contains("33.33% 天使房道具"));

        // 从 6 次再献祭 1 次（即第 7 次），已做恶魔交易 => 提示赎罪 50% 判定
        let red = calculate(5, "6 1 1").unwrap();
        assert!(red.contains("赎罪"));
        assert!(red.contains("50.00%"));
    }

    #[test]
    fn test_sacrifice_room_angels_and_dark_room() {
        // 从 8 次再献祭 6 次（第 9~14 次）：含乌列、10次大奖、加百列、3次暗室判定(1 - 0.5^3 = 87.50%)
        let out = calculate(5, "8 6 0").unwrap();
        assert!(out.contains("乌列"));
        assert!(out.contains("加百列"));
        assert!(out.contains("7 颗魂心"));
        assert!(out.contains("87.50%"));
    }

    // --- 6. 主动充能计算器测试 ---
    #[test]
    fn test_active_charge_room_clear_and_synergies() {
        // 6 格 + 9伏特 + 7号电池 => 6 - 1 - 1 = 4 普通房，2 大房
        let out = calculate(6, "6 1 1 0 0 5").unwrap();
        assert!(out.contains("所需普通房间：4 间"));
        assert!(out.contains("所需大房间：  2 间"));

        // 1 格 + 9伏特 => 15 秒战斗定时充能
        let one_9v = calculate(6, "1 1 0 0 0 1").unwrap();
        assert!(one_9v.contains("15 秒"));
    }

    #[test]
    fn test_active_charge_45_volt_and_conflict() {
        // 6 格 + 9伏特 + 7号电池 + 4.5伏特 + 蓄电池，Stage 12(虚空)
        // 每格伤害 = 40 + 20 * 12 = 280；9伏特返 1 格 -> 5 * 280 = 1400；过载 6 * 280 = 1680；7号电池失效
        let out = calculate(6, "6 1 1 1 1 12").unwrap();
        assert!(out.contains("280 点有效伤害"));
        assert!(out.contains("1400 点有效伤害"));
        assert!(out.contains("1680 点有效伤害"));
        assert!(out.contains("7号电池」被覆盖失效"));
    }
}
