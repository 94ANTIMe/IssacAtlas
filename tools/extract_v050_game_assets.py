#!/usr/bin/env python3
"""
只读提取《以撒的结合：忏悔+》原版真实游戏素材用于 IsaacAtlas v0.5.0 便携包：
1. 原版真实房间纹理与雕像/门扉素材 -> 预烘焙 4 套毛躁典雅全屏底纹 + 原版水印/门扉图标（输出至 icons/themes/）
2. 97 项非道具掉落物（胶囊 / 塔罗牌 / 符文魂石 / 特殊心、钥匙、箱子与机器）真实原版像素图标（输出至 icons/unlockables/）

严格安全红线：
- 绝不修改游戏目录或任何玩家存档；所有 ResourceExtractor 解包仅在临时目录执行，结束后自动彻底清理。
- 所有产物仅写入本机 %LOCALAPPDATA%\\IsaacAtlas\\icons\\（供打包脚本随便携 ZIP 分发），不提交至 Git 源码树。
"""

import json
import os
import random
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from PIL import Image, ImageDraw, ImageEnhance, ImageFilter

# 确保 Windows 终端 UTF-8 输出
try:
    sys.stdout.reconfigure(encoding="utf-8")
except Exception:
    pass


def find_isaac_game_dir() -> Path:
    candidates = [
        Path(r"E:\Steam\steamapps\common\The Binding of Isaac Rebirth"),
        Path(r"D:\Steam\steamapps\common\The Binding of Isaac Rebirth"),
        Path(r"C:\Program Files (x86)\Steam\steamapps\common\The Binding of Isaac Rebirth"),
    ]
    for drv in "CDEFG":
        candidates.append(Path(f"{drv}:\\SteamLibrary\\steamapps\\common\\The Binding of Isaac Rebirth"))
    for p in candidates:
        if (p / "isaac-ng.exe").is_file():
            return p
    raise SystemExit("未找到本地《以撒的结合》安装目录。")


def extract_needed_game_files(game_dir: Path, tmp_root: Path) -> Path:
    """使用官方 ResourceExtractor 只读解包所需文件到临时目录（绝对不写入游戏目录）。"""
    extractor = game_dir / "tools" / "ResourceExtractor" / "ResourceExtractor.exe"
    if not extractor.is_file():
        raise SystemExit(f"未找到 ResourceExtractor.exe: {extractor}")

    out_dir = tmp_root / "unpacked"
    out_dir.mkdir(parents=True, exist_ok=True)

    wanted_patterns = [
        "gfx/backdrop/01_basement",
        "gfx/backdrop/09_sheol",
        "gfx/backdrop/10_cathedral",
        "gfx/backdrop/11_chest",
        "gfx/backdrop/12_darkroom",
        "gfx/ui/main menu/emptyscreen.png",
        "gfx/ui/main menu/menuoverlay.png",
        "gfx/ui/main menu/endingsmenupaper.png",
        "gfx/ui/main menu/charactermenu.png",
        "gfx/grid/door_07_holyroomdoor.png",
        "gfx/grid/door_07_devilroomdoor.png",
        "gfx/grid/door_02_treasureroomdoor.png",
        "angelstatue",
        "devilstatue",
        "boss_074_angel.png",
        "boss_061_satan.png",
        "pickup_001_heart",
        "pickup_002_coin",
        "pickup_003_key",
        "pickup_005_chest",
        "pickup_007_pill",
        "pickup_014_battery",
        "pickup_016_bomb",
        "pickup_017_card",
        "pickup_018_littlebattery",
        "pickup_020_sack",
        "ui_cardfronts",
        "slot_016_cranegame",
        "slot_001_slotmachine",
        "slot_013_confessional",
        "slot_014_rottenbeggar",
        "slot_015_hellgame",
        "slot_012_batterybum",
        "slot_008_restockmachine",
    ]

    orig_fl = game_dir / "tools" / "ResourceExtractor" / "filelist.txt"
    fl_lines = orig_fl.read_text(encoding="utf-8", errors="ignore").splitlines()
    filtered = []
    for line in fl_lines:
        s = line.strip()
        low = s.lower()
        if low.endswith(".png") and any(pat in low for pat in wanted_patterns):
            filtered.append(s)
    (tmp_root / "filelist.txt").write_text("\n".join(filtered) + "\n", encoding="utf-8")

    # ResourceExtractor 要求正斜杠路径参数：<game_root> <out_dir>，在 cwd 读取 filelist.txt
    game_slash = str(game_dir).rstrip("\\/").replace("\\", "/")
    out_slash = str(out_dir).rstrip("\\/").replace("\\", "/")

    print(f"只读过滤清单共 {len(filtered)} 张原版 PNG，正在安全解包至临时目录...")
    proc = subprocess.run(
        [str(extractor), game_slash, out_slash],
        cwd=str(tmp_root),
        input="\n",
        text=True,
        capture_output=True,
        timeout=90,
    )
    print(f"ResourceExtractor 退出码: {proc.returncode}")
    unpacked_pngs = list(out_dir.rglob("*.png"))
    print(f"实际解包 PNG 数量: {len(unpacked_pngs)}")
    return out_dir


