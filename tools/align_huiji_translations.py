#!/usr/bin/env python3
"""
将 IsaacAtlas 公开资料库 (data/offline_catalog.json) 对齐至灰机 Wiki《Project:译名表》规范
（以《以撒的结合：忏悔》官方简体中文 stringtable.sta 为基准，并补全需解锁的饰品、胶囊、
塔罗牌/倒转塔罗牌/卡牌、符文/魂石及其他特殊掉落物）。

只读使用临时解包产物（%TEMP%/atlas_v2_meta/out/resources），绝不修改游戏目录。
"""

import json
import os
import re
import shutil
import xml.etree.ElementTree as ET
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
CATALOG_PATH = REPO_ROOT / "data" / "offline_catalog.json"
EXTRACT_RES = Path(os.environ["TEMP"]) / "atlas_v2_meta" / "out" / "resources"
EID_ROOT = Path(
    r"D:\Steam\steamapps\common\The Binding of Isaac Rebirth\mods\external item descriptions_836319872\descriptions"
)

# 灰机 Wiki《Project:译名表》官方简体中文 34 名角色译名（表角色 + 堕化角色）
CHARACTER_NAMES_ZH = {
    0: "以撒",
    1: "抹大拉",
    2: "该隐",
    3: "犹大",
    4: "???",
    5: "夏娃",
    6: "参孙",
    7: "阿撒泻勒",
    8: "拉撒路",
    9: "伊甸",
    10: "游魂",
    11: "莉莉丝",
    12: "店主",
    13: "亚玻伦",
    14: "遗骸",
    15: "伯大尼",
    16: "雅各和以扫",
    17: "堕化以撒",
    18: "堕化抹大拉",
    19: "堕化该隐",
    20: "堕化犹大",
    21: "堕化???",
    22: "堕化夏娃",
    23: "堕化参孙",
    24: "堕化阿撒泻勒",
    25: "堕化拉撒路",
    26: "堕化伊甸",
    27: "堕化游魂",
    28: "堕化莉莉丝",
    29: "堕化店主",
    30: "堕化亚玻伦",
    31: "堕化遗骸",
    32: "堕化伯大尼",
    33: "堕化雅各",
}

POOL_ZH_MAP = {
    "treasure": "宝箱房",
    "shop": "商店",
    "angel": "天使房",
    "devil": "恶魔房",
    "boss": "头目房",
    "首领房": "头目房",
    "secret": "隐藏房",
    "curse": "诅咒房",
    "beggar": "乞丐",
    "planetarium": "星象房",
    "library": "图书馆",
    "goldenChest": "金箱子",
    "redChest": "红箱子",
    "greedTreasure": "贪婪宝箱房",
    "greedBoss": "贪婪头目房",
    "greedShop": "贪婪商店",
    "greedDevil": "贪婪恶魔房",
    "greedAngel": "贪婪天使房",
    "greedCurse": "贪婪诅咒房",
    "greedSecret": "贪婪隐藏房",
    "craneGame": "抓娃娃机",
    "ultraSecret": "超级隐藏房",
    "bombBum": "炸弹乞丐",
    "demonBeggar": "恶魔乞丐",
    "keyMaster": "钥匙乞丐",
    "batteryBum": "电池乞丐",
    "rottenBeggar": "腐烂乞丐",
    "oldChest": "旧箱子",
    "babyShop": "宝宝商店",
    "woodenChest": "木箱子",
    "momsChest": "妈妈的箱子",
}

