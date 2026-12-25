//! 离线百科和道具实验室。外部 Mod 仅解析静态文件，不执行脚本。
use crate::{Catalog, SaveSnapshot};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    sync::OnceLock,
};

#[derive(Clone, Debug, Deserialize)]
pub struct EncyclopediaEntry {
    pub category: String,
    pub name: String,
    pub detail: String,
    pub key: String,
    pub achievement: Option<u32>,
    pub source: String,
    pub items: Vec<u32>,
}
#[derive(Clone, Debug, Deserialize)]
pub struct ItemInteraction {
    pub a: u32,
    pub b: u32,
    pub kind: String,
    pub detail: String,
    pub source: String,
}
#[derive(Debug, Deserialize)]
pub struct LabData {
    pub weights: BTreeMap<u32, BTreeMap<String, f32>>,
    pub tags: BTreeMap<u32, Vec<String>>,
    pub charge: BTreeMap<u32, String>,
    pools: Vec<Vec<(u32, f64)>>,
    quality: BTreeMap<u32, i8>,
    values: Vec<u32>,
    shifts: Vec<[u32; 3]>,
    pub recipes: BTreeMap<String, u32>,
}
macro_rules! index {
    ($name:ident,$file:literal,$kind:ty) => {
        pub fn $name() -> &'static $kind {
            static CACHE: OnceLock<$kind> = OnceLock::new();
            CACHE.get_or_init(|| {
                serde_json::from_str(include_str!(concat!("../../../data/", $file, ".json")))
                    .expect($file)
            })
        }
    };
}
index!(book, "encyclopedia", Vec<EncyclopediaEntry>);
index!(lab, "lab", LabData);
index!(notes,"notes",BTreeMap<u32,String>);
index!(pairs, "pairs", Vec<ItemInteraction>);
pub fn item_name(c: &Catalog, k: u32) -> String {
    c.items
        .iter()
        .find(|i| i.id == k)
        .map(|i| format!("{} C{k}", i.name_zh))
        .unwrap_or_else(|| format!("C{k}"))
}
pub fn unlocked(c: &Catalog, s: Option<&SaveSnapshot>, id: u32) -> bool {
    c.items.iter().find(|x| x.id == id).is_some_and(|x| {
        s.is_none()
            || x.default_unlocked
            || x.achievement_id
                .is_some_and(|a| s.unwrap().is_achievement_unlocked(a))
    })
}
pub fn scan_mods(root: &Path) -> Result<Vec<EncyclopediaEntry>, String> {
    let mut out = Vec::new();
    let dirs = if root.join("content").is_dir() {
        vec![root.to_owned()]
    } else {
        fs::read_dir(root)
            .map_err(|_| "未找到 Mod 文件夹，请选择含 content 的目录或其上级目录")?
            .flatten()
            .filter(|d| d.file_type().is_ok_and(|f| f.is_dir()))
            .map(|d| d.path())
            .collect()
    };
    for dir in dirs {
        let label = dir.file_name().unwrap_or_default().to_string_lossy();
        let read = |file: &str| -> Option<String> {
            let f = dir.join(file);
            if !f.is_file()
                || f.metadata().ok()?.len() > 4_000_000
                || !f.canonicalize().ok()?.starts_with(dir.canonicalize().ok()?)
            {
                return None;
            }
            fs::read_to_string(f).ok()
        };
        let title = read("metadata.xml")
            .and_then(|v| {
                roxmltree::Document::parse(&v)
                    .ok()?
                    .descendants()
                    .find(|n| n.has_tag_name("name"))?
                    .text()
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| label.to_string());
        let mut descriptions = BTreeMap::new();
        let literal = regex::Regex::new(
            r#"(?i)EID:add(?:Collectible|Trinket)\s*\(\s*(\d+)\s*,\s*"([^"]+)"\s*,\s*"([^"]*)""#,
        )
        .unwrap();
        for file in ["main.lua", "eid.lua", "descriptions/zh_cn.lua"] {
            if let Some(v) = read(file) {
                for m in literal.captures_iter(&v) {
                    descriptions.insert(
                        (m[1].to_string(), m[3].to_string()),
                        m[2].replace('#', " · "),
                    );
                }
            }
        }
        for f in ["items.xml", "players.xml", "pocketitems.xml"] {
            let Some(src) = read(&format!("content/{f}")) else {
                continue;
            };
            let Ok(doc) = roxmltree::Document::parse(&src) else {
                continue;
            };
            for (j, n) in doc
                .root_element()
                .children()
                .filter(|n| n.is_element())
                .enumerate()
            {
                let Some(name) = n.attribute("name") else {
                    continue;
                };
                let id = n.attribute("id").unwrap_or("动态");
                let text = descriptions
                    .get(&(id.to_owned(), name.to_owned()))
                    .map(String::as_str)
                    .or_else(|| n.attribute("description"))
                    .unwrap_or("动态说明未执行");
                out.push(EncyclopediaEntry {
                    key: format!("mod/{label}/{f}/{j}"),
                    name: name.into(),
                    category: format!("Mod · {title}"),
                    detail: format!("{} · {id}  /  {text}", n.tag_name().name()),
                    achievement: None,
                    source: format!("本地 · {label}/content/{f}"),
                    items: vec![],
                });
            }
        }
    }
    out.sort_by(|a, b| a.key.cmp(&b.key));
    Ok(out)
}

pub fn seed_number(s: &str) -> Result<u32, String> {
    if let Some(number) = s.strip_prefix('#') {
        return number
            .parse()
            .ok()
            .filter(|v| *v > 0)
            .ok_or("请输入正整数种子".into());
    }
    let chars = b"ABCDEFGHJKLMNPQRSTWXYZ01234V6789";
    let text = s.trim().to_ascii_uppercase().replace(' ', "");
    if text.len() != 8 {
        return Err("种子应为 8 位，或 # 加游戏内部数字种子".into());
    }
    let mut val = 0u64;
    for ch in text.bytes() {
        val = val * 32
            + chars
                .iter()
                .position(|&b| b == ch)
                .ok_or("种子含无效字符")? as u64;
    }
    let seed = ((val >> 8) as u32) ^ 0x0fef7ffd;
    let (mut n, mut check) = (seed, 0u8);
    while n != 0 {
        check = check.wrapping_add(n as u8).rotate_left(1);
        n >>= 5;
    }
    if seed == 0 || check != val as u8 {
        return Err("游戏种子校验不通过".into());
    }
    Ok(seed)
}
fn next(mut x: u32, [r, l, t]: [u32; 3]) -> u32 {
    x ^= x >> r;
    x ^= x << l;
    x ^ (x >> t)
}
pub fn craft(seed: u32, materials: &[u32], allowed: &BTreeSet<u32>) -> Result<u32, String> {
    if materials.len() != 8 || materials.iter().any(|&m| !(1..=29).contains(&m)) {
        return Err("需要 8 个 1 至 29 的材料编号".into());
    }
    let d = lab();
    let mut parts = materials.to_vec();
    parts.sort_unstable();
    let key = parts
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",");
    if let Some(id) = d.recipes.get(&key).filter(|id| allowed.contains(*id)) {
        return Ok(*id);
    }
    let mut state = seed;
    let mut score = 0;
    let mut n = [0u32; 30];
    for m in parts {
        let m = m as usize;
        state = next(state, d.shifts[m]);
        n[m] += 1;
        score += d.values[m] as i32;
    }
    let mut weights = [0f64; 733];
    let mut total = 0.;
    for (pool, mul) in [
        (0, 1),
        (1, 2),
        (2, 2),
        (3, n[3] * 10),
        (4, n[4] * 10),
        (5, n[6] * 5),
        (7, n[29] * 10),
        (8, n[5] * 10),
        (9, n[25] * 10),
        (12, n[7] * 10),
        (
            26,
            if n[8] + n[1] + n[12] + n[15] == 0 {
                n[23] * 10
            } else {
                0
            },
        ),
    ] {
        if mul == 0 {
            continue;
        }
        let range = match score - if (3..=5).contains(&pool) { 5 } else { 0 } {
            35.. => 4..=4,
            27.. => 3..=4,
            23.. => 2..=4,
            19.. => 2..=3,
            15.. => 1..=2,
            9.. => 0..=2,
            _ => 0..=1,
        };
        for &(id, w) in &d.pools[pool] {
            if d.quality.get(&id).is_some_and(|q| range.contains(q)) {
                let a = w * mul as f64;
                weights[id as usize] += a;
                total += a;
            }
        }
    }
    for _ in 0..20 {
        state = next(state, d.shifts[6]);
        let mut pick = total * state as f64 * 2.32830615898294e-10;
        for (id, &w) in weights.iter().enumerate() {
            pick -= w;
            if pick < 0.0 {
                if allowed.contains(&(id as u32)) {
                    return Ok(id as u32);
                }
                break;
            }
        }
    }
    Ok(25)
}
pub const EXTRA_TOOLS: &[(&str, &str, &str, &str)] = &[
    (
        "降级骰",
        "道具编号，输入负编号反查前一件；跳过未解锁和隐藏条目",
        "689",
        "https://isaac.huijiwiki.com/wiki/C723",
    ),
    (
        "合成袋",
        "种子 + 八个材料编号，或输入「反查 道具编号」查固定配方。普通单人原版道具池。",
        "#1 1 1 1 1 1 1 1 1",
        "https://isaac.huijiwiki.com/wiki/算法/合成",
    ),
    (
        "道具池",
        "输入道具编号查初始权重，或输入道具池名称列出可用候选",
        "562",
        "https://isaac.huijiwiki.com/wiki/道具池",
    ),
    (
        "套装模拟",
        "输入道具编号，按不同道具统计。特殊变身和消耗品条件参阅百科。",
        "81 133 145",
        "https://isaac.huijiwiki.com/wiki/变身",
    ),
    (
        "组合查询",
        "单件查全部已知互动，输入多件则只查看它们之间的组合",
        "118 395",
        "https://isaac.huijiwiki.com/wiki/道具",
    ),
];
pub fn tool(i: usize) -> (&'static str, &'static str, &'static str, &'static str) {
    crate::mechanics::TOOLS
        .iter()
        .chain(EXTRA_TOOLS)
        .copied()
        .nth(i)
        .unwrap_or(EXTRA_TOOLS[4])
}
pub fn ids(input: &str) -> Result<Vec<u32>, String> {
    let v = input
        .split(|c: char| c.is_whitespace() || ",，+".contains(c))
        .filter(|s| !s.is_empty())
        .map(|s| {
            s.trim_start_matches(['c', 'C'])
                .parse::<u32>()
                .map_err(|_| "请输入道具编号".to_owned())
        })
        .collect::<Result<Vec<_>, _>>()?;
    if v.is_empty() {
        Err("请先输入编号".into())
    } else {
        Ok(v)
    }
}
pub struct CalculatorResult {
    pub text: String,
    pub related: Vec<u32>,
}
pub fn calculate(
    i: usize,
    input: &str,
    c: &Catalog,
    s: Option<&SaveSnapshot>,
) -> Result<CalculatorResult, String> {
    let input = input.trim();
    let mut hits = Vec::new();
    let name = |k| item_name(c, k);
    let available = |id| unlocked(c, s, id);
    let show = |v: &[u32]| v.iter().map(|&k| name(k)).collect::<Vec<_>>().join("  →  ");
    let text = match i {
        0..=6 => crate::mechanics::calculate(i, input)?,
        7 => {
            let n = input
                .trim_start_matches('C')
                .parse::<i32>()
                .map_err(|_| "请输入单个编号")?;
            let id = n.unsigned_abs();
            if !c.items.iter().any(|x| x.id == id) {
                return Err("无此道具编号".into());
            }
            if n < 0 {
                hits = (id + 1..=732).filter(|&k| available(k)).take(1).collect();
            } else {
                hits = (1..id).rev().filter(|&k| available(k)).take(12).collect();
            }
            if hits.is_empty() {
                return Err("已到可用编号边界".into());
            }
            show(&hits)
        }
        8 => {
            if let Some(target) = input.strip_prefix("反查") {
                let k = ids(target)?[0];
                let list = lab()
                    .recipes
                    .iter()
                    .filter(|(_, v)| **v == k)
                    .map(|(r, _)| r.clone())
                    .collect::<Vec<_>>();
                if list.is_empty() {
                    return Err("没有该道具的固定配方，随机配方需要指定种子和材料".into());
                }
                hits.push(k);
                list.join("\n")
            } else {
                let (raw, rest) = input
                    .split_once(char::is_whitespace)
                    .ok_or("请同时提供种子和材料")?;
                let (seed, rest) = if raw.len() == 4 && !raw.starts_with('#') {
                    let (end, r) = rest
                        .trim()
                        .split_once(char::is_whitespace)
                        .ok_or("缺少材料")?;
                    (seed_number(&format!("{raw}{end}"))?, r)
                } else {
                    (seed_number(raw)?, rest)
                };
                let eligible = c
                    .items
                    .iter()
                    .filter(|x| available(x.id))
                    .map(|x| x.id)
                    .collect();
                let k = craft(seed, &ids(rest)?, &eligible)?;
                hits.push(k);
                format!(
                    "预计结果 · {}  /  原版常规角色，未计 Mod 与特殊禁用规则",
                    name(k)
                )
            }
        }
        9 => {
            if let Ok(k) = input.trim_start_matches('C').parse::<u32>() {
                let row = lab().weights.get(&k).ok_or("无此道具")?;
                hits.push(k);
                if row.is_empty() {
                    "原版 31 个常规池未列出这件道具，请查特殊获取方式".into()
                } else {
                    row.iter()
                        .map(|(n, w)| format!("{n} · {w}"))
                        .collect::<Vec<_>>()
                        .join("    ")
                }
            } else {
                hits = c
                    .items
                    .iter()
                    .filter(|x| available(x.id) && x.pools.iter().any(|p| p.contains(input)))
                    .map(|x| x.id)
                    .collect();
                if input.is_empty() || hits.is_empty() {
                    return Err("请输入有效道具池，如天使房".into());
                }
                format!(
                    "{} 件符合 · 初始权重不等于掉落概率\n{}",
                    hits.len(),
                    hits.iter().map(|&k| name(k)).collect::<Vec<_>>().join("、")
                )
            }
        }
        10 | 11 => {
            let v = ids(input)?;
            if v.iter().any(|&k| !c.items.iter().any(|x| x.id == k)) {
                return Err("输入包含未知的道具编号".into());
            }
            if i == 10 {
                let mut lines = vec![];
                for e in book().iter().filter(|e| e.category == "套装") {
                    let count = e.items.iter().filter(|k| v.contains(k)).count();
                    if count == 0 {
                        continue;
                    }
                    hits.extend(
                        e.items
                            .iter()
                            .copied()
                            .filter(|k| !v.contains(k) && available(*k)),
                    );
                    lines.push(format!(
                        "{} · 已有 {} 件 · {}",
                        e.name,
                        count,
                        if e.items.len() < 3 || e.name.contains("践踏") {
                            "额外条件见词条"
                        } else if count >= 3 {
                            "满足三件条件"
                        } else {
                            "还需补齐"
                        }
                    ));
                }
                if lines.is_empty() {
                    "选中道具未计入已收录的套装".into()
                } else {
                    lines.join("\n")
                }
            } else {
                let mut lines = vec![];
                for p in pairs() {
                    if !(v.contains(&p.a) || v.contains(&p.b))
                        || (v.len() > 1 && !(v.contains(&p.a) && v.contains(&p.b)))
                        || (s.is_some() && (!available(p.a) || !available(p.b)))
                    {
                        continue;
                    }
                    hits.extend([p.a, p.b]);
                    lines.push(format!(
                        "{} · {} + {}\n{}",
                        p.kind,
                        name(p.a),
                        name(p.b),
                        p.detail
                    ));
                }
                if lines.is_empty() {
                    "没有符合筛选的已收录互动，尚不能判断是否存在协同。".into()
                } else {
                    lines.join("\n\n")
                }
            }
        }
        _ => return Err("工具未注册".into()),
    };
    let mut seen = BTreeSet::new();
    hits.retain(|k| seen.insert(*k));
    Ok(CalculatorResult {
        text,
        related: hits,
    })
}