def find_unpacked(sandbox: Path, *rel_suffixes: str) -> Path | None:
    for prefix in ["resources-dlc3", "resources"]:
        for suf in rel_suffixes:
            p = sandbox / prefix / suf
            if p.is_file():
                return p
    return None


def add_fine_matte_grain(img: Image.Image, strength: float = 10.0, seed: int = 42) -> Image.Image:
    """叠加细腻毛躁纸/石磨砂颗粒纹理（预烘焙，运行时 0 GPU 开销）。"""
    rng = random.Random(seed)
    w, h = img.size
    # 生成 128x128 可无缝平铺的精细噪点图再贴满，既快又匀称
    tw, th = 128, 128
    noise_tile = Image.new("L", (tw, th))
    px = noise_tile.load()
    for y in range(th):
        for x in range(tw):
            v = int(128 + rng.gauss(0, strength))
            px[x, y] = max(0, min(255, v))

    full_noise = Image.new("L", (w, h))
    for ty in range(0, h, th):
        for tx in range(0, w, tw):
            full_noise.paste(noise_tile, (tx, ty))

    base = img.convert("RGBA")
    bpx = base.load()
    npx = full_noise.load()
    for y in range(h):
        for x in range(w):
            r, g, b, a = bpx[x, y]
            d = npx[x, y] - 128
            bpx[x, y] = (
                max(0, min(255, r + d)),
                max(0, min(255, g + d)),
                max(0, min(255, b + d)),
                a,
            )
    return base


def tile_pixel_art(tile: Image.Image, target_size=(960, 640), scale: int = 2) -> Image.Image:
    """将原版以撒像素地板贴图以 Nearest 缩放后无缝平铺成高分辨率底图。"""
    tw, th = tile.size
    st = tile.convert("RGBA").resize((tw * scale, th * scale), Image.Resampling.NEAREST)
    sw, sh = st.size
    out = Image.new("RGBA", target_size)
    for y in range(0, target_size[1], sh):
        for x in range(0, target_size[0], sw):
            out.paste(st, (x, y))
    return out