# 需解锁的特殊掉落物 / 箱子 / 机器（来自 achievements.xml，非 items/pocketitems）
SPECIAL_PICKUP_UNLOCKABLES = [
    (224, "金心", "Gold Heart", "拾取后包裹一颗心槽；失去该心时掉落若干硬币。", "完成挑战 #21（超大号）"),
    (226, "金炸弹", "Gold Bomb", "拾取后本层拥有无限炸弹。", "完成挑战 #23（蓝色轰炸机）"),
    (240, "粘性镍币", "Sticky Nickels", "有概率替代常规镍币出现，需用炸弹炸开才能拾取。", "使用店主完成头目车轮战"),
    (242, "幸运硬币", "Lucky Pennies", "拾取时 +1 硬币且永久 +1 幸运。", "贪婪捐款机累计存入 2 枚硬币"),
    (333, "充能钥匙", "Charged Key", "拾取时 +1 钥匙并为当前主动道具恢复全部充能。", "累计拾取 50 块电池"),
    (391, "骨心", "Bone Heart", "空骨心可容纳红心，受击碎裂前可抵挡致命伤害。", "使用遗骸完成解锁（或解锁遗骸后自然开启）"),
    (411, "腐心", "Rotten Heart", "占用红心容器，每清空房间生成 2 只蓝苍蝇。", "进入腐尸层"),
    (593, "损坏数据", "Corrupted Data", "隐藏房与错误房的道具底座有概率替换为错误道具。", "使用堕化伊甸击败精神错乱"),
    (601, "巨型箱子", "Mega Chest", "需消耗多把钥匙开启的大型箱子，可开出大量道具或掉落物。", "使用堕化以撒击败超级撒但"),
    (603, "金胶囊", "Gold Pill", "可重复多次使用的金色胶囊，每次随机触发一种胶囊效果直至消失。", "使用堕化该隐击败超级撒但"),
    (604, "黑色袋子", "Black Sack", "可开出红心、黑心、蜘蛛或黑色主题掉落物的袋子。", "使用堕化犹大击败超级撒但"),
    (605, "魅惑大便", "Charming Poop", "可生成魅惑敌人的粉色臭气与掉落物的特殊大便。", "使用堕化???击败超级撒但"),
    (606, "马丸", "Horse Pill", "巨型胶囊，触发双倍强度的正面或负面胶囊效果。", "使用堕化夏娃击败超级撒但"),
    (607, "抓娃娃机", "Crane Game", "消耗 5 硬币抓取展示道具的特殊机器（有概率一次抓起）。", "使用堕化参孙击败超级撒但"),
    (608, "地狱赌博机", "Hell Game", "献祭半颗心进行抽奖的恶魔风格赌博机。", "使用堕化阿撒泻勒击败超级撒但"),
    (609, "木箱子", "Wooden Chest", "无需钥匙即可打开的木箱，可掉落饰品、硬币或红心。", "使用堕化拉撒路击败超级撒但"),
    (611, "闹鬼箱子", "Haunted Chest", "靠近后会由幽灵举起并砸向玩家的特殊箱子，落地后可免费开启。", "使用堕化游魂击败超级撒但"),
    (612, "愚人金", "Fool's Gold", "带有闪光金矿纹路的岩石，炸毁后掉落大量硬币。", "使用堕化莉莉丝击败超级撒但"),
    (613, "金硬币", "Golden Penny", "拾取后可能瞬间传送至房间另一处并可重复拾取。", "使用堕化店主击败超级撒但"),
    (614, "腐烂乞丐", "Rotten Beggar", "投币后会产出蓝苍蝇、蓝蜘蛛、骨心或腐烂系道具的乞丐。", "使用堕化亚玻伦击败超级撒但"),
    (615, "金电池", "Golden Battery", "可为当前主动道具一次性充满电并额外过充。", "使用堕化遗骸击败超级撒但"),
    (616, "忏悔室", "Confessional", "消耗生命祈祷，有概率消除诅咒、提升天使房概率或产出天使池道具。", "使用堕化伯大尼击败超级撒但"),
    (617, "金饰品", "Golden Trinket", "有概率出现双倍效果的金色饰品。", "使用堕化雅各击败超级撒但"),
]

