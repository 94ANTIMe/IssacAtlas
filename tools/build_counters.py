#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""从本地 REPENTOGON events.html / achievements.html / offline_catalog.json
生成《以撒的结合：忏悔+》事件计数器清单 counters.json。

仅使用 Python 标准库，不访问网络，不读取项目目录以外的文件。

生成规则：
1. 0..521 的 symbol 严格取自 events.html（id=20 有两个别名，取最先出现的
   DONATE_MACHINE_COUNTER，别名 DONATION_MACHINE_COUNTER 在自校验中确认）；
   id=522 在 events.html 中没有编号证据，保留占位 UNKNOWN_EVENT_522 且只读。
2. 联机 / 未知 / 位字段 / 特殊状态 / 双捐款机（商店+贪婪，含按角色捐款）/
   连胜 / 每日连胜 / 伊甸代币 / 哨兵值 一律只读。
3. 角色通关标记（PROGRESSION_*）使用“中文角色 · 中文目标”命名，只读；
   其 achievement 仅按 offline_catalog.json 的 mark_rewards 明确映射
   （堕化角色的妈妈的心脏标记在 mark_rewards 中没有条目，因此为 null）。
4. 只有普通、含义明确的累计计数 editable=true。成就关联只采用
   offline_catalog.json 中 unlock_method_zh 明确写出累计门槛的条目，
   并用 evidence 关键字逐条回查原文，禁止猜测。同一计数器有多个明确
   里程碑时，achievement/goal 记录累计门槛最高的最终里程碑。
5. 每次运行均执行完整自校验，任何一项失败都以非零退出码结束且不写文件。
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from collections import Counter, defaultdict
from html.parser import HTMLParser
from pathlib import Path
from typing import Any, Dict, Iterable, List, Optional, Sequence, Tuple


ROOT = Path(__file__).resolve().parents[1]
BASE_DIR = ROOT / "data"
EVENTS_FILE = ROOT / "sources/events.html"
ACHIEVEMENTS_FILE = ROOT / "sources/achievements.html"
CATALOG_FILE = BASE_DIR / "offline_catalog.json"
OUTPUT_FILE = BASE_DIR / "counters.json"

EXPECTED_COUNTER_COUNT = 523
EXPECTED_ID_MAX = 522
MISSING_COUNTER_ID = 522
MISSING_COUNTER_SYMBOL = "UNKNOWN_EVENT_522"


# ---------------------------------------------------------------------------
# HTML / JSON 解析
# ---------------------------------------------------------------------------
class _EnumTableParser(HTMLParser):
    """提取页面表格中的 tr/td 文本。"""

    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.rows: List[List[str]] = []
        self._row: Optional[List[str]] = None
        self._cell_parts: Optional[List[str]] = None

    def handle_starttag(self, tag: str, attrs: Any) -> None:
        tag = tag.lower()
        if tag == "tr":
            self._row = []
        elif tag in ("td", "th") and self._row is not None:
            self._cell_parts = []

    def handle_data(self, data: str) -> None:
        if self._cell_parts is not None:
            self._cell_parts.append(data)

    def handle_endtag(self, tag: str) -> None:
        tag = tag.lower()
        if tag in ("td", "th") and self._row is not None and self._cell_parts is not None:
            self._row.append(" ".join("".join(self._cell_parts).split()))
            self._cell_parts = None
        elif tag == "tr" and self._row is not None:
            if self._row:
                self.rows.append(self._row)
            self._row = None


def parse_enum_html(path: Path) -> List[Dict[str, Any]]:
    parser = _EnumTableParser()
    parser.feed(path.read_text(encoding="utf-8"))
    parser.close()
    result: List[Dict[str, Any]] = []
    for row in parser.rows:
        if len(row) < 2 or not row[0].isdigit():
            continue
        result.append(
            {
                "value": int(row[0]),
                "symbol": row[1],
                "comment": row[2] if len(row) > 2 else "",
            }
        )
    return result


# ---------------------------------------------------------------------------
# 角色与通关标记
# ---------------------------------------------------------------------------
# events.html 中后缀 -> offline_catalog.json 的 character id
CHAR_SUFFIXES: Sequence[Tuple[str, int]] = (
    ("T_JACOB_AND_ESAU", 33),
    ("T_THE_FORGOTTEN", 31),
    ("T_MAGDALENE", 18),
    ("T_APOLLYON", 30),
    ("T_LAZARUS", 25),
    ("T_BETHANY", 32),
    ("T_BLUE_BABY", 21),
    ("T_SAMSON", 23),
    ("T_ISAAC", 17),
    ("T_AZAZEL", 24),
    ("T_THE_LOST", 27),
    ("T_KEEPER", 29),
    ("T_LILITH", 28),
    ("T_JUDAS", 20),
    ("T_CAIN", 19),
    ("T_EDEN", 26),
    ("T_EVE", 22),
    ("JACOB_AND_ESAU", 16),
    ("FORGOTTEN", 14),  # 212 GREED_MODE_COINS_DONATED_WITH_FORGOTTEN
    ("THE_FORGOTTEN", 14),
    ("BLUE_BABY", 4),
    ("THE_LOST", 10),
    ("MAGDALENE", 1),
    ("APOLLYON", 13),
    ("BETHANY", 15),
    ("LAZARUS", 8),
    ("SAMSON", 6),
    ("ISAAC", 0),
    ("AZAZEL", 7),
    ("KEEPER", 12),
    ("LILITH", 11),
    ("JUDAS", 3),
    ("BLUE", 4),  # 163 GREED_MODE_COINS_DONATED_WITH_BLUE
    ("CAIN", 2),
    ("EDEN", 9),
    ("EVE", 5),
)
CHAR_SUFFIX_MAP = dict(CHAR_SUFFIXES)

