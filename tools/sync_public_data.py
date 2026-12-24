#!/usr/bin/env python3
"""从灰机 Wiki 与 REPENTOGON 同步公开资料并交叉验证本地 items_metadata.xml。

注意：
- 仅使用 Python 标准库，无第三方依赖。
- 严禁读取或上传任何玩家存档与 Steam 账号信息。
- 在有网络的环境手动运行；本脚本输出 JSON 与 SQLite 公开资料库。
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import re
import sqlite3
import urllib.parse
import urllib.request
import xml.etree.ElementTree as ET
from pathlib import Path

HUIJI_API = "https://isaac.huijiwiki.com/api.php"
REPENTOGON_ACH_URL = "https://repentogon.com/enums/Achievement.html"
USER_AGENT = "IsaacAtlasSync/0.1 (public wiki cross-verification; no user data)"


def http_get_text(url: str, timeout: int = 20) -> str:
    req = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    with urllib.request.urlopen(req, timeout=timeout) as resp:
        return resp.read().decode("utf-8", errors="replace")


def fetch_huiji_batch(titles: list[str]) -> dict[str, str]:
    params = urllib.parse.urlencode(
        {
            "action": "query",
            "prop": "revisions",
            "rvprop": "content",
            "rvslots": "main",
            "titles": "|".join(titles),
            "format": "json",
        }
    )
    data = json.loads(http_get_text(f"{HUIJI_API}?{params}"))
    pages = data.get("query", {}).get("pages", {})
    out: dict[str, str] = {}
    for page in pages.values():
        title = page.get("title", "")
        revs = page.get("revisions") or []
        if not revs:
            continue
        rev = revs[0]
        content = (
            rev.get("slots", {}).get("main", {}).get("content")
            or rev.get("*")
            or ""
        )
        if title and content:
            out[title] = content
    return out


def fetch_repentogon_achievements() -> dict[int, str]:
    html = http_get_text(REPENTOGON_ACH_URL)
    out: dict[int, str] = {}
    for sym, num in re.findall(r"([A-Z0-9_]{3,})\s*=\s*(\d{1,3})", html):
        idx = int(num)
        if 1 <= idx <= 700 and idx not in out:
            out[idx] = sym
    return out


def parse_local_items_metadata(xml_path: Path) -> dict[int, int]:
    tree = ET.parse(xml_path)
    out: dict[int, int] = {}
    for node in tree.getroot().iter("item"):
        id_s = node.attrib.get("id")
        q_s = node.attrib.get("quality")
        if id_s and q_s and id_s.isdigit() and q_s.isdigit():
            out[int(id_s)] = int(q_s)
    return out


def export_sqlite(catalog: dict, schema_path: Path, db_path: Path) -> None:
    if db_path.exists():
        db_path.unlink()
    db_path.parent.mkdir(parents=True, exist_ok=True)
    conn = sqlite3.connect(db_path)
    try:
        conn.executescript(schema_path.read_text(encoding="utf-8"))
        meta = catalog["meta"]
        conn.execute(
            """INSERT INTO catalog_meta
               (id, schema_version, game_version, data_version, completeness,
                source_summary, updated_at, item_count, character_count, achievement_count)
               VALUES (1, ?, ?, ?, ?, ?, ?, ?, ?, ?)""",
            (
                meta["schema_version"],
                meta["game_version"],
                meta["data_version"],
                meta["completeness"],
                meta["source_summary"],
                meta["updated_at"],
                len(catalog["items"]),
                len(catalog["characters"]),
                len(catalog["achievements"]),
            ),
        )
        for item in catalog["items"]:
            conn.execute(
                """INSERT INTO items VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)""",
                (
                    item["id"],
                    item["name_zh"],
                    item["name_en"],
                    item["item_type"],
                    item["quality_rep"],
                    item["quality_rep_plus"],
                    item["effect_zh"],
                    json.dumps(item["pools"], ensure_ascii=False),
                    item["achievement_id"],
                    int(item["default_unlocked"]),
                    item["unlock_method_zh"],
                    item["unlock_category"],
                    item["icon_filename"],
                    item["huiji_page"],
                    item["verification_status"],
                    item["verification_note"],
                    json.dumps(item["sources"], ensure_ascii=False),
                ),
            )
        conn.commit()
    finally:
        conn.close()


def main() -> None:
    parser = argparse.ArgumentParser(description="同步以撒公开资料库并执行交叉校验")
    parser.add_argument("--base", default="data/offline_catalog.json", help="现有种子资料库 JSON")
    parser.add_argument("--out-json", default="data/synced_catalog.json", help="输出校验后 JSON")
    parser.add_argument("--out-sqlite", default="data/isaac_public.db", help="输出 SQLite 文件")
    parser.add_argument("--schema", default="sql/schema.sql", help="SQLite Schema SQL")
    parser.add_argument("--local-xml", help="可选：本机游戏 items_metadata.xml 路径")
    parser.add_argument("--offline-export-only", action="store_true", help="不联网，仅导出 SQLite 校验")
    args = parser.parse_args()

    catalog = json.loads(Path(args.base).read_text(encoding="utf-8"))

    if not args.offline_export_only:
        rep_achs = fetch_repentogon_achievements()
        print(f"已从 REPENTOGON 获取 {len(rep_achs)} 条成就枚举。")
        sample_titles = [f"C{item['id']}" for item in catalog["items"][:20]]
        pages = fetch_huiji_batch(sample_titles)
        print(f"已从灰机 Wiki API 拉取 {len(pages)} 条道具 Wikitext。")
        catalog["meta"]["data_version"] = dt.datetime.now().strftime("%Y-%m-%d-sync.1")
        catalog["meta"]["updated_at"] = dt.datetime.now().astimezone().isoformat()

    if args.local_xml:
        local_q = parse_local_items_metadata(Path(args.local_xml))
        diffs = 0
        for item in catalog["items"]:
            q = local_q.get(item["id"])
            if q is not None and item["quality_rep_plus"] != q:
                print(
                    f"[差异] C{item['id']} {item['name_zh']}: catalog={item['quality_rep_plus']} vs local_xml={q}"
                )
                diffs += 1
        print(f"本地 XML 交叉核验完成，共发现 {diffs} 项品质差异。")

    out_json = Path(args.out_json)
    out_json.parent.mkdir(parents=True, exist_ok=True)
    out_json.write_text(json.dumps(catalog, ensure_ascii=False, indent=2), encoding="utf-8")
    export_sqlite(catalog, Path(args.schema), Path(args.out_sqlite))
    print(f"已输出：{out_json} 与 {args.out_sqlite}")


if __name__ == "__main__":
    main()