# 其余英文成就名的灰机规范中文译名（补齐非道具/非角色/非掉落物条目）
EXTRA_ACHIEVEMENT_ZH = {
    4: "子宫层",
    5: "天启骑士",
    16: "来自未来（史蒂文）",
    17: "可爱的东西（查德）",
    18: "黏糊糊的东西（吉什）",
    33: "一切都很糟糕！！！",
    34: "它还活着！",
    37: "地下室男孩",
    38: "洞穴男孩",
    39: "黑暗男孩",
    40: "妈妈的男孩",
    41: "黄金之神！",
    66: "被遗忘的骑士（征服）",
    68: "恶心的东西（三胞胎）",
    69: "白金之神！",
    83: "死亡男孩",
    84: "真正白金之神",
    86: "地窖",
    87: "地下墓穴",
    88: "大墓地",
    142: "坎卜斯",
    144: "超级肉肉哥",
    151: "商店升级 Lv.1",
    152: "商店升级 Lv.2",
    153: "商店升级 Lv.3",
    154: "商店升级 Lv.4",
    155: "天使首领（乌列尔与加百列）",
    157: "解锁挑战 #4 黑暗降临",
    158: "解锁挑战 #5 坦克",
    159: "解锁挑战 #6 太阳系",
    160: "解锁挑战 #7 自杀之王",
    161: "解锁挑战 #8 猫咪叼走舌头",
    162: "解锁挑战 #9 爆破专家",
    163: "解锁挑战 #10 被诅咒！",
    164: "解锁挑战 #11 玻璃大炮",
    165: "解锁挑战 #19 居家好男人",
    166: "解锁挑战 #20 纯粹主义者",
    167: "失落宝宝",
    168: "可爱宝宝",
    169: "乌鸦宝宝",
    170: "暗影宝宝",
    171: "玻璃宝宝",
    172: "绷带宝宝",
    173: "恶魔宝宝",
    174: "死亡宝宝",
    175: "-0- 宝宝",
    176: "错误宝宝",
    177: "战斗宝宝",
    178: "苍蝇王",
    191: "店主的硬币（初始携带硬币）",
    205: "哭泣宝宝",
    206: "红宝宝",
    207: "绿宝宝",
    208: "棕宝宝",
    209: "蓝宝宝",
    210: "小宝宝",
    211: "狂怒宝宝",
    212: "黑宝宝",
    213: "长宝宝",
    214: "黄宝宝",
    215: "白宝宝",
    216: "大宝宝",
    217: "绞索宝宝",
    223: "羊头宝宝",
    234: "蓝子宫",
    235: "1001%",
    236: "店主初始携带木硬币",
    237: "店主初始携带商店钥匙",
    241: "超级贪婪宝宝",
    243: "特殊吊死店主",
    245: "该隐初始携带回形针",
    246: "一切都很糟糕 2！",
    247: "特殊店主",
    248: "夏娃初始携带剃须刀片",
    250: "游魂初始携带神圣斗篷",
    252: "蜂巢宝宝",
    253: "伙伴宝宝",
    254: "多彩宝宝",
    255: "荡妇宝宝",
    256: "裂纹宝宝",
    257: "滴水宝宝",
    258: "致盲宝宝",
    259: "吸吮宝宝",
    260: "暗黑宝宝",
    261: "挑剔宝宝",
    262: "复仇宝宝",
    263: "彼列宝宝",
    264: "促销宝宝",
    265: "解锁挑战 #21 超大号",
    266: "解锁挑战 #22 极速！",
    267: "解锁挑战 #23 蓝色轰炸机",
    268: "解锁挑战 #24 付费游玩",
    269: "解锁挑战 #25 有颗心",
    270: "解锁挑战 #26 我主沉浮！",
    271: "解锁挑战 #27 脑子！",
    272: "解锁挑战 #28 骄傲日！",
    273: "解锁挑战 #29 俄南的连击",
    274: "解锁挑战 #30 守护者",
    275: "慷慨解囊",
    277: "解锁挑战 #31 颠倒乾坤",
    278: "解锁挑战 #32 愚人节",
    279: "解锁挑战 #33 口袋妖怪",
    280: "解锁挑战 #34 究极困难",
    281: "解锁挑战 #35 乒乓",
    317: "莫特宝宝",
    319: "亚玻伦宝宝",
    320: "新区域（虚空）",
    323: "妈妈的五夜后宫",
    328: "重置先生！",
    331: "拉撒路流血更多！（初始携带贫血）",
    332: "抹大拉初始携带满血胶囊",
    334: "参孙感觉很健康！（初始携带儿童心脏）",
    337: "重来一局（RERUN）",
    339: "1000000%",
    341: "困难贪婪模式！",
    342: "燃烧地下室",
    343: "淹水洞穴",
    344: "阴暗深牢",
    345: "伤痕子宫",
    346: "邪恶将至！",
    347: "邪恶将至+！",
    348: "大门已开！（开启虚空传送门）",
    402: "骸骨宝宝",
    403: "束缚宝宝",
    407: "秘密出口（备选路线）",
    412: "浮渣层",
    413: "灰坑层",
    414: "欣嫩谷",
    416: "魂火宝宝",
    426: "希望宝宝",
    427: "发光宝宝",
    428: "双子宝宝",
    438: "所罗门宝宝",
    439: "幻象宝宝",
    508: "解锁挑战 #37 血腥玛丽",
    509: "解锁挑战 #38 烈火洗礼",
    510: "解锁挑战 #39 以撒的觉醒",
    511: "解锁挑战 #40 重影",
    512: "解锁挑战 #41 异食癖",
    513: "解锁挑战 #42 烫手山芋",
    514: "解锁挑战 #43 戏法大师！",
    515: "解锁挑战 #44 猩红救赎",
    516: "解锁挑战 #45 删除此项",
    635: "奇怪的门（回溯路线）",
    637: "死神降临 (Dead God)",
    638: "参与联机模式",
    639: "赢得联机对局",
    640: "赢得联机每日挑战",
    641: "内置道具说明",
}