# 前缀 -> (offline mark_kind, 中文目标)
PROGRESSION_TARGETS: Sequence[Tuple[str, str, str]] = (
    ("PROGRESSION_KILL_MOMS_HEART_WITH_", "moms_heart", "妈妈的心脏"),
    ("PROGRESSION_KILL_ISAAC_WITH_", "isaac", "以撒（教堂）"),
    ("PROGRESSION_KILL_SATAN_WITH_", "satan", "撒但（阴间）"),
    ("PROGRESSION_BOSSRUSH_CLEARED_WITH_", "boss_rush", "头目车轮战"),
    ("PROGRESSION_KILL_BLUE_BABY_WITH_", "blue_baby", "???（宝箱）"),
    ("PROGRESSION_KILL_THE_LAMB_WITH_", "lamb", "羔羊（黑暗房间）"),
    ("PROGRESSION_KILL_MEGA_SATAN_WITH_", "mega_satan", "超级撒但"),
    ("PROGRESSION_GREED_MODE_CLEARED_WITH_", "greedier", "贪婪/困难贪婪"),
    ("PROGRESSION_KILL_HUSH_WITH_", "hush", "死寂"),
    ("PROGRESSION_KILL_DELIRIUM_WITH_", "delirium", "精神错乱"),
    ("PROGRESSION_KILL_MOTHER_WITH_", "mother", "母亲"),
    ("PROGRESSION_KILL_BEAST_WITH_", "beast", "祸兽"),
)
GREED_DONATION_PREFIX = "GREED_MODE_COINS_DONATED_WITH_"

ALLOWED_GROUPS = {
    "未使用",
    "未知事件",
    "首领击杀",
    "敌人击杀",
    "敌人互动",
    "可破坏物",
    "道具与消耗品",
    "房间与商店",
    "天使与恶魔交易",
    "战斗统计",
    "通关统计",
    "角色通关标记",
    "捐款机",
    "伊甸",
    "连胜记录",
    "每日挑战",
    "特殊状态",
    "系统",
    "联机",
    "联机罪孽",
}


# ---------------------------------------------------------------------------
# 普通计数器规则（非 PROGRESSION_* / 非按角色贪婪捐款）
# evidence: 成就 unlock_method_zh 中必须出现的原文片段（回查用）
# ---------------------------------------------------------------------------
ExplicitRule = Dict[str, Any]


def _rule(
    name: str,
    group: str,
    editable: bool,
    achievement: Optional[int] = None,
    goal: Optional[int] = None,
    evidence: Sequence[str] = (),
) -> ExplicitRule:
    return {
        "name": name,
        "group": group,
        "editable": editable,
        "achievement": achievement,
        "goal": goal,
        "evidence": tuple(evidence),
    }


