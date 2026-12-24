-- IsaacAtlas Native HUD & Full Run Recorder (v0.4.0)
-- 前置推荐: Mod Config Menu Pure 中文版 (Steam Workshop ID: 2494192799)
-- 纯只读游戏内辅助与局末战史记录，不会修改游戏数值或掉落逻辑。

local mod = RegisterMod("IsaacAtlas Native HUD", 1)
local game = Game()
local itemConfig = Isaac.GetItemConfig()

local MOD_VERSION = "0.4.0"
local MAX_SAVED_RUNS = 100

--------------------------------------------------------------------------------
-- 轻量级纯 Lua JSON 编解码器（无任何外部库依赖，兼容 Lua 5.3）
--------------------------------------------------------------------------------
local json = {}

local escape_char_map = {
    ["\\"] = "\\\\",
    ["\""] = "\\\"",
    ["\b"] = "\\b",
    ["\f"] = "\\f",
    ["\n"] = "\\n",
    ["\r"] = "\\r",
    ["\t"] = "\\t",
}

local function escape_str(s)
    return "\"" .. tostring(s):gsub("[%z\1-\31\\\"]", function(c)
        return escape_char_map[c] or string.format("\\u%04x", c:byte())
    end) .. "\""
end

local function is_array(t)
    if type(t) ~= "table" then return false end
    local max_idx = 0
    local count = 0
    for k, _ in pairs(t) do
        if type(k) ~= "number" or k < 1 or math.floor(k) ~= k then
            return false
        end
        if k > max_idx then max_idx = k end
        count = count + 1
    end
    return count > 0 and max_idx == count
end