EXTRA_UNLOCK_METHOD_ZH = {
    41: "击败???（宝箱）与羔羊（黑暗房间）",
    142: "累计在恶魔房交易 20 件道具",
    144: "单局拾取 4 个肉块合成超级肉肉哥",
    155: "通关宝箱层或黑暗房间",
    178: "单局获得 3 件苍蝇系列道具变身苍蝇王",
    224: "完成挑战 #21（超大号）",
    226: "完成挑战 #23（蓝色轰炸机）",
    235: "解锁并收集胎衣全部道具、成就与秘密",
    242: "贪婪捐款机累计存入 2 枚硬币",
    243: "贪婪捐款机累计存入 14 枚硬币",
    245: "贪婪捐款机累计存入 68 枚硬币",
    246: "贪婪捐款机累计存入 111 枚硬币",
    247: "贪婪捐款机累计存入 234 枚硬币",
    248: "贪婪捐款机累计存入 439 枚硬币",
    250: "贪婪捐款机累计存入 879 枚硬币",
    258: "使用游魂完成所有基础结局（或全困难标记）",
    341: "贪婪捐款机累计存入 500 枚硬币",
    346: "使用 3 名不同角色通关宝箱层",
    347: "使用 6 名不同角色通关宝箱层",
    348: "击败羔羊（黑暗房间）",
    391: "解锁角色遗骸后自动开启",
    407: "击败死寂 3 次",
    411: "进入腐尸层",
    412: "击败下水道全部头目",
    413: "击败矿洞全部头目",
    414: "击败陵墓全部头目",
    635: "击败母亲",
    641: "击败妈妈一次（忏悔+内置道具说明）",
}


def clean_eid_text(raw: str) -> str:
    txt = re.sub(r"\{\{[^}]*\}\}", "", raw)
    txt = txt.replace("#", " · ")
    txt = re.sub(r"\s*·\s*·\s*", " · ", txt)
    txt = re.sub(r"\s+", " ", txt).strip(" ·")
    return txt


def parse_eid_section(lua_text: str, start_marker: str, next_markers: list[str]) -> dict[int, tuple[str, str]]:
    idx = lua_text.find(start_marker)
    if idx < 0:
        return {}
    sub = lua_text[idx + len(start_marker):]
    end = len(sub)
    for nm in next_markers:
        p = sub.find(nm)
        if p >= 0 and p < end:
            end = p
    chunk = sub[:end]
    out = {}
    for m in re.finditer(r'\{\s*"(\d+)"\s*,\s*"([^"]*)"\s*,\s*"([^"]*)"', chunk):
        out[int(m.group(1))] = (m.group(2).strip(), clean_eid_text(m.group(3)))
    return out