EXPLICIT_RULES: Dict[int, ExplicitRule] = {
    0: _rule("未使用（NULL）", "未使用", False),
    1: _rule("妈妈的心脏击杀数", "首领击杀", True, 345, 30, ["击败妈妈的心", "30"]),
    2: _rule("摧毁岩石数", "可破坏物", True, 350, 500, ["摧毁500块岩石"]),
    3: _rule("摧毁标记岩石数", "可破坏物", True, 12, 100, ["摧毁100块标记石头"]),
    4: _rule("摧毁超级特殊岩石数", "可破坏物", True),
    5: _rule("摧毁大便数", "可破坏物", True, 145, 100, ["destroy 100 poops"]),
    6: _rule("服用药丸数", "道具与消耗品", True),
    7: _rule("使用XIII-死神牌次数", "道具与消耗品", True, 36, 4, ["使用4次死亡牌"]),
    8: _rule("未知事件 8", "未知事件", False),
    9: _rule("进入游戏厅次数", "房间与商店", True, 26, 10, ["进入10次游戏厅"]),
    10: _rule("死亡次数", "战斗统计", True, 30, 100, ["累计死亡 100 次"]),
    11: _rule("以撒（教堂首领）击杀数", "首领击杀", True, 68, 10, ["击败以撒（教堂）10 次"]),
    12: _rule("击杀店主数", "房间与商店", True, 61, 20, ["炸毁 20 个店主尸体"]),
    13: _rule("撒但击杀数", "首领击杀", True, 78, 5, ["击败撒但（阴间）5 次"]),
    14: _rule("游玩猜壳游戏次数", "房间与商店", True, 64, 100, ["游玩猜壳游戏 100 次"]),
    15: _rule("天使房交易次数", "天使与恶魔交易", True, 380, 25, ["累计在天使房中拾取25件道具"]),
    16: _rule("恶魔房交易次数", "天使与恶魔交易", True, 383, 50, ["完成50次恶魔交易"]),
    17: _rule("使用献血机次数", "房间与商店", True, 147, 30, ["使用献血机30次"]),
    18: _rule("炸毁老虎机次数", "房间与商店", True, 148, 30, ["累计炸毁 30 台街机"]),
    19: _rule("未知事件 19", "未知事件", False),
    20: _rule("商店捐款机累计硬币", "捐款机", False, 138, 999, ["普通商店捐款机存到999"]),
    21: _rule("伊甸代币", "伊甸", False),
    22: _rule("当前胜场连胜", "连胜记录", False),
    23: _rule("最高胜场连胜", "连胜记录", False),
    24: _rule("???（蓝宝宝）击杀数", "首领击杀", True),
    25: _rule("羔羊击杀数", "首领击杀", True),
    26: _rule("超级撒但击杀数", "首领击杀", True),
    111: _rule("头目车轮战通关次数", "通关统计", True),
    112: _rule("未知事件 112（疑似 Dead God 标记）", "未知事件", False),
    113: _rule("当前连败计数", "连胜记录", False),
    114: _rule("下一局伊甸的祝福数量", "伊甸", False),
    115: _rule("贪婪捐款机累计硬币", "捐款机", False, 251, 1000, ["贪婪捐款机累计存入1000枚硬币"]),
    158: _rule("死寂击杀数", "首领击杀", True, 407, 3, ["击败死寂 3 次"]),
    187: _rule("精神错乱击杀数", "首领击杀", True),
    188: _rule("上一局获胜角色位掩码（含合作）", "特殊状态", False),
    189: _rule("未知事件 189（大整数计数器）", "未知事件", False),
    190: _rule("每日挑战游玩次数", "每日挑战", True, 325, 31, ["参加 31 次每日挑战"]),
    191: _rule("每日挑战进行中标志", "每日挑战", False),
    192: _rule("每日挑战当前连胜", "每日挑战", False),
    193: _rule("每日挑战获胜次数", "每日挑战", True, 354, 7, ["累计赢得7次每日挑战"]),
    194: _rule("摧毁彩虹大便数", "可破坏物", True, 353, 5, ["摧毁5个彩虹大便"]),
    195: _rule("拾取电池总数", "道具与消耗品", True, 358, 20, ["小电池"]),
    196: _rule("使用卡牌总数", "道具与消耗品", True, 362, 20, ["卡牌或符文"]),
    197: _rule("购买商店道具总数", "房间与商店", True),
    198: _rule("用钥匙打开宝箱数", "房间与商店", True),
    199: _rule("打开隐藏房墙壁数", "房间与商店", True, 375, 50, ["隐藏房墙壁"]),
    200: _rule("获得凝血块次数", "道具与消耗品", True, 377, 10, ["累计获得凝血块10次"]),
    201: _rule("获得橡胶胶水次数", "道具与消耗品", True),
    202: _rule("使用床睡觉次数", "房间与商店", True, 385, 10, ["累计在床上睡觉10次"]),
    491: _rule("母亲击杀数", "首领击杀", True),
    492: _rule("祸兽击杀数", "首领击杀", True),
    493: _rule("甜甜糖梅击杀数", "首领击杀", True, 409, 10, ["击败甜甜糖梅10次"]),
    494: _rule("电池乞丐击杀数", "敌人击杀", True, 545, 10, ["电池乞丐"]),
    495: _rule("电池乞丐给予道具次数", "敌人互动", True, 523, 5, ["电池乞丐"]),
    496: _rule("未知事件 496", "未知事件", False),
    497: _rule("联机当前连胜", "联机", False),
    498: _rule("联机最高连胜", "联机", False),
    499: _rule("未知事件 499", "未知事件", False),
    500: _rule("联机罪孽 · 永恒", "联机罪孽", False),
    501: _rule("联机罪孽 · 无情", "联机罪孽", False),
    502: _rule("联机罪孽 · 嫉妒", "联机罪孽", False),
    503: _rule("联机罪孽 · 盛装", "联机罪孽", False),
    504: _rule("联机罪孽 · 傲慢", "联机罪孽", False),
    505: _rule("联机罪孽 · 救世主", "联机罪孽", False),
    506: _rule("联机罪孽 · 暴怒", "联机罪孽", False),
    507: _rule("联机罪孽 · 大老板", "联机罪孽", False),
    508: _rule("联机罪孽 · 探索者", "联机罪孽", False),
    509: _rule("联机罪孽 · 表情丰富", "联机罪孽", False),
    510: _rule("联机罪孽 · 暴食", "联机罪孽", False),
    511: _rule("联机罪孽 · 鲁莽", "联机罪孽", False),
    512: _rule("联机罪孽 · 逃脱大师", "联机罪孽", False),
    513: _rule("联机罪孽 · 赌徒", "联机罪孽", False),
    514: _rule("联机罪孽 · 贪婪", "联机罪孽", False),
    515: _rule("联机罪孽 · 神秘主义者", "联机罪孽", False),
    516: _rule("联机罪孽 · 药丸狂", "联机罪孽", False),
    517: _rule("联机罪孽 · 挥金如土", "联机罪孽", False),
    518: _rule("联机罪孽 · 清洁工", "联机罪孽", False),
    519: _rule("联机罪孽 · 色欲", "联机罪孽", False),
    520: _rule("联机罪孽 · 懒惰", "联机罪孽", False),
    521: _rule("事件计数器总数（哨兵）", "系统", False),
    522: _rule("未记录事件 522（无编号证据）", "未知事件", False),
}