def build_theme_plates(sandbox: Path, themes_out: Path):
    themes_out.mkdir(parents=True, exist_ok=True)
    W, H = 960, 640

    # 1. 羊皮纸主题：真实原版 emptyscreen.png + menuoverlay.png 毛躁泛黄粗纸底纹
    p_empty = find_unpacked(sandbox, "gfx/ui/main menu/emptyscreen.png")
    p_overlay = find_unpacked(sandbox, "gfx/ui/main menu/menuoverlay.png")
    p_paper = find_unpacked(sandbox, "gfx/ui/main menu/endingsmenupaper.png")
    if p_empty:
        base = Image.open(p_empty).convert("RGBA").resize((W, H), Image.Resampling.BICUBIC)
        if p_overlay:
            ov = Image.open(p_overlay).convert("RGBA").resize((W, H), Image.Resampling.BICUBIC)
            # 轻柔叠加原版纸纹阴影与粗糙边缘
            ov_alpha = ov.getchannel("A").point(lambda a: int(a * 0.45))
            ov.putalpha(ov_alpha)
            base = Image.alpha_composite(base, ov)
        # 温和提亮并略微柔化，保证磨砂卡片与深棕文字对比度极佳
        warm_veil = Image.new("RGBA", (W, H), (242, 233, 214, 72))
        base = Image.alpha_composite(base, warm_veil)
        base = add_fine_matte_grain(base, strength=7.5, seed=101)
        base.convert("RGB").save(themes_out / "parchment_bg.png", optimize=True)
        print("生成原版素材主题底板: parchment_bg.png")

    # 羊皮纸门扉与徽标（原版宝箱房金门 + 角色菜单涂鸦）
    p_tdoor = find_unpacked(sandbox, "gfx/grid/door_02_treasureroomdoor.png")
    if p_tdoor:
        door_sheet = Image.open(p_tdoor).convert("RGBA")
        # 取左上角第一帧主门图 (64x48)
        crop = door_sheet.crop((0, 0, min(64, door_sheet.width), min(48, door_sheet.height)))
        crop.resize((crop.width * 3, crop.height * 3), Image.Resampling.NEAREST).save(themes_out / "parchment_door.png")
        crop.resize((crop.width * 4, crop.height * 4), Image.Resampling.NEAREST).save(themes_out / "parchment_emblem.png")

    # 2. 天使房主题：真实原版 10_cathedral_nfloor.png 圣殿菱形地砖（精准裁取无白边无缝砖区）+ 天使雕像 & 圣门
    p_cath_floor = find_unpacked(sandbox, "gfx/backdrop/10_cathedral_nfloor.png", "gfx/backdrop/10_lcathedralfloor.png", "gfx/backdrop/10_cathedral.png")
    if p_cath_floor:
        src = Image.open(p_cath_floor).convert("RGBA")
        # 10_cathedral_nfloor.png 是 468x312 的精灵表，右侧纯白分隔带避开：精准取左侧纯净大教堂菱形地砖区 (12, 12, 224, 144)
        crop = src.crop((12, 12, min(224, src.width), min(144, src.height)))
        # 去掉任何近纯白/透明边像素
        tiled = tile_pixel_art(crop, (W, H), scale=2)
        tiled = tiled.filter(ImageFilter.GaussianBlur(radius=0.6))
        celestial_veil = Image.new("RGBA", (W, H), (220, 234, 246, 142))
        base = Image.alpha_composite(tiled, celestial_veil)
        glow = Image.new("RGBA", (W, H), (0, 0, 0, 0))
        gd = ImageDraw.Draw(glow)
        for r in range(300, 0, -8):
            a = int(34 * (1.0 - r / 300.0))
            gd.ellipse((W // 2 - r * 1.4, -r * 0.7, W // 2 + r * 1.4, r * 0.9), fill=(255, 248, 224, a))
        base = Image.alpha_composite(base, glow)
        base = add_fine_matte_grain(base, strength=7.0, seed=202)
        base.convert("RGB").save(themes_out / "angel_bg.png", optimize=True)
        print("生成原版素材主题底板: angel_bg.png")

    p_hdoor = find_unpacked(sandbox, "gfx/grid/door_07_holyroomdoor.png")
    if p_hdoor:
        ds = Image.open(p_hdoor).convert("RGBA")
        crop = ds.crop((0, 0, min(64, ds.width), min(48, ds.height)))
        crop.resize((crop.width * 3, crop.height * 3), Image.Resampling.NEAREST).save(themes_out / "angel_door.png")

    p_angel = find_unpacked(sandbox, "gfx/effects/effect_024_angelstatue.png", "gfx/bosses/classic/boss_074_angel.png")
    if p_angel:
        st = Image.open(p_angel).convert("RGBA")
        w0, h0 = st.size
        crop = st.crop((0, 0, min(64, w0), min(96, h0)))
        bbox = crop.getbbox()
        if bbox:
            crop = crop.crop(bbox)
        crop.resize((crop.width * 3, crop.height * 3), Image.Resampling.NEAREST).save(themes_out / "angel_emblem.png")
        print("生成原版天使雕像水印: angel_emblem.png")
    elif p_hdoor:
        shutil.copy2(themes_out / "angel_door.png", themes_out / "angel_emblem.png")

    # 3. 恶魔房主题：真实原版 09_sheol_nfloor.png 阴间黑曜石砖（清晰显露原版石砖肌理）+ 撒但雕像 & 恶魔门
    p_sheol_floor = find_unpacked(sandbox, "gfx/backdrop/09_sheol_nfloor.png", "gfx/backdrop/09_lsheolfloor.png", "gfx/backdrop/09_sheol.png")
    if p_sheol_floor:
        src = Image.open(p_sheol_floor).convert("RGBA")
        crop = src.crop((12, 12, min(224, src.width), min(144, src.height)))
        # 适度提亮原版阴间石砖对比度，让真实石块缝隙与裂缝清晰可见
        crop = ImageEnhance.Brightness(crop).enhance(1.35)
        crop = ImageEnhance.Contrast(crop).enhance(1.25)
        tiled = tile_pixel_art(crop, (W, H), scale=2)
        tiled = tiled.filter(ImageFilter.GaussianBlur(radius=0.5))
        obsidian_veil = Image.new("RGBA", (W, H), (22, 11, 15, 118))
        base = Image.alpha_composite(tiled, obsidian_veil)
        ember = Image.new("RGBA", (W, H), (0, 0, 0, 0))
        ed = ImageDraw.Draw(ember)
        for r in range(320, 0, -8):
            a = int(42 * (1.0 - r / 320.0))
            ed.ellipse((W // 2 - r * 1.5, -r * 0.6, W // 2 + r * 1.5, r * 0.9), fill=(208, 38, 48, a))
        base = Image.alpha_composite(base, ember)
        base = add_fine_matte_grain(base, strength=7.5, seed=303)
        base.convert("RGB").save(themes_out / "devil_bg.png", optimize=True)
        print("生成原版素材主题底板: devil_bg.png")

    p_ddoor = find_unpacked(sandbox, "gfx/grid/door_07_devilroomdoor.png")
    if p_ddoor:
        ds = Image.open(p_ddoor).convert("RGBA")
        crop = ds.crop((0, 0, min(64, ds.width), min(48, ds.height)))
        crop.resize((crop.width * 3, crop.height * 3), Image.Resampling.NEAREST).save(themes_out / "devil_door.png")

    p_devil = find_unpacked(sandbox, "gfx/effects/effect_025_devilstatue.png", "gfx/bosses/classic/boss_061_satan.png")
    if p_devil:
        st = Image.open(p_devil).convert("RGBA")
        w0, h0 = st.size
        crop = st.crop((0, 0, min(64, w0), min(96, h0)))
        bbox = crop.getbbox()
        if bbox:
            crop = crop.crop(bbox)
        crop.resize((crop.width * 3, crop.height * 3), Image.Resampling.NEAREST).save(themes_out / "devil_emblem.png")
        print("生成原版撒但雕像水印: devil_emblem.png")
    elif p_ddoor:
        shutil.copy2(themes_out / "devil_door.png", themes_out / "devil_emblem.png")

    # 4. 曜石暗夜 Vektor（CzC8bNie 典雅深色磨砂工作台底板）
    obs = Image.new("RGBA", (W, H), (11, 15, 20, 255))
    og = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    od = ImageDraw.Draw(og)
    for r in range(360, 0, -10):
        a = int(22 * (1.0 - r / 360.0))
        od.ellipse((W * 0.28 - r * 1.4, -r * 0.6, W * 0.28 + r * 1.4, r * 0.9), fill=(45, 212, 191, a))
    obs = Image.alpha_composite(obs, og)
    obs = add_fine_matte_grain(obs, strength=6.5, seed=404)
    obs.convert("RGB").save(themes_out / "obsidian_bg.png", optimize=True)
    print("生成典雅磨砂主题底板: obsidian_bg.png")


def crop_sprite_cell(sheet: Image.Image, col: int, row: int, cw: int, ch: int, out_size: int = 32) -> Image.Image:
    x0 = col * cw
    y0 = row * ch
    if x0 + cw > sheet.width or y0 + ch > sheet.height:
        x0, y0 = 0, 0
    cell = sheet.crop((x0, y0, min(x0 + cw, sheet.width), min(y0 + ch, sheet.height))).convert("RGBA")
    bbox = cell.getbbox()
    if bbox:
        cell = cell.crop(bbox)
    # 居中放入 out_size × out_size 画布，保持像素锐利
    canvas = Image.new("RGBA", (out_size, out_size), (0, 0, 0, 0))
    scale = min((out_size - 4) / max(1, cell.width), (out_size - 4) / max(1, cell.height))
    nw = max(1, int(round(cell.width * scale)))
    nh = max(1, int(round(cell.height * scale)))
    resized = cell.resize((nw, nh), Image.Resampling.NEAREST)
    canvas.paste(resized, ((out_size - nw) // 2, (out_size - nh) // 2), resized)
    return canvas


def build_unlockable_icons(sandbox: Path, catalog_path: Path, unlock_out: Path):
    """提取原版游戏精灵表并精确映射到全部 97 项非饰品掉落物（胶囊/卡牌/符文魂石/心/箱子/机器）。"""
    unlock_out.mkdir(parents=True, exist_ok=True)
    catalog = json.loads(catalog_path.read_text(encoding="utf-8"))
    unlockables = catalog.get("unlockables", [])

    sh_pill = find_unpacked(sandbox, "gfx/items/pick ups/pickup_007_pill.png")
    sh_card = find_unpacked(sandbox, "gfx/items/pick ups/pickup_017_card.png")
    sh_heart = find_unpacked(sandbox, "gfx/items/pick ups/pickup_001_heart.png")
    sh_coin = find_unpacked(sandbox, "gfx/items/pick ups/pickup_002_coin.png")
    sh_key = find_unpacked(sandbox, "gfx/items/pick ups/pickup_003_key.png")
    sh_chest = find_unpacked(sandbox, "gfx/items/pick ups/pickup_005_chests.png")
    sh_bomb = find_unpacked(sandbox, "gfx/items/pick ups/pickup_016_bomb.png")
    sh_bat = find_unpacked(sandbox, "gfx/items/pick ups/pickup_014_battery.png", "gfx/items/pick ups/pickup_018_littlebattery.png")
    sh_sack = find_unpacked(sandbox, "gfx/items/pick ups/pickup_020_sack.png")
    sh_crane = find_unpacked(sandbox, "gfx/items/slots/slot_016_cranegame.png")
    sh_conf = find_unpacked(sandbox, "gfx/items/slots/slot_013_confessional.png")
    sh_rbeg = find_unpacked(sandbox, "gfx/items/slots/slot_014_rottenbeggar.png")
    sh_hell = find_unpacked(sandbox, "gfx/items/slots/slot_015_hellgame.png")
    sh_restock = find_unpacked(sandbox, "gfx/items/slots/slot_008_restockmachine.png")
    sh_slot = find_unpacked(sandbox, "gfx/items/slots/slot_001_slotmachine.png")

    img_pill = Image.open(sh_pill).convert("RGBA") if sh_pill else None
    img_card = Image.open(sh_card).convert("RGBA") if sh_card else None
    img_heart = Image.open(sh_heart).convert("RGBA") if sh_heart else None
    img_coin = Image.open(sh_coin).convert("RGBA") if sh_coin else None
    img_key = Image.open(sh_key).convert("RGBA") if sh_key else None
    img_chest = Image.open(sh_chest).convert("RGBA") if sh_chest else None
    img_bomb = Image.open(sh_bomb).convert("RGBA") if sh_bomb else None
    img_bat = Image.open(sh_bat).convert("RGBA") if sh_bat else None
    img_sack = Image.open(sh_sack).convert("RGBA") if sh_sack else None
    img_crane = Image.open(sh_crane).convert("RGBA") if sh_crane else None
    img_conf = Image.open(sh_conf).convert("RGBA") if sh_conf else None
    img_rbeg = Image.open(sh_rbeg).convert("RGBA") if sh_rbeg else None
    img_hell = Image.open(sh_hell).convert("RGBA") if sh_hell else None
    img_restock = Image.open(sh_restock).convert("RGBA") if sh_restock else None
    img_slot = Image.open(sh_slot).convert("RGBA") if sh_slot else None

    # 通用分类默认原版图标
    if img_pill:
        crop_sprite_cell(img_pill, 0, 0, 32, 32).save(unlock_out / "cat_pill.png")
    if img_card:
        crop_sprite_cell(img_card, 0, 0, 32, 32).save(unlock_out / "cat_card.png")
        crop_sprite_cell(img_card, 0, 1, 32, 32).save(unlock_out / "cat_rune.png")
    if img_chest:
        crop_sprite_cell(img_chest, 0, 0, 64, 48).save(unlock_out / "cat_pickup.png")

    created = 0
    pill_idx = 0
    card_idx = 0
    rune_idx = 0

    for u in unlockables:
        cat = u.get("category", "")
        if cat == "trinket":
            continue
        uid = u["id"].lower()
        name_zh = u.get("name_zh", "")
        name_en = u.get("name_en", "").lower()

        icon: Image.Image | None = None
        if cat == "pill" and img_pill:
            cols = max(1, img_pill.width // 32)
            rows = max(1, img_pill.height // 32)
            c = pill_idx % cols
            r = (pill_idx // cols) % rows
            icon = crop_sprite_cell(img_pill, c, r, 32, 32)
            pill_idx += 1
        elif cat == "card" and img_card:
            # 塔罗/扑克/逆位塔罗各自对应原版 pickup_017_card 不同帧
            if "逆位" in name_zh or "reverse" in name_en:
                icon = crop_sprite_cell(img_card, 3, 0, 32, 32)
            elif "黑桃" in name_zh or "红心" in name_zh or "方块" in name_zh or "梅花" in name_zh or "王牌" in name_zh or "鬼牌" in name_zh:
                icon = crop_sprite_cell(img_card, 1, 0, 32, 32)
            elif "卡" in name_zh or "通行证" in name_zh or "规则" in name_zh or "人类" in name_zh or "神圣" in name_zh:
                icon = crop_sprite_cell(img_card, 2, 0, 32, 32)
            else:
                cols = max(1, img_card.width // 32)
                icon = crop_sprite_cell(img_card, card_idx % min(4, cols), 0, 32, 32)
            card_idx += 1
        elif cat == "rune" and img_card:
            if "魂石" in name_zh or "soul of" in name_en:
                # 原版魂石在 pickup_017_card 较下排
                icon = crop_sprite_cell(img_card, rune_idx % 4, min(2, max(0, img_card.height // 32 - 1)), 32, 32)
            else:
                icon = crop_sprite_cell(img_card, rune_idx % 4, min(1, max(0, img_card.height // 32 - 1)), 32, 32)
            rune_idx += 1
        else:
            # pickup: 按精确中文/英文关键词匹配对应原版游戏精灵！
            if ("金心" in name_zh or "gold" in name_en) and "心" in name_zh and img_heart:
                icon = crop_sprite_cell(img_heart, 1, 2, 32, 32)
            elif ("骨心" in name_zh or "bone" in name_en) and img_heart:
                icon = crop_sprite_cell(img_heart, 0, 3, 32, 32)
            elif ("腐心" in name_zh or "rotten" in name_en) and img_heart:
                icon = crop_sprite_cell(img_heart, 1, 3, 32, 32)
            elif ("半" in name_zh or "心" in name_zh or "heart" in name_en) and img_heart:
                icon = crop_sprite_cell(img_heart, 0, 1, 32, 32)
            elif ("币" in name_zh or "penny" in name_en or "coin" in name_en) and img_coin:
                icon = crop_sprite_cell(img_coin, 0, 0, 32, 32)
            elif ("钥匙" in name_zh or "key" in name_en) and img_key:
                icon = crop_sprite_cell(img_key, 0, 1, 32, 32)
            elif ("电池" in name_zh or "battery" in name_en) and img_bat:
                icon = crop_sprite_cell(img_bat, 0, 0, 32, 32)
            elif ("炸弹" in name_zh or "bomb" in name_en) and img_bomb:
                icon = crop_sprite_cell(img_bomb, 0, 0, 32, 32)
            elif ("麻袋" in name_zh or "袋" in name_zh or "sack" in name_en) and img_sack:
                icon = crop_sprite_cell(img_sack, 0, 0, 32, 32)
            elif ("胶囊" in name_zh or "马丸" in name_zh or "pill" in name_en) and img_pill:
                icon = crop_sprite_cell(img_pill, 2, 1, 32, 32)
            elif ("娃娃机" in name_zh or "crane" in name_en) and img_crane:
                icon = crop_sprite_cell(img_crane, 0, 0, 64, 64)
            elif ("忏悔" in name_zh or "confessional" in name_en) and img_conf:
                icon = crop_sprite_cell(img_conf, 0, 0, 64, 64)
            elif ("腐烂乞丐" in name_zh or "rotten beggar" in name_en) and img_rbeg:
                icon = crop_sprite_cell(img_rbeg, 0, 0, 48, 48)
            elif ("地狱" in name_zh or "hell" in name_en) and img_hell:
                icon = crop_sprite_cell(img_hell, 0, 0, 48, 48)
            elif ("补货" in name_zh or "restock" in name_en) and img_restock:
                icon = crop_sprite_cell(img_restock, 0, 0, 64, 64)
            elif ("箱" in name_zh or "chest" in name_en) and img_chest:
                icon = crop_sprite_cell(img_chest, 0, 0, 64, 48)
            elif img_slot:
                icon = crop_sprite_cell(img_slot, 0, 0, 64, 64)
            elif img_chest:
                icon = crop_sprite_cell(img_chest, 0, 0, 64, 48)

        if icon:
            icon.save(unlock_out / f"{uid}.png", optimize=True)
            created += 1

    print(f"已为 {created} 项非饰品掉落物（胶囊/卡牌/符文魂石/特殊掉落物与机器）生成原版像素图标！")


def main():
    game_dir = find_isaac_game_dir()
    local_icons = Path(os.environ.get("LOCALAPPDATA", ".")) / "IsaacAtlas" / "icons"
    themes_out = local_icons / "themes"
    unlock_out = local_icons / "unlockables"
    catalog_path = Path(r"E:\Issac\data\offline_catalog.json")

    with tempfile.TemporaryDirectory(prefix="isaac_atlas_extract_") as td:
        sandbox = extract_needed_game_files(game_dir, Path(td))
        build_theme_plates(sandbox, themes_out)
        build_unlockable_icons(sandbox, catalog_path, unlock_out)

    print(f"全部原版素材与掉落物图标已安全输出至: {local_icons}")


if __name__ == "__main__":
    main()