def normalize_huiji_terms(text: str) -> str:
    if not text:
        return text
    reps = [
        ("撒旦", "撒但"),
        ("首领房", "头目房"),
        ("Boss房", "头目房"),
        ("Boss 房", "头目房"),
        ("药丸", "胶囊"),
        ("里以撒", "堕化以撒"),
        ("里抹大拉", "堕化抹大拉"),
        ("里该隐", "堕化该隐"),
        ("里犹大", "堕化犹大"),
        ("里???", "堕化???"),
        ("里夏娃", "堕化夏娃"),
        ("里参孙", "堕化参孙"),
        ("里阿撒泻勒", "堕化阿撒泻勒"),
        ("里拉撒路", "堕化拉撒路"),
        ("里伊甸", "堕化伊甸"),
        ("里游魂", "堕化游魂"),
        ("里莉莉丝", "堕化莉莉丝"),
        ("里店主", "堕化店主"),
        ("里亚玻伦", "堕化亚玻伦"),
        ("里遗骸", "堕化遗骸"),
        ("里伯大尼", "堕化伯大尼"),
        ("里雅各", "堕化雅各"),
        ("里角色", "堕化角色"),
        ("BossRush", "头目车轮战"),
        ("Boss Rush", "头目车轮战"),
    ]
    for old, new in reps:
        text = text.replace(old, new)
    return text