# ---------------------------------------------------------------------------
# 校验辅助
# ---------------------------------------------------------------------------
class ValidationError(RuntimeError):
    pass


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValidationError(message)


def _parse_char_token(rest: str) -> int:
    require(rest in CHAR_SUFFIX_MAP, f"无法识别的角色后缀: {rest!r}")
    return CHAR_SUFFIX_MAP[rest]


def load_sources() -> Dict[str, Any]:
    for path in (EVENTS_FILE, ACHIEVEMENTS_FILE, CATALOG_FILE):
        require(path.is_file(), f"缺少输入文件: {path.name}")

    event_rows = parse_enum_html(EVENTS_FILE)
    achievement_rows = parse_enum_html(ACHIEVEMENTS_FILE)
    catalog = json.loads(CATALOG_FILE.read_text(encoding="utf-8"))

    require(isinstance(catalog, dict), "offline_catalog.json 顶层不是对象")
    for key in ("meta", "items", "achievements", "characters", "mark_rewards", "unlockables"):
        require(key in catalog, f"offline_catalog.json 缺少字段: {key}")

    # --- events.html ---
    require(len(event_rows) == 523, f"events.html 行数异常: {len(event_rows)}")
    event_values = [row["value"] for row in event_rows]
    require(min(event_values) == 0 and max(event_values) == 521, "events.html 编号范围异常")
    value_counts = Counter(event_values)
    require(set(value_counts) == set(range(0, 522)), "events.html 0..521 存在缺号")
    duplicate_values = sorted(v for v, c in value_counts.items() if c > 1)
    require(duplicate_values == [20], f"events.html 重复编号异常: {duplicate_values}")
    aliases_20 = [row["symbol"] for row in event_rows if row["value"] == 20]
    require(
        aliases_20 == ["DONATE_MACHINE_COUNTER", "DONATION_MACHINE_COUNTER"],
        f"id=20 别名异常: {aliases_20}",
    )
    require(all(row["symbol"] for row in event_rows), "events.html 存在空枚举名")

    events_by_value: Dict[int, List[Dict[str, Any]]] = defaultdict(list)
    for row in event_rows:
        events_by_value[row["value"]].append(row)

    # --- achievements.html ---
    require(len(achievement_rows) == 812, f"achievements.html 行数异常: {len(achievement_rows)}")
    ach_values = sorted({row["value"] for row in achievement_rows})
    require(ach_values == list(range(1, 641)), "achievements.html 未完整覆盖 1..640")
    require(all(row["symbol"] for row in achievement_rows), "achievements.html 存在空枚举名")
    achievement_symbols: Dict[int, List[str]] = defaultdict(list)
    for row in achievement_rows:
        achievement_symbols[row["value"]].append(row["symbol"])

    # --- offline_catalog.json ---
    catalog_achievements = catalog["achievements"]
    catalog_characters = catalog["characters"]
    mark_rewards = catalog["mark_rewards"]
    require(len(catalog_achievements) == 641, "offline_catalog 成就数不是 641")
    require(
        sorted(a["id"] for a in catalog_achievements) == list(range(1, 642)),
        "offline_catalog 成就编号不是 1..641",
    )
    require(len(catalog_characters) == 34, "offline_catalog 角色数不是 34")
    require(
        sorted(c["id"] for c in catalog_characters) == list(range(34)),
        "offline_catalog 角色编号不是 0..33",
    )
    require(len(mark_rewards) == 425, "offline_catalog mark_rewards 数量异常")
    require(
        all(m.get("verification_status") == "verified" for m in mark_rewards),
        "mark_rewards 存在未验证条目",
    )

    ach_by_id = {a["id"]: a for a in catalog_achievements}
    char_by_id = {c["id"]: c for c in catalog_characters}
    require(
        all(a.get("name_zh") and a.get("unlock_method_zh") for a in catalog_achievements),
        "offline_catalog 成就有空名称/解锁条件",
    )
    require(all(c.get("name_zh") for c in catalog_characters), "offline_catalog 角色有空名称")

    return {
        "event_rows": event_rows,
        "events_by_value": events_by_value,
        "ach_values": ach_values,
        "achievement_symbols": achievement_symbols,
        "catalog": catalog,
        "ach_by_id": ach_by_id,
        "char_by_id": char_by_id,
        "mark_rewards": mark_rewards,
    }