function json.encode(val)
    local tv = type(val)
    if tv == "nil" then
        return "null"
    elseif tv == "boolean" then
        return val and "true" or "false"
    elseif tv == "number" then
        if val ~= val or val == math.huge or val == -math.huge then
            return "0"
        end
        if math.floor(val) == val and math.abs(val) < 1e15 then
            return string.format("%.0f", val)
        end
        return string.format("%.4f", val):gsub("0+$", ""):gsub("%.$", "")
    elseif tv == "string" then
        return escape_str(val)
    elseif tv == "table" then
        if is_array(val) then
            local parts = {}
            for i = 1, #val do
                parts[i] = json.encode(val[i])
            end
            return "[" .. table.concat(parts, ",") .. "]"
        else
            local parts = {}
            for k, v in pairs(val) do
                if type(k) == "string" or type(k) == "number" then
                    parts[#parts + 1] = escape_str(tostring(k)) .. ":" .. json.encode(v)
                end
            end
            return "{" .. table.concat(parts, ",") .. "}"
        end
    end
    return "null"
end

local function json_decode_internal(str)
    local pos = 1
    local len = #str

    local function skip_ws()
        while pos <= len do
            local c = str:byte(pos)
            if c == 32 or c == 9 or c == 10 or c == 13 then
                pos = pos + 1
            else
                break
            end
        end
    end

    local parse_value

    local function parse_string()
        pos = pos + 1 -- skip opening "
        local out = {}
        while pos <= len do
            local ch = str:sub(pos, pos)
            if ch == "\"" then
                pos = pos + 1
                return table.concat(out)
            elseif ch == "\\" then
                pos = pos + 1
                local esc = str:sub(pos, pos)
                if esc == "\"" or esc == "\\" or esc == "/" then
                    out[#out + 1] = esc
                elseif esc == "b" then
                    out[#out + 1] = "\b"
                elseif esc == "f" then
                    out[#out + 1] = "\f"
                elseif esc == "n" then
                    out[#out + 1] = "\n"
                elseif esc == "r" then
                    out[#out + 1] = "\r"
                elseif esc == "t" then
                    out[#out + 1] = "\t"
                elseif esc == "u" then
                    local hex = str:sub(pos + 1, pos + 4)
                    local cp = tonumber(hex, 16)
                    if cp then
                        if cp < 128 then
                            out[#out + 1] = string.char(cp)
                        elseif cp < 2048 then
                            out[#out + 1] = string.char(192 + math.floor(cp / 64), 128 + (cp % 64))
                        else
                            out[#out + 1] = string.char(
                                224 + math.floor(cp / 4096),
                                128 + (math.floor(cp / 64) % 64),
                                128 + (cp % 64)
                            )
                        end
                    end
                    pos = pos + 4
                end
                pos = pos + 1
            else
                out[#out + 1] = ch
                pos = pos + 1
            end
        end
        return table.concat(out)
    end

    local function parse_number()
        local start_pos = pos
        while pos <= len do
            local ch = str:sub(pos, pos)
            if ch:match("[%d%.eE%+%-]") then
                pos = pos + 1
            else
                break
            end
        end
        return tonumber(str:sub(start_pos, pos - 1)) or 0
    end

    local function parse_array()
        pos = pos + 1 -- skip [
        local arr = {}
        skip_ws()
        if str:sub(pos, pos) == "]" then
            pos = pos + 1
            return arr
        end
        while pos <= len do
            skip_ws()
            arr[#arr + 1] = parse_value()
            skip_ws()
            local ch = str:sub(pos, pos)
            if ch == "," then
                pos = pos + 1
            elseif ch == "]" then
                pos = pos + 1
                return arr
            else
                break
            end
        end
        return arr
    end

    local function parse_object()
        pos = pos + 1 -- skip {
        local obj = {}
        skip_ws()
        if str:sub(pos, pos) == "}" then
            pos = pos + 1
            return obj
        end
        while pos <= len do
            skip_ws()
            if str:sub(pos, pos) ~= "\"" then break end
            local k = parse_string()
            skip_ws()
            if str:sub(pos, pos) == ":" then pos = pos + 1 end
            skip_ws()
            obj[k] = parse_value()
            skip_ws()
            local ch = str:sub(pos, pos)
            if ch == "," then
                pos = pos + 1
            elseif ch == "}" then
                pos = pos + 1
                return obj
            else
                break
            end
        end
        return obj
    end

    parse_value = function()
        skip_ws()
        local ch = str:sub(pos, pos)
        if ch == "\"" then
            return parse_string()
        elseif ch == "{" then
            return parse_object()
        elseif ch == "[" then
            return parse_array()
        elseif ch == "t" then
            pos = pos + 4
            return true
        elseif ch == "f" then
            pos = pos + 5
            return false
        elseif ch == "n" then
            pos = pos + 4
            return nil
        else
            return parse_number()
        end
    end

    return parse_value()
end

function json.decode(str)
    if type(str) ~= "string" or #str == 0 then return nil end
    local ok, res = pcall(json_decode_internal, str)
    if ok then return res end
    return nil
end

--------------------------------------------------------------------------------
-- 默认配置与持久化（支持 MCM 实时修改 + 战史环形缓存）
--------------------------------------------------------------------------------
local DEFAULT_CONFIG = {
    enabled = true,
    show_missing_marks = true,
    show_timers = true,
    show_pinned_goals = true,
    show_first_collect_toast = true,
    hide_in_combat = false,
    anchor = 1, -- 1: 顶部偏左(推荐), 2: 右下角, 3: 左上角
    offset_x = 0,
    offset_y = 0,
    scale_pct = 85,
    opacity_pct = 88,
    record_runs = true,
    record_short_resets = false,
}

local ANCHOR_LABELS = {
    [1] = "顶部偏左 (推荐)",
    [2] = "右下角",
    [3] = "左上角",
}

local persisted = {
    version = 1,
    config = {},
    runs = {},
}

for k, v in pairs(DEFAULT_CONFIG) do
    persisted.config[k] = v
end

local function load_persisted_data()
    if mod:HasData() then
        local raw = mod:LoadData()
        local decoded = json.decode(raw)
        if type(decoded) == "table" then
            if type(decoded.config) == "table" then
                for k, v in pairs(DEFAULT_CONFIG) do
                    if decoded.config[k] ~= nil then
                        persisted.config[k] = decoded.config[k]
                    else
                        persisted.config[k] = v
                    end
                end
            end
            if type(decoded.runs) == "table" then
                persisted.runs = decoded.runs
            end
        end
    end
end

local function save_persisted_data()
    while #persisted.runs > MAX_SAVED_RUNS do
        table.remove(persisted.runs, 1)
    end
    local ok, encoded = pcall(json.encode, persisted)
    if ok and encoded then
        mod:SaveData(encoded)
    end
end

--------------------------------------------------------------------------------
-- 读取 IsaacAtlas 桌面端同步的存档快照（缺失红标 / 已收集图鉴 / 置顶目标）
--------------------------------------------------------------------------------
local syncData = {
    synced = false,
    collected = {},
    missing_marks = {},
    pinned = {},
    item_names = {},
}

local function load_desktop_sync()
    local ok, tbl = pcall(include, "isaac_atlas_sync")
    if ok and type(tbl) == "table" then
        syncData.synced = true
        syncData.collected = type(tbl.collected) == "table" and tbl.collected or {}
        syncData.missing_marks = type(tbl.missing_marks) == "table" and tbl.missing_marks or {}
        syncData.pinned = type(tbl.pinned) == "table" and tbl.pinned or {}
        syncData.item_names = type(tbl.item_names) == "table" and tbl.item_names or {}
    end
end

--------------------------------------------------------------------------------
-- 原生 CJK 位图字体加载（优先 Rep+ 官中 / MCM 中文像素字，零乱码）
--------------------------------------------------------------------------------
local hudFont = Font()
local fontLoaded = false
local fontSupportsCjk = false

local function ensure_font_loaded()
    if fontLoaded then return end
    fontLoaded = true
    local cjk_candidates = {
        "resources-dlc3.zh/font/teammeatfontextended10.fnt",
        "resources.zh/font/teammeatfontextended10.fnt",
        "font/cjk/lanapixel.fnt",
        "../mods/mod_config_menu_cn_2494192799/resources/mcm_cn_font/fusion-pixel-font/10.fnt",
        "../mods/mod_config_menu_cn_2494192799/resources/mcm_cn_font/teammeatfont10.fnt",
        "../mods/external item descriptions_836319872/resources/font/eid_cn_default.fnt",
    }
    for _, path in ipairs(cjk_candidates) do
        local ok = pcall(function() hudFont:Load(path) end)
        if ok and hudFont:IsLoaded() then
            fontSupportsCjk = true
            return
        end
    end
    pcall(function() hudFont:Load("font/pftempestasevencondensed.fnt") end)
    fontSupportsCjk = false
end

--------------------------------------------------------------------------------
-- 本局实时追踪状态（用于原生 HUD 显示 + 局末完整战史导出）
--------------------------------------------------------------------------------
local activeRun = nil
local toastQueue = {} -- { text = "...", ttl = 180 }

local function get_elapsed_secs()
    local frames = game.TimeCounter or 0
    return math.max(0, math.floor(frames / 30))
end

local function format_mmss(total_secs)
    local s = math.max(0, math.floor(total_secs))
    local m = math.floor(s / 60)
    local r = s % 60
    return string.format("%02d:%02d", m, r)
end

local function count_bits(n)
    local v = math.floor(tonumber(n) or 0)
    local c = 0
    while v > 0 do
        if (v % 2) == 1 then c = c + 1 end
        v = math.floor(v / 2)
    end
    return c
end

local function resolve_item_name(item_id)
    if syncData.item_names[item_id] then
        return syncData.item_names[item_id]
    end
    local cfg = itemConfig:GetCollectible(item_id)
    if cfg and cfg.Name and #cfg.Name > 0 then
        return cfg.Name
    end
    return "C" .. tostring(item_id)
end

local function push_toast(text)
    toastQueue[#toastQueue + 1] = {
        text = text,
        frames_left = 240, -- 4 秒 (60fps)
        max_frames = 240,
    }
end

local function record_current_floor()
    if not activeRun then return end
    local level = game:GetLevel()
    local stage = level:GetStage()
    local stage_type = level:GetStageType()
    local curses = level:GetCurses()
    local floor_name = level:GetName() or ""
    local elapsed = get_elapsed_secs()

    -- 避免同层重复入栈
    local last = activeRun.floors[#activeRun.floors]
    if last and last.stage == stage and last.stage_type == stage_type and math.abs(elapsed - last.entered_secs) <= 2 then
        return
    end

    activeRun.floors[#activeRun.floors + 1] = {
        stage = stage,
        stage_type = stage_type,
        floor_name = floor_name,
        curses = curses,
        entered_secs = elapsed,
        bosses = {},
    }
end

local function scan_player_items(player, trigger_toast)
    if not activeRun or not player then return end
    local max_id = itemConfig:GetCollectibles().Size - 1
    if max_id < 732 then max_id = 732 end
    local current_floor = ""
    if #activeRun.floors > 0 then
        current_floor = activeRun.floors[#activeRun.floors].floor_name or ""
    end
    local elapsed = get_elapsed_secs()

    for id = 1, max_id do
        local cnt = player:GetCollectibleNum(id, true)
        local prev = activeRun.owned_counts[id] or 0
        if cnt > prev then
            activeRun.owned_counts[id] = cnt
            if not activeRun.seen_items[id] then
                activeRun.seen_items[id] = true
                local cfg = itemConfig:GetCollectible(id)
                local is_active = cfg and (cfg.Type == ItemType.ITEM_ACTIVE) or false
                local first_time = syncData.synced and (not syncData.collected[id]) or false
                activeRun.items[#activeRun.items + 1] = {
                    id = id,
                    floor_name = current_floor,
                    elapsed_secs = elapsed,
                    first_time_collected = first_time,
                    is_active = is_active,
                }
                if first_time then
                    activeRun.first_time_count = activeRun.first_time_count + 1
                    syncData.collected[id] = true
                    if trigger_toast and persisted.config.show_first_collect_toast then
                        local name = resolve_item_name(id)
                        push_toast("★ 图鉴首亮: " .. name)
                    end
                end
            end
        end
    end
end

local function reset_active_run()
    local player = Isaac.GetPlayer(0)
    local seeds = game:GetSeeds()
    local seed_str = seeds and seeds:GetStartSeedString() or "UNKNOWN"
    local ptype = player and player:GetPlayerType() or 0
    local diff = game.Difficulty or 0

    activeRun = {
        seed = seed_str,
        player_type = ptype,
        difficulty = diff,
        recorded = false,
        last_damage_source = "",
        last_boss_name = "",
        first_time_count = 0,
        owned_counts = {},
        seen_items = {},
        items = {},
        floors = {},
        boss_seen_in_room = {},
        last_item_total = -1,
    }

    record_current_floor()
    if player then
        scan_player_items(player, false)
        activeRun.last_item_total = player:GetCollectibleCount()
    end
end

local function capture_stats_snapshot(player)
    local level = game:GetLevel()
    local tears_per_sec = 0
    if player.MaxFireDelay and player.MaxFireDelay > -1 then
        tears_per_sec = 30.0 / (player.MaxFireDelay + 1.0)
    end
    local range_val = (player.TearRange or 0) / 40.0

    local devil_pct = 0.0
    local angel_pct = 0.0
    local planetarium_pct = nil

    pcall(function()
        local room = game:GetRoom()
        local raw_deal = room and room:GetDevilRoomChance() or 0
        if raw_deal > 1 then raw_deal = 1 end
        if raw_deal < 0 then raw_deal = 0 end
        local raw_angel = level and level:GetAngelRoomChance() or 0
        if raw_angel > 1 then raw_angel = 1 end
        if raw_angel < 0 then raw_angel = 0 end
        -- Repentance+: 若天使房概率 > 0，则恶魔/天使按比例拆分
        if raw_angel > 0 and raw_deal > 0 then
            angel_pct = raw_deal * raw_angel * 100.0
            devil_pct = raw_deal * (1.0 - raw_angel) * 100.0
        else
            devil_pct = raw_deal * 100.0
            angel_pct = 0.0
        end
    end)

    pcall(function()
        if level and level.GetPlanetariumChance then
            planetarium_pct = math.max(0.0, math.min(100.0, level:GetPlanetariumChance() * 100.0))
        end
    end)

    return {
        speed = player.MoveSpeed or 1.0,
        tears = tears_per_sec,
        damage = player.Damage or 3.5,
        range = range_val,
        shot_speed = player.ShotSpeed or 1.0,
        luck = player.Luck or 0.0,
        devil_chance = devil_pct,
        angel_chance = angel_pct,
        planetarium_chance = planetarium_pct,
        red_hearts = player:GetHearts() or 0,
        max_red_hearts = player:GetMaxHearts() or 0,
        soul_hearts = player:GetSoulHearts() or 0,
        black_hearts = count_bits(player:GetBlackHearts() or 0) * 2,
        bone_hearts = player:GetBoneHearts() or 0,
        rotten_hearts = player:GetRottenHearts() or 0,
        coins = player:GetNumCoins() or 0,
        bombs = player:GetNumBombs() or 0,
        keys = player:GetNumKeys() or 0,
    }
end

local function capture_trinkets(player)
    local out = {}
    for slot = 0, 1 do
        local tid = player:GetTrinket(slot)
        if tid and tid > 0 then
            local golden = tid >= 32768
            local base_id = golden and (tid - 32768) or tid
            local cfg = itemConfig:GetTrinket(base_id)
            out[#out + 1] = {
                id = base_id,
                name = cfg and cfg.Name or ("T" .. tostring(base_id)),
                golden = golden,
            }
        end
    end
    return out
end

local function capture_pockets(player)
    local out = {}
    for slot = 0, 3 do
        local ok_c, cid = pcall(function() return player:GetCard(slot) end)
        if ok_c and cid and cid > 0 then
            local cfg = itemConfig:GetCard(cid)
            out[#out + 1] = cfg and cfg.Name or ("Card #" .. tostring(cid))
        else
            local ok_p, pcol = pcall(function() return player:GetPill(slot) end)
            if ok_p and pcol and pcol > 0 then
                local peff = game:GetItemPool():GetPillEffect(pcol, player)
                local cfg = itemConfig:GetPillEffect(peff)
                out[#out + 1] = cfg and cfg.Name or ("Pill #" .. tostring(peff))
            end
        end
    end
    return out
end

local function finalize_and_record_run(outcome_kind)
    if not persisted.config.record_runs then return end
    if not activeRun or activeRun.recorded then return end

    local duration = get_elapsed_secs()
    if outcome_kind == "reset" and (not persisted.config.record_short_resets) and duration < 120 then
        activeRun.recorded = true
        return
    end

    local player = Isaac.GetPlayer(0)
    if not player then return end
    scan_player_items(player, false)

    -- 也补齐当前持有的主动道具（槽位 0/1）确保不遗漏
    for slot = 0, 1 do
        local aid = player:GetActiveItem(slot)
        if aid and aid > 0 and not activeRun.seen_items[aid] then
            activeRun.seen_items[aid] = true
            activeRun.items[#activeRun.items + 1] = {
                id = aid,
                floor_name = #activeRun.floors > 0 and activeRun.floors[#activeRun.floors].floor_name or "",
                elapsed_secs = duration,
                first_time_collected = false,
                is_active = true,
            }
        end
    end

    local payload = {
        seed = activeRun.seed,
        player_type = player:GetPlayerType(),
        difficulty = game.Difficulty or activeRun.difficulty or 0,
        outcome = outcome_kind, -- "victory" | "defeat" | "reset"
        killed_by = activeRun.last_damage_source or "",
        ending = activeRun.last_boss_name or "",
        duration_secs = duration,
        frame_count = game:GetFrameCount() or 0,
        stats = capture_stats_snapshot(player),
        items = activeRun.items,
        trinkets = capture_trinkets(player),
        pockets = capture_pockets(player),
        floors = activeRun.floors,
    }

    activeRun.recorded = true
    persisted.runs[#persisted.runs + 1] = payload
    save_persisted_data()

    -- 同时输出一行到 log.txt，供正在运行的 IsaacAtlas 桌面端即时捕获
    local ok, encoded = pcall(json.encode, payload)
    if ok and encoded then
        Isaac.DebugString("ISAAC_ATLAS_RUN:" .. encoded)
    end
end

--------------------------------------------------------------------------------
-- 游戏事件回调
--------------------------------------------------------------------------------
mod:AddCallback(ModCallbacks.MC_POST_GAME_STARTED, function(_, isContinued)
    load_persisted_data()
    load_desktop_sync()
    ensure_font_loaded()
    if not isContinued or not activeRun then
        reset_active_run()
    end
end)

mod:AddCallback(ModCallbacks.MC_POST_NEW_LEVEL, function()
    if not activeRun then
        reset_active_run()
        return
    end
    activeRun.boss_seen_in_room = {}
    record_current_floor()
end)

mod:AddCallback(ModCallbacks.MC_POST_NEW_ROOM, function()
    if activeRun then
        activeRun.boss_seen_in_room = {}
    end
end)

mod:AddCallback(ModCallbacks.MC_POST_PEFFECT_UPDATE, function(_, player)
    if not activeRun or not player then return end
    if player.Index ~= Isaac.GetPlayer(0).Index then return end

    local total = player:GetCollectibleCount()
    if total ~= activeRun.last_item_total then
        activeRun.last_item_total = total
        scan_player_items(player, true)
    end
end)

mod:AddCallback(ModCallbacks.MC_ENTITY_TAKE_DMG, function(_, entity, amount, flags, source)
    if not activeRun or not entity then return end
    local player = entity:ToPlayer()
    if not player then return end
    if source and source.Type and source.Type > 0 then
        activeRun.last_damage_source = string.format("%d.%d.%d", source.Type, source.Variant or 0, source.Entity and source.Entity.SubType or 0)
    end
end, EntityType.ENTITY_PLAYER)

mod:AddCallback(ModCallbacks.MC_POST_NPC_DEATH, function(_, npc)
    if not activeRun or not npc then return end
    if not npc:IsBoss() then return end

    local floor = activeRun.floors[#activeRun.floors]
    if not floor then
        record_current_floor()
        floor = activeRun.floors[#activeRun.floors]
    end
    if not floor then return end

    local key = string.format("%d.%d", npc.Type, npc.Variant)
    if activeRun.boss_seen_in_room[key] then
        return
    end
    activeRun.boss_seen_in_room[key] = true

    local elapsed = get_elapsed_secs()
    floor.bosses[#floor.bosses + 1] = {
        entity_type = npc.Type,
        variant = npc.Variant,
        sub_type = npc.SubType or 0,
        killed_secs = elapsed,
    }
    activeRun.last_boss_name = key
end)

mod:AddCallback(ModCallbacks.MC_POST_GAME_END, function(_, isGameOver)
    finalize_and_record_run(isGameOver and "defeat" or "victory")
end)

mod:AddCallback(ModCallbacks.MC_PRE_GAME_EXIT, function(_, shouldSave)
    if not shouldSave then
        finalize_and_record_run("reset")
    else
        save_persisted_data()
    end
end)

--------------------------------------------------------------------------------
-- 游戏内原生 HUD 绘制（紧凑、避让小地图/FoundHUD/ExtraHUD、支持 MCM 热调）
--------------------------------------------------------------------------------
local function draw_shadow_text(text, x, y, scale, r, g, b, a)
    if not hudFont:IsLoaded() then return end
    local shadow = KColor(0.05, 0.04, 0.03, a * 0.78)
    local main_col = KColor(r, g, b, a)
    hudFont:DrawStringScaledUTF8(text, x + 1, y + 1, scale, scale, shadow, 0, false)
    hudFont:DrawStringScaledUTF8(text, x, y, scale, scale, main_col, 0, false)
end

mod:AddCallback(ModCallbacks.MC_POST_RENDER, function()
    local cfg = persisted.config
    if not cfg.enabled then return end

    -- MCM 打开或游戏隐藏 HUD 时自动隐藏，绝不遮挡菜单
    if ModConfigMenu and ModConfigMenu.IsVisible then return end
    local hud = game:GetHUD()
    if hud and not hud:IsVisible() then return end
    if game:IsPaused() and #toastQueue == 0 then
        -- 暂停时仍允许看 HUD，方便查看缺失红标与倒计时
    end

    ensure_font_loaded()
    if not hudFont:IsLoaded() then return end

    local room = game:GetRoom()
    if cfg.hide_in_combat and room and not room:IsClear() then
        return
    end

    local sw = Isaac.GetScreenWidth()
    local sh = Isaac.GetScreenHeight()
    local hud_margin = (Options.HUDOffset or 0) * 12.0
    local scale = math.max(0.55, math.min(1.4, (cfg.scale_pct or 85) / 100.0))
    local alpha = math.max(0.25, math.min(1.0, (cfg.opacity_pct or 88) / 100.0))
    local line_h = math.floor(13 * scale + 2)

    local lines = {}
    local elapsed = get_elapsed_secs()
    local player = Isaac.GetPlayer(0)
    local ptype = player and player:GetPlayerType() or 0

    -- 第 1 行：头目车轮战 (20:00) & 死寂 (30:00) 倒计时
    if cfg.show_timers then
        local br_rem = 1200 - elapsed
        local hush_rem = 1800 - elapsed
        local br_str = br_rem > 0 and ("BR " .. format_mmss(br_rem)) or "BR --:--"
        local hush_str = hush_rem > 0 and ("HUSH " .. format_mmss(hush_rem)) or "HUSH --:--"
        local r, g, b = 0.96, 0.89, 0.68
        if br_rem > 0 and br_rem <= 180 then
            r, g, b = 1.0, 0.56, 0.36
        elseif br_rem <= 0 and hush_rem <= 0 then
            r, g, b = 0.68, 0.66, 0.62
        end
        local prefix = fontSupportsCjk and "时限 " or ""
        lines[#lines + 1] = { text = prefix .. br_str .. "  |  " .. hush_str, r = r, g = g, b = b }
    end

    -- 第 2 行：当前角色缺失困难红标
    if cfg.show_missing_marks then
        local marks = syncData.missing_marks[ptype]
        if syncData.synced then
            if type(marks) == "table" and #marks > 0 then
                local preview = {}
                local limit = math.min(#marks, 6)
                for i = 1, limit do
                    preview[i] = marks[i]
                end
                local tail = (#marks > limit) and (" +" .. tostring(#marks - limit)) or ""
                local label = fontSupportsCjk and ("缺红标(" .. tostring(#marks) .. "): ") or ("Marks(" .. tostring(#marks) .. "): ")
                lines[#lines + 1] = {
                    text = label .. table.concat(preview, " · ") .. tail,
                    r = 1.0, g = 0.72, b = 0.48,
                }
            else
                local done_txt = fontSupportsCjk and "当前角色困难红标已全满 ★" or "All Hard Marks Done *"
                lines[#lines + 1] = { text = done_txt, r = 0.52, g = 0.94, b = 0.68 }
            end
        else
            local hint = fontSupportsCjk and "IsaacAtlas: 请在桌面端点击同步存档缺口" or "IsaacAtlas: Sync save in desktop app"
            lines[#lines + 1] = { text = hint, r = 0.78, g = 0.76, b = 0.72 }
        end
    end

    -- 第 3 行：置顶目标进度摘要
    if cfg.show_pinned_goals and type(syncData.pinned) == "table" and #syncData.pinned > 0 then
        local max_show = math.min(#syncData.pinned, 2)
        for i = 1, max_show do
            local tag = fontSupportsCjk and "置顶: " or "Pin: "
            lines[#lines + 1] = {
                text = tag .. tostring(syncData.pinned[i]),
                r = 0.62, g = 0.88, b = 1.0,
            }
        end
    end

    -- 根据停靠位置计算安全坐标
    local base_x, base_y
    if cfg.anchor == 2 then
        -- 右下角（避开左下 Extra HUD 与顶部小地图）
        base_x = sw - 175 - hud_margin
        base_y = sh - (#lines * line_h) - 18 - hud_margin
    elseif cfg.anchor == 3 then
        -- 左上角血条下方
        base_x = 18 + hud_margin
        base_y = 58 + hud_margin
    else
        -- 默认：顶部居中偏左（Rep+ 画面最干净的空位）
        base_x = math.floor(sw * 0.34)
        base_y = 10 + hud_margin * 0.6
    end

    base_x = base_x + (cfg.offset_x or 0)
    base_y = base_y + (cfg.offset_y or 0)

    for idx, ln in ipairs(lines) do
        draw_shadow_text(ln.text, base_x, base_y + (idx - 1) * line_h, scale, ln.r, ln.g, ln.b, alpha)
    end

    -- 图鉴首亮飘字（顶部居中淡入淡出）
    if #toastQueue > 0 then
        local t = toastQueue[1]
        t.frames_left = t.frames_left - 1
        local progress = 1.0 - (t.frames_left / t.max_frames)
        local t_alpha = 1.0
        if progress < 0.12 then
            t_alpha = progress / 0.12
        elseif progress > 0.78 then
            t_alpha = (1.0 - progress) / 0.22
        end
        t_alpha = math.max(0.0, math.min(1.0, t_alpha))
        local toast_scale = scale * 1.1
        local tw = hudFont:GetStringWidthUTF8(t.text) * toast_scale
        local tx = math.floor((sw - tw) * 0.5)
        local ty = math.floor(sh * 0.16 - progress * 8)
        draw_shadow_text(t.text, tx, ty, toast_scale, 1.0, 0.90, 0.42, t_alpha)
        if t.frames_left <= 0 then
            table.remove(toastQueue, 1)
        end
    end
end)

--------------------------------------------------------------------------------
-- 原生接入 Mod Config Menu Pure 中文版 (Steam ID: 2494192799)
--------------------------------------------------------------------------------
local function register_mcm()
    if not ModConfigMenu then return end

    local CAT = "IsaacAtlas"
    local SUB_HUD = "HUD 显示"
    local SUB_REC = "对局记录"

    ModConfigMenu.UpdateCategory(CAT, {
        Info = {
            "IsaacAtlas 原生 HUD 与对局战史记录 (v" .. MOD_VERSION .. ")",
            "通过本菜单自由调节 HUD 位置、缩放、透明度与局末记录选项",
        }
    })

    -- 子页 1: HUD 显示
    ModConfigMenu.AddTitle(CAT, SUB_HUD, "IsaacAtlas 原生游戏内 HUD")

    ModConfigMenu.AddSetting(CAT, SUB_HUD, {
        Type = ModConfigMenu.OptionType.BOOLEAN,
        CurrentSetting = function() return persisted.config.enabled end,
        Display = function() return "启用原生 HUD: " .. (persisted.config.enabled and "开启" or "关闭") end,
        OnChange = function(v) persisted.config.enabled = v; save_persisted_data() end,
        Info = { "总开关：控制游戏内原生 HUD 的显示与隐藏" },
    })

    ModConfigMenu.AddSetting(CAT, SUB_HUD, {
        Type = ModConfigMenu.OptionType.BOOLEAN,
        CurrentSetting = function() return persisted.config.show_missing_marks end,
        Display = function() return "显示当前角色缺失红标: " .. (persisted.config.show_missing_marks and "开启" or "关闭") end,
        OnChange = function(v) persisted.config.show_missing_marks = v; save_persisted_data() end,
        Info = { "显示桌面端同步的当前角色尚未完成的困难通关标记" },
    })

    ModConfigMenu.AddSetting(CAT, SUB_HUD, {
        Type = ModConfigMenu.OptionType.BOOLEAN,
        CurrentSetting = function() return persisted.config.show_timers end,
        Display = function() return "显示车轮战 / 死寂倒计时: " .. (persisted.config.show_timers and "开启" or "关闭") end,
        OnChange = function(v) persisted.config.show_timers = v; save_persisted_data() end,
        Info = { "实时倒计时 20:00 (头目车轮战) 与 30:00 (死寂)" },
    })

    ModConfigMenu.AddSetting(CAT, SUB_HUD, {
        Type = ModConfigMenu.OptionType.BOOLEAN,
        CurrentSetting = function() return persisted.config.show_pinned_goals end,
        Display = function() return "显示置顶目标进度: " .. (persisted.config.show_pinned_goals and "开启" or "关闭") end,
        OnChange = function(v) persisted.config.show_pinned_goals = v; save_persisted_data() end,
        Info = { "展示你在 IsaacAtlas 目标反查向导中置顶的解锁目标" },
    })

    ModConfigMenu.AddSetting(CAT, SUB_HUD, {
        Type = ModConfigMenu.OptionType.BOOLEAN,
        CurrentSetting = function() return persisted.config.show_first_collect_toast end,
        Display = function() return "图鉴首亮飘字提醒: " .. (persisted.config.show_first_collect_toast and "开启" or "关闭") end,
        OnChange = function(v) persisted.config.show_first_collect_toast = v; save_persisted_data() end,
        Info = { "拾取存档图鉴尚未点亮的新道具时，在屏幕上方飘出金色提示" },
    })

    ModConfigMenu.AddSetting(CAT, SUB_HUD, {
        Type = ModConfigMenu.OptionType.BOOLEAN,
        CurrentSetting = function() return persisted.config.hide_in_combat end,
        Display = function() return "战斗中自动隐藏: " .. (persisted.config.hide_in_combat and "开启" or "关闭") end,
        OnChange = function(v) persisted.config.hide_in_combat = v; save_persisted_data() end,
        Info = { "房间内有敌人时自动隐藏 HUD，清房后立即重新显示" },
    })

    ModConfigMenu.AddSpace(CAT, SUB_HUD)

    ModConfigMenu.AddSetting(CAT, SUB_HUD, {
        Type = ModConfigMenu.OptionType.NUMBER,
        CurrentSetting = function() return persisted.config.anchor end,
        Minimum = 1,
        Maximum = 3,
        Display = function() return "停靠位置: " .. (ANCHOR_LABELS[persisted.config.anchor] or "顶部偏左") end,
        OnChange = function(v) persisted.config.anchor = v; save_persisted_data() end,
        Info = { "选择 HUD 默认停靠区域（避开小地图与 Found HUD）" },
    })

    ModConfigMenu.AddSetting(CAT, SUB_HUD, {
        Type = ModConfigMenu.OptionType.NUMBER,
        CurrentSetting = function() return persisted.config.offset_x end,
        Minimum = -240,
        Maximum = 400,
        ModifyBy = 4,
        Display = function() return "水平偏移 X: " .. tostring(persisted.config.offset_x) end,
        OnChange = function(v) persisted.config.offset_x = v; save_persisted_data() end,
        Info = { "微调 HUD 水平坐标（像素）" },
    })

    ModConfigMenu.AddSetting(CAT, SUB_HUD, {
        Type = ModConfigMenu.OptionType.NUMBER,
        CurrentSetting = function() return persisted.config.offset_y end,
        Minimum = -120,
        Maximum = 240,
        ModifyBy = 4,
        Display = function() return "垂直偏移 Y: " .. tostring(persisted.config.offset_y) end,
        OnChange = function(v) persisted.config.offset_y = v; save_persisted_data() end,
        Info = { "微调 HUD 垂直坐标（像素）" },
    })

    ModConfigMenu.AddSetting(CAT, SUB_HUD, {
        Type = ModConfigMenu.OptionType.NUMBER,
        CurrentSetting = function() return persisted.config.scale_pct end,
        Minimum = 60,
        Maximum = 140,
        ModifyBy = 5,
        Display = function() return "字体缩放: " .. tostring(persisted.config.scale_pct) .. "%" end,
        OnChange = function(v) persisted.config.scale_pct = v; save_persisted_data() end,
        Info = { "调整原生 HUD 文字大小（60% ~ 140%）" },
    })

    ModConfigMenu.AddSetting(CAT, SUB_HUD, {
        Type = ModConfigMenu.OptionType.NUMBER,
        CurrentSetting = function() return persisted.config.opacity_pct end,
        Minimum = 25,
        Maximum = 100,
        ModifyBy = 5,
        Display = function() return "不透明度: " .. tostring(persisted.config.opacity_pct) .. "%" end,
        OnChange = function(v) persisted.config.opacity_pct = v; save_persisted_data() end,
        Info = { "调整原生 HUD 透明度（25% ~ 100%）" },
    })

    -- 子页 2: 对局记录
    ModConfigMenu.AddTitle(CAT, SUB_REC, "局末全数值对局战史记录")

    ModConfigMenu.AddSetting(CAT, SUB_REC, {
        Type = ModConfigMenu.OptionType.BOOLEAN,
        CurrentSetting = function() return persisted.config.record_runs end,
        Display = function() return "每局结束自动记录战史: " .. (persisted.config.record_runs and "开启" or "关闭") end,
        OnChange = function(v) persisted.config.record_runs = v; save_persisted_data() end,
        Info = { "记录结束时的全部属性、道具、饰品、卡牌、经过楼层与击杀 Boss" },
    })

    ModConfigMenu.AddSetting(CAT, SUB_REC, {
        Type = ModConfigMenu.OptionType.BOOLEAN,
        CurrentSetting = function() return persisted.config.record_short_resets end,
        Display = function() return "记录 <2 分钟快速 R 重开: " .. (persisted.config.record_short_resets and "开启" or "关闭") end,
        OnChange = function(v) persisted.config.record_short_resets = v; save_persisted_data() end,
        Info = { "默认关闭：避免刷开局频繁长按 R 污染战史列表" },
    })

    ModConfigMenu.AddText(CAT, SUB_REC, function()
        return "当前缓存对局数: " .. tostring(#persisted.runs) .. " 局 (桌面端自动导入)"
    end)

    ModConfigMenu.AddText(CAT, SUB_REC, function()
        return syncData.synced and "存档缺口同步状态: 已同步 ✓" or "存档缺口同步状态: 未同步 (请在桌面端同步)"
    end)
end

-- 启动时立即加载配置、同步文件与 MCM 菜单
load_persisted_data()
load_desktop_sync()
register_mcm()