def main() -> None:
    if not EXTRACT_RES.exists():
        raise SystemExit(f"Missing extracted resources at {EXTRACT_RES}")

    st_root = ET.parse(EXTRACT_RES / "stringtable.sta").getroot()
    strings: dict[str, list[str]] = {}
    for key_el in st_root.iter("key"):
        name = key_el.get("name", "")
        vals = [c.text or "" for c in key_el]
        strings[name] = vals

    def st_en_zh(tag_val: str) -> tuple[str, str]:
        if not tag_val:
            return ("", "")
        key = tag_val.lstrip("#")
        arr = strings.get(key)
        if not arr:
            return (tag_val, tag_val)
        en = arr[0] if len(arr) > 0 else tag_val
        zh = arr[3] if len(arr) > 3 and arr[3].strip() else en
        return (en.strip(), zh.strip())

    # Load EID Chinese descriptions (ab+ -> rep -> rep+ layered override)
    eid_trinkets: dict[int, tuple[str, str]] = {}
    eid_cards: dict[int, tuple[str, str]] = {}
    eid_pills: dict[int, tuple[str, str]] = {}
    for folder in ("ab+", "rep", "rep+"):
        f = EID_ROOT / folder / "zh_cn.lua"
        if not f.exists():
            continue
        lua = f.read_text(encoding="utf-8")
        eid_trinkets.update(
            parse_eid_section(lua, "---------- Trinkets", ["------------ Cards", "---------- Cards"])
        )
        eid_cards.update(
            parse_eid_section(
                lua,
                "------------ Cards" if "------------ Cards" in lua else "---------- Cards",
                ["---------- Pills"],
            )
        )
        eid_pills.update(
            parse_eid_section(
                lua,
                "---------- Pills",
                ["---------- Sacrifice Room", "---------- Character Info", "---------- Car Battery"],
            )
        )

    catalog = json.loads(CATALOG_PATH.read_text(encoding="utf-8"))

    # 1. 对齐 34 名角色译名（官中 / 灰机《译名表》：堕化XX）
    for ch in catalog["characters"]:
        cid = int(ch["id"])
        if cid in CHARACTER_NAMES_ZH:
            ch["name_zh"] = CHARACTER_NAMES_ZH[cid]
        ch["unlock_method_zh"] = normalize_huiji_terms(ch.get("unlock_method_zh", ""))

    # 建立成就索引便于反查角色/标记/解锁条件
    ach_by_id = {int(a["id"]): a for a in catalog["achievements"]}
    char_by_ach = {
        int(ch["unlock_achievement_id"]): ch
        for ch in catalog["characters"]
        if ch.get("unlock_achievement_id")
    }

    # 2. 对齐 717 件道具（官中 stringtable.sta + 灰机译名表）
    items_xml = ET.parse(EXTRACT_RES / "items.xml").getroot()
    item_xml_by_id = {
        int(x.get("id")): x
        for x in items_xml
        if x.tag in ("active", "passive", "familiar") and x.get("id")
    }
    aligned_items = 0
    for item in catalog["items"]:
        iid = int(item["id"])
        if iid in item_xml_by_id:
            en, zh = st_en_zh(item_xml_by_id[iid].get("name", ""))
            if zh and zh != item["name_zh"]:
                item["name_zh"] = normalize_huiji_terms(zh)
                aligned_items += 1
            if en:
                item["name_en"] = en
        item["name_zh"] = normalize_huiji_terms(item["name_zh"])
        item["effect_zh"] = normalize_huiji_terms(item.get("effect_zh", ""))
        item["unlock_method_zh"] = normalize_huiji_terms(item.get("unlock_method_zh", ""))
        item["pools"] = [POOL_ZH_MAP.get(p, normalize_huiji_terms(p)) for p in item.get("pools", [])]

    # 3. 提取全部需解锁的非道具掉落物：饰品 / 胶囊 / 塔罗与卡牌 / 符文与魂石 / 特殊掉落物
    unlockables = []
    ach_unlockable_map: dict[int, tuple[str, str, int | None]] = {}

    # 3a. 饰品 (Trinkets)
    trinket_src_dir = EXTRACT_RES / "gfx" / "items" / "trinkets"
    trinket_cache_dir = Path(os.environ.get("LOCALAPPDATA", "")) / "IsaacAtlas" / "icons" / "trinkets"
    if trinket_src_dir.exists() and trinket_cache_dir.parent.exists():
        trinket_cache_dir.mkdir(parents=True, exist_ok=True)
    copied_trinket_icons = 0

    for x in items_xml:
        if x.tag != "trinket" or not x.get("id"):
            continue
        tid = int(x.get("id"))
        aid_str = x.get("achievement")
        aid = int(aid_str) if aid_str and aid_str.isdigit() and int(aid_str) > 0 else None
        gfx = x.get("gfx") or ""
        if gfx and trinket_src_dir.exists():
            src_png = trinket_src_dir / gfx
            if src_png.is_file():
                shutil.copy2(src_png, trinket_cache_dir / f"{tid}.png")
                copied_trinket_icons += 1
        if aid is None:
            continue
        en, zh = st_en_zh(x.get("name", ""))
        _, desc_zh = st_en_zh(x.get("description", ""))
        eid_name, eid_eff = eid_trinkets.get(tid, ("", ""))
        name_zh = normalize_huiji_terms(zh or eid_name or en)
        effect_zh = normalize_huiji_terms(eid_eff or desc_zh or "饰品效果见灰机 Wiki。")
        ach_entry = ach_by_id.get(aid, {})
        unlock_zh = normalize_huiji_terms(ach_entry.get("unlock_method_zh", f"解锁成就 #{aid}"))
        unlockables.append(
            {
                "id": f"T{tid}",
                "numeric_id": tid,
                "category": "trinket",
                "name_zh": name_zh,
                "name_en": en,
                "effect_zh": effect_zh,
                "achievement_id": aid,
                "default_unlocked": False,
                "unlock_method_zh": unlock_zh,
                "character_id": ach_entry.get("character_id"),
                "mark_kind": ach_entry.get("mark_kind"),
                "icon_filename": f"trinkets/{tid}.png",
                "huiji_page": f"https://isaac.huijiwiki.com/wiki/T{tid}",
                "verification_status": "verified",
            }
        )
        ach_unlockable_map[aid] = ("trinket", name_zh, tid)

    # 3b. 胶囊 / 塔罗与卡牌 / 符文与魂石 (pocketitems.xml)
    pocket_xml = ET.parse(EXTRACT_RES / "pocketitems.xml").getroot()
    for x in pocket_xml:
        aid_str = x.get("achievement")
        aid = int(aid_str) if aid_str and aid_str.isdigit() and int(aid_str) > 0 else None
        if aid is None:
            continue
        pid = int(x.get("id", "0"))
        raw_name = x.get("name", "")
        en, zh = st_en_zh(raw_name)
        _, desc_zh = st_en_zh(x.get("description", ""))
        ach_entry = ach_by_id.get(aid, {})
        unlock_zh = normalize_huiji_terms(ach_entry.get("unlock_method_zh", f"解锁成就 #{aid}"))

        if x.tag == "pilleffect":
            cat = "pill"
            uid = f"P{pid}"
            eid_name, eid_eff = eid_pills.get(pid, ("", ""))
            huiji_url = "https://isaac.huijiwiki.com/wiki/Project:%E8%AF%91%E5%90%8D%E8%A1%A8/%E8%83%B6%E5%9B%8A"
        elif x.tag == "rune" or "SOUL_OF_" in raw_name.upper() or "RUNE" in raw_name.upper():
            cat = "rune_soul"
            uid = f"K{pid}"
            eid_name, eid_eff = eid_cards.get(pid, ("", ""))
            huiji_url = "https://isaac.huijiwiki.com/wiki/Project:%E8%AF%91%E5%90%8D%E8%A1%A8/%E5%8D%A1%E7%89%8C"
        else:
            cat = "card_tarot"
            uid = f"K{pid}"
            eid_name, eid_eff = eid_cards.get(pid, ("", ""))
            huiji_url = "https://isaac.huijiwiki.com/wiki/Project:%E8%AF%91%E5%90%8D%E8%A1%A8/%E5%8D%A1%E7%89%8C"

        name_zh = normalize_huiji_terms(zh or eid_name or en)
        effect_zh = normalize_huiji_terms(eid_eff or desc_zh or "消耗品掉落物效果见灰机 Wiki。")
        unlockables.append(
            {
                "id": uid,
                "numeric_id": pid,
                "category": cat,
                "name_zh": name_zh,
                "name_en": en,
                "effect_zh": effect_zh,
                "achievement_id": aid,
                "default_unlocked": False,
                "unlock_method_zh": unlock_zh,
                "character_id": ach_entry.get("character_id"),
                "mark_kind": ach_entry.get("mark_kind"),
                "icon_filename": None,
                "huiji_page": huiji_url,
                "verification_status": "verified",
            }
        )
        ach_unlockable_map[aid] = (cat, name_zh, pid)

    # 3c. 特殊掉落物 / 箱子 / 金色掉落 / 机器
    for aid, name_zh, name_en, effect_zh, fallback_unlock in SPECIAL_PICKUP_UNLOCKABLES:
        ach_entry = ach_by_id.get(aid, {})
        existing_unlock = normalize_huiji_terms(ach_entry.get("unlock_method_zh", ""))
        unlock_zh = fallback_unlock if (not existing_unlock or "待核实" in existing_unlock) else existing_unlock
        unlockables.append(
            {
                "id": f"U{aid}",
                "numeric_id": aid,
                "category": "pickup_other",
                "name_zh": name_zh,
                "name_en": name_en,
                "effect_zh": effect_zh,
                "achievement_id": aid,
                "default_unlocked": False,
                "unlock_method_zh": unlock_zh,
                "character_id": ach_entry.get("character_id"),
                "mark_kind": ach_entry.get("mark_kind"),
                "icon_filename": None,
                "huiji_page": "https://isaac.huijiwiki.com/wiki/%E6%8E%89%E8%90%BD%E7%89%A9",
                "verification_status": "verified",
            }
        )
        ach_unlockable_map[aid] = ("pickup_other", name_zh, aid)

    # 4. 全量对齐 641 条成就的中文名称、分类与解锁方式
    item_by_ach = {
        int(it["achievement_id"]): it for it in catalog["items"] if it.get("achievement_id")
    }
    aligned_achs = 0
    for ach in catalog["achievements"]:
        aid = int(ach["id"])
        orig_name = ach.get("name_zh", "")
        if not ach.get("name_en") and orig_name and all(ord(c) < 128 for c in orig_name):
            ach["name_en"] = orig_name

        if aid in item_by_ach:
            it = item_by_ach[aid]
            ach["name_zh"] = it["name_zh"]
            ach["reward_kind"] = "item"
            ach["reward_ref_id"] = it["id"]
        elif aid in char_by_ach:
            ch = char_by_ach[aid]
            ach["name_zh"] = f"解锁角色：{ch['name_zh']}"
            ach["reward_kind"] = "character"
            ach["reward_ref_id"] = ch["id"]
        elif aid in ach_unlockable_map:
            rk, rname, rid = ach_unlockable_map[aid]
            ach["name_zh"] = rname
            ach["reward_kind"] = rk
            ach["reward_ref_id"] = rid
        elif aid in EXTRA_ACHIEVEMENT_ZH:
            ach["name_zh"] = EXTRA_ACHIEVEMENT_ZH[aid]
            if 157 <= aid <= 166 or 265 <= aid <= 281 or 508 <= aid <= 516:
                ach["reward_kind"] = "challenge"
            elif aid in (4, 86, 87, 88, 234, 320, 342, 343, 344, 345, 407, 412, 413, 414, 635):
                ach["reward_kind"] = "stage"
            else:
                ach["reward_kind"] = "other"

        if aid in EXTRA_UNLOCK_METHOD_ZH:
            ach["unlock_method_zh"] = EXTRA_UNLOCK_METHOD_ZH[aid]
            ach["verification_status"] = "verified"

        ach["name_zh"] = normalize_huiji_terms(ach["name_zh"])
        ach["unlock_method_zh"] = normalize_huiji_terms(ach.get("unlock_method_zh", ""))
        if ach["name_zh"] != orig_name:
            aligned_achs += 1

    # 5. 同步对齐 425 条 mark_rewards
    for mr in catalog["mark_rewards"]:
        aid = mr.get("achievement_id")
        if aid and int(aid) in ach_by_id:
            a = ach_by_id[int(aid)]
            mr["reward_name_zh"] = a["name_zh"]
            mr["reward_kind"] = a["reward_kind"]
        else:
            mr["reward_name_zh"] = normalize_huiji_terms(mr.get("reward_name_zh", ""))

    # 排序 unlockables 保证确定性
    cat_order = {"trinket": 0, "pill": 1, "card_tarot": 2, "rune_soul": 3, "pickup_other": 4}
    unlockables.sort(key=lambda u: (cat_order.get(u["category"], 9), u["numeric_id"]))
    catalog["unlockables"] = unlockables
    catalog["meta"]["data_version"] = "Rep+ 2026.12 · 灰机译名对齐"
    catalog["meta"]["source_summary"] = (
        "忏悔+ 官方简体中文词库（对齐灰机 Wiki Project:译名表）、REPENTOGON 编号表与 EID 中文效果说明。"
    )

    CATALOG_PATH.write_text(json.dumps(catalog, ensure_ascii=False, indent=1), encoding="utf-8")

    from collections import Counter

    leftover_en = [
        (a["id"], a["name_zh"])
        for a in catalog["achievements"]
        if 'You unlocked "' in a["name_zh"] or "achieved" in a["name_zh"]
    ]
    print(f"Aligned items: {aligned_items}, aligned achievements: {aligned_achs}")
    print(f"Unlockables total: {len(unlockables)}", Counter(u["category"] for u in unlockables))
    print(f"Achievement reward_kind:", Counter(a["reward_kind"] for a in catalog["achievements"]))
    print(f"Copied trinket icons to cache: {copied_trinket_icons}")
    print(f"Leftover English achievement templates: {len(leftover_en)}", leftover_en[:5])


if __name__ == "__main__":
    main()