def build_mark_achievement_index(src: Dict[str, Any]) -> Dict[Tuple[int, str], int]:
    """建立 (character_id, mark_kind) -> achievement_id 的明确映射。"""
    ach_by_id = src["ach_by_id"]
    grouped: Dict[Tuple[int, str], List[Dict[str, Any]]] = defaultdict(list)
    for item in src["mark_rewards"]:
        grouped[(item["character_id"], item["mark_kind"])].append(item)

    index: Dict[Tuple[int, str], int] = {}
    for (cid, mark_kind), items in grouped.items():
        if mark_kind == "greedier":
            # mark_rewards 中普通角色同时给出“贪婪模式”与“困难贪婪”两个奖励；
            # 事件值 1=普通贪婪、2=困难贪婪，这里取明确的最终目标“困难贪婪”。
            hard = [
                it
                for it in items
                if "困难贪婪" in ach_by_id[it["achievement_id"]]["unlock_method_zh"]
            ]
            require(
                len(hard) == 1,
                f"角色 {cid} 的困难贪婪奖励不唯一: {[it['achievement_id'] for it in items]}",
            )
            chosen = hard[0]
        else:
            require(
                len(items) == 1,
                f"角色 {cid} 标记 {mark_kind} 的奖励条目不唯一: {len(items)}",
            )
            chosen = items[0]
        aid = chosen["achievement_id"]
        require(aid in ach_by_id, f"mark_rewards 引用了不存在的成就 {aid}")
        require(1 <= aid <= 640, f"mark_rewards 成就 {aid} 不在 achievements.html 1..640")
        index[(cid, mark_kind)] = aid
    return index


def build_records(
    src: Dict[str, Any],
    mark_achievement_index: Dict[Tuple[int, str], int],
) -> Tuple[List[Dict[str, Any]], List[Tuple[int, int, str]]]:
    """返回 (523 条输出记录, 成就证据回查清单)。"""
    events_by_value = src["events_by_value"]
    ach_by_id = src["ach_by_id"]
    char_by_id = src["char_by_id"]

    # 0..521 的规范 symbol（重复值取第一个枚举名）
    canonical_symbol: Dict[int, str] = {}
    for value in range(0, 522):
        rows = events_by_value[value]
        require(bool(rows), f"缺少 events.html 值 {value}")
        canonical_symbol[value] = rows[0]["symbol"]

    records: List[Dict[str, Any]] = []
    evidence_checks: List[Tuple[int, int, str]] = []
    handled: set = set()
    mark_event_count = 0
    mark_with_achievement = 0
    donation_event_count = 0

    for cid in range(0, EXPECTED_ID_MAX + 1):
        if cid == MISSING_COUNTER_ID:
            rule = EXPLICIT_RULES[cid]
            records.append(
                {
                    "id": cid,
                    "name": rule["name"],
                    "symbol": MISSING_COUNTER_SYMBOL,
                    "group": rule["group"],
                    "editable": rule["editable"],
                    "achievement": rule["achievement"],
                    "goal": rule["goal"],
                }
            )
            handled.add(cid)
            continue

        symbol = canonical_symbol[cid]

        # --- 角色通关标记 PROGRESSION_* ---
        progression_prefixes = [
            (prefix, mk, target)
            for prefix, mk, target in PROGRESSION_TARGETS
            if symbol.startswith(prefix)
        ]
        if progression_prefixes:
            require(len(progression_prefixes) == 1, f"符号 {symbol} 命中多个标记前缀")
            prefix, mark_kind, target_cn = progression_prefixes[0]
            rest = symbol[len(prefix):]
            char_id = _parse_char_token(rest)
            char_name = char_by_id[char_id]["name_zh"]
            aid = mark_achievement_index.get((char_id, mark_kind))
            # 堕化角色的妈妈的心脏在 mark_rewards 中没有奖励条目（17 个普通角色才有）
            if aid is None:
                require(
                    mark_kind == "moms_heart" and char_id >= 17,
                    f"缺少标记奖励映射: {symbol}",
                )
            else:
                require(aid in ach_by_id, f"{symbol} 映射到未知成就 {aid}")
                mark_with_achievement += 1
            records.append(
                {
                    "id": cid,
                    "name": f"{char_name} · {target_cn}",
                    "symbol": symbol,
                    "group": "角色通关标记",
                    "editable": False,
                    "achievement": aid,
                    "goal": None,
                }
            )
            handled.add(cid)
            mark_event_count += 1
            continue

        # --- 按角色贪婪捐款机捐款（双捐款机之一，只读） ---
        if symbol.startswith(GREED_DONATION_PREFIX):
            rest = symbol[len(GREED_DONATION_PREFIX):]
            char_id = _parse_char_token(rest)
            char_name = char_by_id[char_id]["name_zh"]
            records.append(
                {
                    "id": cid,
                    "name": f"贪婪捐款机捐款 · {char_name}",
                    "symbol": symbol,
                    "group": "捐款机",
                    "editable": False,
                    "achievement": None,
                    "goal": None,
                }
            )
            handled.add(cid)
            donation_event_count += 1
            continue

        # --- 显式规则 ---
        require(cid in EXPLICIT_RULES, f"id={cid} ({symbol}) 没有对应规则")
        rule = EXPLICIT_RULES[cid]
        require(cid not in handled, f"id={cid} 被重复处理")
        aid = rule["achievement"]
        goal = rule["goal"]
        if aid is not None:
            require(goal is not None and isinstance(goal, int) and goal > 0, f"id={cid} goal 非法")
            require(1 <= aid <= 640, f"id={cid} achievement={aid} 超出 1..640")
            require(aid in ach_by_id, f"id={cid} achievement={aid} 不在 offline_catalog")
            method = ach_by_id[aid]["unlock_method_zh"]
            method_lower = method.lower()
            require(
                str(goal) in method,
                f"id={cid} 目标 {goal} 未出现在成就 {aid} 解锁条件: {method!r}",
            )
            for term in rule["evidence"]:
                require(
                    term.lower() in method_lower,
                    f"id={cid} 证据 {term!r} 未出现在成就 {aid} 解锁条件: {method!r}",
                )
            evidence_checks.append((cid, aid, method))
        else:
            require(goal is None, f"id={cid} 无成就却设置了 goal")

        records.append(
            {
                "id": cid,
                "name": rule["name"],
                "symbol": symbol,
                "group": rule["group"],
                "editable": rule["editable"],
                "achievement": aid,
                "goal": goal,
            }
        )
        handled.add(cid)

    require(len(records) == EXPECTED_COUNTER_COUNT, f"记录数异常: {len(records)}")
    require(mark_event_count == 408, f"角色标记事件数异常: {mark_event_count}")
    require(mark_with_achievement == 391, f"有明确奖励映射的标记数异常: {mark_with_achievement}")
    require(donation_event_count == 34, f"按角色贪婪捐款事件数异常: {donation_event_count}")
    require(len(handled) == EXPECTED_COUNTER_COUNT, "存在未处理/重复处理的 id")
    return records, evidence_checks


def self_validate(
    records: List[Dict[str, Any]],
    src: Dict[str, Any],
    evidence_checks: List[Tuple[int, int, str]],
) -> Dict[str, int]:
    """对生成结果执行独立自校验；返回统计信息。"""
    require(len(records) == EXPECTED_COUNTER_COUNT, f"输出长度应为 523，实际 {len(records)}")
    require(
        [r["id"] for r in records] == list(range(0, EXPECTED_ID_MAX + 1)),
        "输出 id 不是连续 0..522",
    )

    expected_keys = ["id", "name", "symbol", "group", "editable", "achievement", "goal"]
    symbols_seen = set()
    ach_by_id = src["ach_by_id"]
    event_rows_by_value = src["events_by_value"]

    editable_ids: List[int] = []
    readonly_ids: List[int] = []
    achievement_linked_ids: List[int] = []

    for rec in records:
        cid = rec["id"]
        require(list(rec.keys()) == expected_keys, f"id={cid} 字段/顺序异常: {list(rec.keys())}")
        require(isinstance(cid, int) and not isinstance(cid, bool), f"id={cid} 类型异常")
        require(isinstance(rec["name"], str) and rec["name"].strip(), f"id={cid} 名称为空")
        require(isinstance(rec["symbol"], str) and rec["symbol"], f"id={cid} symbol 为空")
        require(isinstance(rec["group"], str) and rec["group"] in ALLOWED_GROUPS, f"id={cid} 分类异常")
        require(type(rec["editable"]) is bool, f"id={cid} editable 不是布尔")
        require(
            rec["achievement"] is None
            or (type(rec["achievement"]) is int and 1 <= rec["achievement"] <= 640),
            f"id={cid} achievement 非法: {rec['achievement']!r}",
        )
        require(
            rec["goal"] is None or (type(rec["goal"]) is int and rec["goal"] > 0),
            f"id={cid} goal 非法: {rec['goal']!r}",
        )
        require(rec["symbol"] not in symbols_seen, f"symbol 重复: {rec['symbol']}")
        symbols_seen.add(rec["symbol"])

        if rec["achievement"] is not None:
            aid = rec["achievement"]
            require(aid in ach_by_id, f"id={cid} 成就 {aid} 不存在")
            require(aid in src["ach_values"], f"id={cid} 成就 {aid} 不在 achievements.html")
            achievement_linked_ids.append(cid)

        # symbol 来源校验
        if cid == MISSING_COUNTER_ID:
            require(rec["symbol"] == MISSING_COUNTER_SYMBOL, "522 占位符号异常")
            require(rec["editable"] is False, "522 必须只读")
            require(rec["achievement"] is None and rec["goal"] is None, "522 不应有成就/目标")
        else:
            allowed_symbols = [row["symbol"] for row in event_rows_by_value[cid]]
            require(
                rec["symbol"] in allowed_symbols,
                f"id={cid} symbol={rec['symbol']} 不在 events.html 的 {allowed_symbols}",
            )
            # 重复值 20 取第一个（规范名）
            require(rec["symbol"] == allowed_symbols[0], f"id={cid} 未使用规范枚举名")

        sym = rec["symbol"]
        is_mark = rec["group"] == "角色通关标记"
        is_donation = rec["group"] == "捐款机"
        is_online = rec["group"] == "联机" or rec["group"] == "联机罪孽"
        is_unknown = rec["group"] == "未知事件" or sym.startswith("UNKNOWN_") or sym == "NULL"
        is_streak = cid in (22, 23, 113, 192, 497, 498) or "STREAK" in sym
        is_eden_token = cid == 21 or sym == "EDEN_TOKENS"
        is_bitfield = cid == 188 or sym == "CHARACTER_LAST_RUN_WIN"
        is_special_state = cid in (112, 114, 191) or sym in (
            "UNKNOWN_EVENT_112",
            "EDENS_BLESSINGS_NEXT_RUN",
            "DAILY_RUN_IS_ACTIVE",
        )
        is_sentinel = cid in (0, 521) or sym in ("NULL", "NUM_EVENT_COUNTERS")

        if is_mark:
            require(rec["editable"] is False, f"id={cid} 角色标记必须只读")
            require(rec["goal"] is None, f"id={cid} 角色标记 goal 应为 null")
            require(sym.startswith("PROGRESSION_"), f"id={cid} 标记 symbol 异常")
            require(" · " in rec["name"], f"id={cid} 标记名未使用“角色 · 目标”格式")
            # 名称中的角色必须与 symbol 的角色后缀一致
            prefix_hit = [
                (p, mk, t) for p, mk, t in PROGRESSION_TARGETS if sym.startswith(p)
            ]
            require(len(prefix_hit) == 1, f"id={cid} 标记前缀异常")
            prefix, mark_kind, target_cn = prefix_hit[0]
            char_id = _parse_char_token(sym[len(prefix):])
            char_name = src["char_by_id"][char_id]["name_zh"]
            require(
                rec["name"] == f"{char_name} · {target_cn}",
                f"id={cid} 标记名称不符: {rec['name']!r}",
            )
            # 成就必须与 mark_rewards 一致（或 tainted moms_heart 为 None）
            if rec["achievement"] is None:
                require(
                    mark_kind == "moms_heart" and char_id >= 17,
                    f"id={cid} 标记缺少奖励成就",
                )
            else:
                mr = [
                    m
                    for m in src["mark_rewards"]
                    if m["character_id"] == char_id and m["mark_kind"] == mark_kind
                ]
                require(bool(mr), f"id={cid} mark_rewards 无对应条目")
                if mark_kind == "greedier":
                    matched = [
                        m for m in mr
                        if m["achievement_id"] == rec["achievement"]
                        and "困难贪婪" in ach_by_id[m["achievement_id"]]["unlock_method_zh"]
                    ]
                else:
                    matched = [m for m in mr if m["achievement_id"] == rec["achievement"]]
                require(bool(matched), f"id={cid} 标记成就与 mark_rewards 不一致")
            readonly_ids.append(cid)
            continue

        if is_donation:
            require(rec["editable"] is False, f"id={cid} 捐款机计数器必须只读")
            if cid in (20, 115):
                require(rec["goal"] is not None and rec["achievement"] is not None,
                        f"id={cid} 捐款机总计数器缺少最终里程碑")
            else:
                require(rec["goal"] is None and rec["achievement"] is None,
                        f"id={cid} 按角色捐款不应关联成就/目标")
            readonly_ids.append(cid)
            continue

        if is_online or is_unknown or is_streak or is_eden_token or is_bitfield or is_special_state or is_sentinel:
            require(rec["editable"] is False, f"id={cid} ({sym}) 属于只读类别却可编辑")
            require(rec["goal"] is None, f"id={cid} ({sym}) 只读类别不应有 goal")
            if not (cid in (20, 115)):
                require(rec["achievement"] is None, f"id={cid} ({sym}) 只读类别不应关联成就")
            readonly_ids.append(cid)
            continue

        # 剩下的只可能是普通累计计数
        if rec["editable"]:
            require(
                (rec["achievement"] is None) == (rec["goal"] is None),
                f"id={cid} achievement 与 goal 应同时为 null 或同时非 null",
            )
            editable_ids.append(cid)
        else:
            readonly_ids.append(cid)

    # 明确应只读的关键编号
    must_readonly = {
        0, 8, 19, 20, 21, 22, 23, 27, 112, 113, 114, 115, 188, 191, 203,
        214, 347, 404, 423, 457, 496, 497, 498, 499, 500, 520, 521, 522,
    }
    by_id = {r["id"]: r for r in records}
    for cid in must_readonly:
        require(by_id[cid]["editable"] is False, f"id={cid} 必须只读")

    # 明确应可编辑的普通累计计数白名单
    must_editable = {
        1, 2, 3, 4, 5, 6, 7, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 24, 25, 26,
        111, 158, 187, 190, 193, 194, 195, 196, 197, 198, 199, 200, 201, 202,
        491, 492, 493, 494, 495,
    }
    require(set(editable_ids) == must_editable,
            f"可编辑编号集合与白名单不一致: {sorted(set(editable_ids) ^ must_editable)}")
    require(set(readonly_ids) == set(range(523)) - must_editable, "只读编号集合异常")

    # 关键成就关联抽查（防止误改）
    expected_links = {
        1: (345, 30),
        2: (350, 500),
        3: (12, 100),
        5: (145, 100),
        7: (36, 4),
        9: (26, 10),
        10: (30, 100),
        14: (64, 100),
        17: (147, 30),
        18: (148, 30),
        20: (138, 999),
        21: (None, None),
        115: (251, 1000),
        158: (407, 3),
        193: (354, 7),
        194: (353, 5),
        200: (377, 10),
        202: (385, 10),
        493: (409, 10),
        522: (None, None),
    }
    for cid, (aid, goal) in expected_links.items():
        require(
            by_id[cid]["achievement"] == aid and by_id[cid]["goal"] == goal,
            f"id={cid} 关键关联异常: 实际 {(by_id[cid]['achievement'], by_id[cid]['goal'])}",
        )

    # 所有普通计数器的成就证据再次回查原文
    for cid, aid, method in evidence_checks:
        rec = by_id[cid]
        require(rec["achievement"] == aid, f"id={cid} 证据回查成就错配")
        require(str(rec["goal"]) in method, f"id={cid} 证据回查目标缺失")
        rule = EXPLICIT_RULES[cid]
        for term in rule["evidence"]:
            require(term.lower() in method.lower(), f"id={cid} 证据回查片段缺失: {term!r}")

    # 成就关联总数统计（普通计数 + 有奖励的标记 + 两个捐款机总计数器）
    linked = [r for r in records if r["achievement"] is not None]
    require(len(linked) == len(achievement_linked_ids), "成就关联计数不一致")

    return {
        "total": len(records),
        "editable": len(editable_ids),
        "readonly": len(readonly_ids),
        "achievement_linked": len(linked),
        "evidence_checked": len(evidence_checks),
        "mark_events": 408,
    }


def write_json(records: List[Dict[str, Any]], output_path: Path) -> None:
    lines = ["["]
    for i, rec in enumerate(records):
        line = "  " + json.dumps(rec, ensure_ascii=False, separators=(",", ":"))
        if i != len(records) - 1:
            line += ","
        lines.append(line)
    lines.append("]")
    text = "\n".join(lines) + "\n"
    # 写出前确认 UTF-8 可编码且可解析
    parsed = json.loads(text)
    require(parsed == records, "序列化 JSON 回读不一致")
    output_path.write_text(text, encoding="utf-8", newline="\n")


def main(argv: Optional[Sequence[str]] = None) -> int:
    parser = argparse.ArgumentParser(description="生成并校验 counters.json")
    parser.add_argument(
        "--check",
        action="store_true",
        help="只生成到内存并自校验，不覆盖 counters.json",
    )
    parser.add_argument(
        "--output",
        default=str(OUTPUT_FILE),
        help="输出路径（默认项目目录下 counters.json）",
    )
    args = parser.parse_args(argv)

    try:
        src = load_sources()
        mark_index = build_mark_achievement_index(src)
        records, evidence_checks = build_records(src, mark_index)
        stats = self_validate(records, src, evidence_checks)
        if not args.check:
            out_path = Path(args.output).resolve()
            require(
                out_path.parent == BASE_DIR,
                "为遵守目录约束，输出文件必须位于当前项目目录内",
            )
            write_json(records, out_path)
        print(
            "OK: "
            f"total={stats['total']} "
            f"editable={stats['editable']} "
            f"readonly={stats['readonly']} "
            f"achievement_linked={stats['achievement_linked']} "
            f"evidence_checked={stats['evidence_checked']} "
            f"mark_events={stats['mark_events']}"
        )
        if not args.check:
            print(f"wrote {Path(args.output).name}")
        return 0
    except ValidationError as exc:
        print(f"VALIDATION FAILED: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
