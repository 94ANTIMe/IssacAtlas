-- IsaacAtlas Native HUD & Lightweight Run Recorder (v0.5.0)
-- 前置推荐: Mod Config Menu Pure 中文版 (Steam Workshop ID: 2494192799)
-- 极简低开销设计：
-- 1. 渲染回调 MC_POST_RENDER 零 table / KColor / Vector 分配，仅在每秒或状态变动时刷新缓存行；
-- 2. 使用 2x2 纯白像素贴图 + 极简 .anm2 绘制干净的半透明深色长方形卡片与 1px 细边框，固定宽度绝不超屏；
-- 3. 仅在脚本加载时读取一次 save*.dat 与 isaac_atlas_sync.lua；MCM 调参延迟防抖保存，仅保留最近 15 局环形缓存。

local mod = RegisterMod("IsaacAtlas Native HUD", 1)
local game = Game()
local itemConfig = Isaac.GetItemConfig()

local MOD_VERSION = "0.6.0"
local MAX_SAVED_RUNS = 15

--------------------------------------------------------------------------------
-- 极简纯 Lua JSON 编解码器（仅在启动读一次与局末写一次，不参与游戏帧）
--------------------------------------------------------------------------------
local json = {}
local escape_char_map = {
    ["\\"] = "\\\\", ["\""] = "\\\"", ["\b"] = "\\b",
    ["\f"] = "\\f", ["\n"] = "\\n", ["\r"] = "\\r", ["\t"] = "\\t",
}

local function escape_str(s)
    return "\"" .. tostring(s):gsub("[%z\1-\31\\\"]", function(c)
        return escape_char_map[c] or string.format("\\u%04x", c:byte())
    end) .. "\""
end

local function is_array(t)
    local n = #t
    if n == 0 then return false end
    local count = 0
    for _ in pairs(t) do count = count + 1 end
    return count == n
end

local ARRAY_KEYS = {
    runs = true,
    items = true,
    trinkets = true,
    pockets = true,
    floors = true,
    bosses = true,
    visited_rooms = true,
    rooms = true,
    secondary_players = true,
}

local function encode_val(val, force_array)
    local tv = type(val)
    if tv == "nil" then return "null"
    elseif tv == "boolean" then return val and "true" or "false"
    elseif tv == "number" then
        if val ~= val or val == math.huge or val == -math.huge then return "0" end
        if math.floor(val) == val and math.abs(val) < 1e15 then
            return string.format("%.0f", val)
        end
        return string.format("%.3f", val):gsub("0+$", ""):gsub("%.$", "")
    elseif tv == "string" then return escape_str(val)
    elseif tv == "table" then
        if is_array(val) or (force_array and next(val) == nil) then
            local parts = {}
            for i = 1, #val do parts[i] = encode_val(val[i], false) end
            return "[" .. table.concat(parts, ",") .. "]"
        else
            local parts = {}
            for k, v in pairs(val) do
                if type(k) == "string" or type(k) == "number" then
                    local ks = tostring(k)
                    parts[#parts + 1] = escape_str(ks) .. ":" .. encode_val(v, ARRAY_KEYS[ks] == true)
                end
            end
            return "{" .. table.concat(parts, ",") .. "}"
        end
    end
    return "null"
end

function json.encode(val)
    return encode_val(val, false)
end

local function json_decode_internal(str)
    local pos, len = 1, #str
    local function skip_ws()
        local _, e = str:find("^[ \t\r\n]*", pos)
        if e then pos = e + 1 end
    end
    local parse_value
    local function parse_string()
        pos = pos + 1
        local out = {}
        while pos <= len do
            local s, e = str:find("[\"\\]", pos)
            if not s then
                out[#out + 1] = str:sub(pos)
                pos = len + 1
                break
            end
            if s > pos then out[#out + 1] = str:sub(pos, s - 1) end
            local ch = str:sub(s, s)
            if ch == "\"" then
                pos = s + 1
                return table.concat(out)
            else
                local esc = str:sub(s + 1, s + 1)
                if esc == "\"" or esc == "\\" or esc == "/" then out[#out + 1] = esc; pos = s + 2
                elseif esc == "b" then out[#out + 1] = "\b"; pos = s + 2
                elseif esc == "f" then out[#out + 1] = "\f"; pos = s + 2
                elseif esc == "n" then out[#out + 1] = "\n"; pos = s + 2
                elseif esc == "r" then out[#out + 1] = "\r"; pos = s + 2
                elseif esc == "t" then out[#out + 1] = "\t"; pos = s + 2
                elseif esc == "u" then
                    local cp = tonumber(str:sub(s + 2, s + 5), 16)
                    if cp then
                        if cp < 128 then out[#out + 1] = string.char(cp)
                        elseif cp < 2048 then out[#out + 1] = string.char(192 + math.floor(cp / 64), 128 + (cp % 64))
                        else out[#out + 1] = string.char(224 + math.floor(cp / 4096), 128 + (math.floor(cp / 64) % 64), 128 + (cp % 64)) end
                    end
                    pos = s + 6
                else pos = s + 2 end
            end
        end
        return table.concat(out)
    end
    local function parse_number()
        local _, e = str:find("^[%d%.eE%+%-]+", pos)
        if not e then return 0 end
        local n = tonumber(str:sub(pos, e)) or 0
        pos = e + 1
        return n
    end
    local function parse_array()
        pos = pos + 1
        local arr = {}
        skip_ws()
        if str:byte(pos) == 93 then pos = pos + 1; return arr end
        while pos <= len do
            skip_ws()
            arr[#arr + 1] = parse_value()
            skip_ws()
            local b = str:byte(pos)
            if b == 44 then pos = pos + 1
            elseif b == 93 then pos = pos + 1; return arr
            else break end
        end
        return arr
    end
    local function parse_object()
        pos = pos + 1
        local obj = {}
        skip_ws()
        if str:byte(pos) == 125 then pos = pos + 1; return obj end
        while pos <= len do
            skip_ws()
            if str:byte(pos) ~= 34 then break end
            local k = parse_string()
            skip_ws()
            if str:byte(pos) == 58 then pos = pos + 1 end
            skip_ws()
            obj[k] = parse_value()
            skip_ws()
            local b = str:byte(pos)
            if b == 44 then pos = pos + 1
            elseif b == 125 then pos = pos + 1; return obj
            else break end
        end
        return obj
    end
    parse_value = function()
        skip_ws()
        local b = str:byte(pos)
        if b == 34 then return parse_string()
        elseif b == 123 then return parse_object()
        elseif b == 91 then return parse_array()
        elseif b == 116 then pos = pos + 4; return true
        elseif b == 102 then pos = pos + 5; return false
        elseif b == 110 then pos = pos + 4; return nil
        else return parse_number() end
    end
    return parse_value()
end

function json.decode(str)
    if type(str) ~= "string" or #str == 0 then return nil end
    local ok, res = pcall(json_decode_internal, str)
    return ok and res or nil
end

--------------------------------------------------------------------------------
-- 配置与延迟保存（避免 MCM 每按一下滑块就全量序列化 JSON）
--------------------------------------------------------------------------------
local DEFAULT_CONFIG = {
    enabled = true,
    show_timers = true,
    show_missing_marks = true,
    show_pinned_goals = true,
    show_first_collect_toast = true,
    hide_in_boss = false,
    hide_in_combat = false,
    toggle_key = Keyboard.KEY_F8,
    anchor = 1, -- 1: 右下角(推荐), 2: 顶部偏左, 3: 左下角
    offset_x = 0,
    offset_y = 0,
    scale_pct = 85,
    bg_alpha_pct = 62,
    text_alpha_pct = 92,
    record_runs = true,
    record_short_resets = false,
}

local ANCHOR_LABELS = {
    [1] = "右下角 (推荐)",
    [2] = "顶部偏左",
    [3] = "左下角",
}

local persisted = { version = 1, config = {}, runs = {} }
for k, v in pairs(DEFAULT_CONFIG) do persisted.config[k] = v end

local configDirty = false
local dataLoadedOnce = false
local syncLoadedOnce = false

local function load_persisted_once()
    if dataLoadedOnce then return end
    dataLoadedOnce = true
    if mod:HasData() then
        local decoded = json.decode(mod:LoadData())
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
                while #persisted.runs > MAX_SAVED_RUNS do
                    table.remove(persisted.runs, 1)
                end
            end
        end
    end
end

local function flush_persisted_data()
    configDirty = false
    while #persisted.runs > MAX_SAVED_RUNS do
        table.remove(persisted.runs, 1)
    end
    local ok, encoded = pcall(json.encode, persisted)
    if ok and encoded then
        mod:SaveData(encoded)
    end
end

--------------------------------------------------------------------------------
-- 单次加载桌面端同步表（短名缺失红标 + 已收集图鉴 + 置顶目标）
--------------------------------------------------------------------------------
local syncData = {
    synced = false,
    collected = {},
    missing_marks = {},
    pinned = {},
    item_names = {},
}

local SHORT_MARK_MAP = {
    ["妈妈的心脏 / 它还活着！"] = "妈心",
    ["妈妈的心脏"] = "妈心",
    ["以撒（教堂）"] = "以撒",
    ["撒但（阴间）"] = "撒但",
    ["撒旦（阴间）"] = "撒但",
    ["头目车轮战"] = "BR",
    ["???（宝箱）"] = "蓝人",
    ["羔羊（黑暗房间）"] = "羔羊",
    ["超级撒但"] = "超撒",
    ["超级撒旦"] = "超撒",
    ["超级贪婪"] = "贪婪",
    ["精神错乱"] = "百变",
}

local function short_mark_name(raw)
    return SHORT_MARK_MAP[raw] or raw
end

local function load_desktop_sync_once()
    if syncLoadedOnce then return end
    syncLoadedOnce = true
    local ok, tbl = pcall(require, "isaac_atlas_sync")
    if not (ok and type(tbl) == "table") then
        ok, tbl = pcall(include, "isaac_atlas_sync")
    end
    if ok and type(tbl) == "table" then
        syncData.synced = true
        syncData.collected = type(tbl.collected) == "table" and tbl.collected or {}
        syncData.missing_marks = type(tbl.missing_marks) == "table" and tbl.missing_marks or {}
        syncData.pinned = type(tbl.pinned) == "table" and tbl.pinned or {}
        syncData.item_names = type(tbl.item_names) == "table" and tbl.item_names or {}
    end
end

--------------------------------------------------------------------------------
-- 预加载 CJK 字体与 2x2 透明矩形框 Sprite（全预分配对象，渲染零 GC）
--------------------------------------------------------------------------------
local hudFont = Font()
local fontLoaded = false
local fontSupportsCjk = false

local boxSprite = Sprite()
local boxSpriteReady = false

local function ensure_assets_loaded()
    if not fontLoaded then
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
                break
            end
        end
        if not hudFont:IsLoaded() then
            pcall(function() hudFont:Load("font/pftempestasevencondensed.fnt") end)
            fontSupportsCjk = false
        end
    end

    if not boxSpriteReady then
        boxSpriteReady = true
        local ok = pcall(function()
            boxSprite:Load("gfx/ui/atlas_box.anm2", true)
            boxSprite:Play("Idle", true)
        end)
        if not ok then
            boxSpriteReady = false
        end
    end
end

-- 预分配复用颜色与向量，渲染回调里绝不 new 对象
local COL_SHADOW = KColor(0.03, 0.03, 0.04, 0.72)
local COL_TIMER_OK = KColor(0.95, 0.89, 0.70, 0.92)
local COL_TIMER_WARN = KColor(1.0, 0.56, 0.36, 0.92)
local COL_TIMER_DIM = KColor(0.65, 0.65, 0.67, 0.85)
local COL_MARKS = KColor(0.98, 0.78, 0.52, 0.92)
local COL_DONE = KColor(0.50, 0.92, 0.66, 0.92)
local COL_PIN = KColor(0.62, 0.88, 1.0, 0.92)
local COL_MUTED = KColor(0.75, 0.75, 0.78, 0.86)
local COL_TOAST = KColor(1.0, 0.90, 0.42, 0.95)

local SPR_BG_COL = Color(0.05, 0.06, 0.08, 0.62, 0, 0, 0)
local SPR_BORDER_COL = Color(0.86, 0.80, 0.66, 0.36, 0, 0, 0)
local VEC_POS = Vector(0, 0)
local VEC_SCALE = Vector(1, 1)

--------------------------------------------------------------------------------
-- 1Hz HUD 渲染缓存（彻底避免每帧字符串拼接与宽度测算）
--------------------------------------------------------------------------------
local hudCache = {
    last_sec = -1,
    last_ptype = -1,
    dirty = true,
    lines = {},     -- { { text = "...", color = KColor }, ... }
    box_w = 170,
    box_h = 30,
    line_h = 11,
    scale = 0.85,
}

local toastText = nil
local toastFrames = 0
local TOAST_MAX_FRAMES = 210
local prevMcmVisible = false

local function invalidate_hud_cache()
    hudCache.dirty = true
end

local function format_mmss(total_secs)
    local s = total_secs > 0 and math.floor(total_secs) or 0
    return string.format("%02d:%02d", math.floor(s / 60), s % 60)
end

local function get_elapsed_secs()
    local frames = game.TimeCounter or 0
    return frames > 0 and math.floor(frames / 30) or 0
end

local function rebuild_hud_cache(elapsed, ptype)
    local cfg = persisted.config
    local scale = math.max(0.6, math.min(1.3, (cfg.scale_pct or 85) / 100.0))
    local t_alpha = math.max(0.25, math.min(1.0, (cfg.text_alpha_pct or 92) / 100.0))
    local b_alpha = math.max(0.15, math.min(0.92, (cfg.bg_alpha_pct or 62) / 100.0))

    COL_SHADOW.Alpha = t_alpha * 0.72
    COL_TIMER_OK.Alpha = t_alpha
    COL_TIMER_WARN.Alpha = t_alpha
    COL_TIMER_DIM.Alpha = t_alpha * 0.85
    COL_MARKS.Alpha = t_alpha
    COL_DONE.Alpha = t_alpha
    COL_PIN.Alpha = t_alpha
    COL_MUTED.Alpha = t_alpha * 0.88
    SPR_BG_COL.A = b_alpha
    SPR_BORDER_COL.A = math.min(0.65, b_alpha * 0.62)

    local lines = {}

    -- 行 1：BR / HUSH 剩余倒计时
    if cfg.show_timers then
        local br_rem = 1200 - elapsed
        local hush_rem = 1800 - elapsed
        local br_str = br_rem > 0 and ("BR " .. format_mmss(br_rem)) or "BR --:--"
        local hush_str = hush_rem > 0 and ("HUSH " .. format_mmss(hush_rem)) or "HUSH --:--"
        local col = COL_TIMER_OK
        if br_rem > 0 and br_rem <= 180 then
            col = COL_TIMER_WARN
        elseif br_rem <= 0 and hush_rem <= 0 then
            col = COL_TIMER_DIM
        end
        lines[#lines + 1] = { text = br_str .. "  |  " .. hush_str, color = col }
    end

    -- 行 2~3：当前角色缺失困难红标（严格使用 2 字短名，每行最多 6 个，绝不撑破矩形框）
    if cfg.show_missing_marks then
        if syncData.synced then
            local marks = syncData.missing_marks[ptype]
            if type(marks) == "table" and #marks > 0 then
                local row1, row2 = {}, {}
                for i = 1, #marks do
                    local sn = short_mark_name(marks[i])
                    if i <= 6 then
                        row1[#row1 + 1] = sn
                    elseif i <= 12 then
                        row2[#row2 + 1] = sn
                    end
                end
                local pfx = fontSupportsCjk and ("缺标(" .. tostring(#marks) .. ") ") or ("M(" .. tostring(#marks) .. ") ")
                lines[#lines + 1] = { text = pfx .. table.concat(row1, " "), color = COL_MARKS }
                if #row2 > 0 then
                    lines[#lines + 1] = { text = "      " .. table.concat(row2, " "), color = COL_MARKS }
                end
            else
                lines[#lines + 1] = {
                    text = fontSupportsCjk and "红标已全满 ★" or "All Marks Done *",
                    color = COL_DONE,
                }
            end
        else
            lines[#lines + 1] = {
                text = fontSupportsCjk and "未同步存档（桌面端设置页一键同步）" or "Sync save in IsaacAtlas Settings",
                color = COL_MUTED,
            }
        end
    end

    -- 行 4：最多 1 行置顶目标摘要
    if cfg.show_pinned_goals and type(syncData.pinned) == "table" and #syncData.pinned > 0 then
        local first_pin = tostring(syncData.pinned[1])
        if #syncData.pinned > 1 then
            first_pin = first_pin .. " (+" .. tostring(#syncData.pinned - 1) .. ")"
        end
        local tag = fontSupportsCjk and "置顶 " or "Pin "
        lines[#lines + 1] = { text = tag .. first_pin, color = COL_PIN }
    end

    local line_h = math.floor(11.5 * scale + 2.5)
    local max_w = 132
    if hudFont:IsLoaded() then
        for i = 1, #lines do
            local w = hudFont:GetStringWidthUTF8(lines[i].text) * scale
            if w > max_w then max_w = w end
        end
    end
    local pad_x, pad_y = 7, 5
    hudCache.lines = lines
    hudCache.scale = scale
    hudCache.line_h = line_h
    hudCache.box_w = math.min(230, math.ceil(max_w) + pad_x * 2)
    hudCache.box_h = (#lines * line_h) + pad_y * 2
    hudCache.last_sec = elapsed
    hudCache.last_ptype = ptype
    hudCache.dirty = false
end

--------------------------------------------------------------------------------
-- 极轻量对局追踪（零 732 循环，优先 Rep+ MC_POST_ADD_COLLECTIBLE 增量捕获）
--------------------------------------------------------------------------------
local activeRun = nil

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
    if syncData.item_names[item_id] then return syncData.item_names[item_id] end
    local cfg = itemConfig:GetCollectible(item_id)
    return (cfg and cfg.Name and #cfg.Name > 0) and cfg.Name or ("C" .. tostring(item_id))
end

local function resolve_player_index(player)
    if not player then return 0, 0 end
    local target_hash = GetPtrHash and GetPtrHash(player) or nil
    local num_players = game:GetNumPlayers() or 1
    if target_hash then
        for pi = 0, num_players - 1 do
            local pl = Isaac.GetPlayer(pi)
            if pl and GetPtrHash(pl) == target_hash then
                return pi, pl:GetPlayerType() or 0
            end
        end
    end
    local pt = player:GetPlayerType() or 0
    if pt == 20 then return 1, pt end
    return 0, pt
end

local function refresh_floor_deal_status(floor)
    if not floor then return end
    pcall(function()
        local level = game:GetLevel()
        local room = game:GetRoom()
        if room then
            local rt = room:GetType()
            if rt == RoomType.ROOM_DEVIL then
                floor.devil_spawned = true
                floor.devil_visited = true
            elseif rt == RoomType.ROOM_ANGEL then
                floor.angel_spawned = true
                floor.angel_visited = true
            end
            for slot = 0, 7 do
                local door = room:GetDoor(slot)
                if door then
                    if door.TargetRoomType == RoomType.ROOM_DEVIL then
                        floor.devil_spawned = true
                    elseif door.TargetRoomType == RoomType.ROOM_ANGEL then
                        floor.angel_spawned = true
                    end
                end
            end
        end
        if level and level.GetRoomByIdx then
            local devil_idx = (GridRooms and GridRooms.ROOM_DEVIL_IDX) or -1
            local desc = level:GetRoomByIdx(devil_idx)
            if desc and desc.Data then
                local dt = desc.Data.Type
                if dt == RoomType.ROOM_DEVIL then
                    floor.devil_spawned = true
                    if (desc.VisitedCount or 0) > 0 then
                        floor.devil_visited = true
                    end
                elseif dt == RoomType.ROOM_ANGEL then
                    floor.angel_spawned = true
                    if (desc.VisitedCount or 0) > 0 then
                        floor.angel_visited = true
                    end
                end
            end
        end
    end)
end

local function record_current_room_visit()
    if not activeRun then return end
    local floor = activeRun.floors[#activeRun.floors]
    if not floor then return end
    local room = game:GetRoom()
    if not room then return end
    local rt = room:GetType() or 0
    if rt > 1 then
        if not activeRun.floor_room_seen[rt] then
            activeRun.floor_room_seen[rt] = true
            floor.visited_rooms[#floor.visited_rooms + 1] = rt
        end
    end
    refresh_floor_deal_status(floor)
end

local function record_current_floor()
    if not activeRun then return end
    local level = game:GetLevel()
    local stage = level:GetStage()
    local stage_type = level:GetStageType()
    local elapsed = get_elapsed_secs()
    local last = activeRun.floors[#activeRun.floors]
    if last and last.stage == stage and last.stage_type == stage_type and math.abs(elapsed - last.entered_secs) <= 2 then
        record_current_room_visit()
        return
    end
    activeRun.floor_room_seen = {}
    activeRun.floors[#activeRun.floors + 1] = {
        stage = stage,
        stage_type = stage_type,
        floor_name = level:GetName() or "",
        curses = level:GetCurses() or 0,
        entered_secs = elapsed,
        bosses = {},
        visited_rooms = {},
        devil_spawned = false,
        devil_visited = false,
        angel_spawned = false,
        angel_visited = false,
    }
    record_current_room_visit()
end

local function record_collected_item(id, trigger_toast, player_index, player_type)
    if not activeRun or not id or id <= 0 then return end
    local pidx = player_index or 0
    local ptype = player_type or 0
    local seen_key = tostring(pidx) .. ":" .. tostring(id)
    if activeRun.seen_items[seen_key] then return end
    activeRun.seen_items[seen_key] = true

    local cfg = itemConfig:GetCollectible(id)
    local is_active = cfg and (cfg.Type == ItemType.ITEM_ACTIVE) or false
    local first_time = syncData.synced and (not syncData.collected[id]) or false
    local floor_name = #activeRun.floors > 0 and (activeRun.floors[#activeRun.floors].floor_name or "") or ""
    local room = game:GetRoom()
    local rtype = room and (room:GetType() or 0) or 0
    activeRun.items[#activeRun.items + 1] = {
        id = id,
        floor_name = floor_name,
        elapsed_secs = get_elapsed_secs(),
        first_time_collected = first_time,
        is_active = is_active,
        owner_index = pidx,
        owner_player_type = ptype,
        room_type = rtype,
    }
    if first_time then
        syncData.collected[id] = true
        if trigger_toast and persisted.config.show_first_collect_toast then
            toastText = (fontSupportsCjk and "★ 图鉴首亮: " or "* NEW: ") .. resolve_item_name(id)
            toastFrames = TOAST_MAX_FRAMES
        end
    end
end

local function reset_active_run()
    local player = Isaac.GetPlayer(0)
    local seeds = game:GetSeeds()
    activeRun = {
        seed = seeds and seeds:GetStartSeedString() or "UNKNOWN",
        player_type = player and player:GetPlayerType() or 0,
        difficulty = game.Difficulty or 0,
        recorded = false,
        last_damage_source = "",
        last_boss_name = "",
        seen_items = {},
        items = {},
        floors = {},
        floor_room_seen = {},
        boss_seen_in_room = {},
    }
    record_current_floor()
    -- 仅捕获各角色初始自带主动道具，不在开局扫 732 项
    local num_players = game:GetNumPlayers() or 1
    for pi = 0, num_players - 1 do
        local pl = Isaac.GetPlayer(pi)
        if pl then
            local pt = pl:GetPlayerType() or 0
            for slot = 0, 1 do
                local aid = pl:GetActiveItem(slot)
                if aid and aid > 0 then record_collected_item(aid, false, pi, pt) end
            end
        end
    end
    invalidate_hud_cache()
end

local function capture_final_items_if_missed()
    -- 仅在局末结算这一瞬间执行一次补漏扫描，覆盖全部角色（含雅各与以扫的副角色红钥匙等道具）
    if not activeRun then return end
    local num_players = game:GetNumPlayers() or 1
    local max_id = itemConfig:GetCollectibles().Size - 1
    if max_id < 732 then max_id = 732 end
    for pi = 0, num_players - 1 do
        local pl = Isaac.GetPlayer(pi)
        if pl then
            local pt = pl:GetPlayerType() or 0
            for id = 1, max_id do
                local seen_key = tostring(pi) .. ":" .. tostring(id)
                if not activeRun.seen_items[seen_key] and pl:HasCollectible(id, true) then
                    record_collected_item(id, false, pi, pt)
                end
            end
        end
    end
end

local function capture_stats_snapshot(player)
    local level = game:GetLevel()
    local tears_per_sec = (player.MaxFireDelay and player.MaxFireDelay > -1) and (30.0 / (player.MaxFireDelay + 1.0)) or 0
    local devil_pct, angel_pct, planetarium_pct = 0.0, 0.0, nil
    pcall(function()
        local room = game:GetRoom()
        local raw_deal = math.max(0, math.min(1, room and room:GetDevilRoomChance() or 0))
        local raw_angel = math.max(0, math.min(1, level and level:GetAngelRoomChance() or 0))
        if raw_angel > 0 and raw_deal > 0 then
            angel_pct = raw_deal * raw_angel * 100.0
            devil_pct = raw_deal * (1.0 - raw_angel) * 100.0
        else
            devil_pct = raw_deal * 100.0
        end
        if level and level.GetPlanetariumChance then
            planetarium_pct = math.max(0.0, math.min(100.0, level:GetPlanetariumChance() * 100.0))
        end
    end)
    return {
        speed = player.MoveSpeed or 1.0,
        tears = tears_per_sec,
        damage = player.Damage or 3.5,
        range = (player.TearRange or 0) / 40.0,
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

local function capture_secondary_players()
    local out = {}
    local num_players = game:GetNumPlayers() or 1
    for pi = 1, num_players - 1 do
        local pl = Isaac.GetPlayer(pi)
        if pl then
            local pt = pl:GetPlayerType() or 0
            local is_sub = false
            pcall(function()
                if pl.IsSubPlayer then is_sub = pl:IsSubPlayer() end
            end)
            -- 始终保留以扫 (20) / 堕化遗骸灵魂 (40) 或任意真实双人副角色
            if pt == 20 or pt == 40 or not is_sub then
                local pname = (pt == 20 and "以扫")
                    or (pt == 40 and "堕化遗骸·灵魂")
                    or (pl.GetName and pl:GetName())
                    or ("P" .. tostring(pi + 1))
                out[#out + 1] = {
                    player_index = pi,
                    player_type = pt,
                    name = pname,
                    stats = capture_stats_snapshot(pl),
                }
            end
        end
    end
    return out
end

local function capture_trinkets()
    local out = {}
    local seen = {}
    local num_players = game:GetNumPlayers() or 1
    for pi = 0, num_players - 1 do
        local pl = Isaac.GetPlayer(pi)
        if pl then
            local pt = pl:GetPlayerType() or 0
            for slot = 0, 1 do
                local tid = pl:GetTrinket(slot)
                local key = tostring(pi) .. ":" .. tostring(tid)
                if tid and tid > 0 and not seen[key] then
                    seen[key] = true
                    local golden = tid >= 32768
                    local base_id = golden and (tid - 32768) or tid
                    local cfg = itemConfig:GetTrinket(base_id)
                    out[#out + 1] = {
                        id = base_id,
                        name = cfg and cfg.Name or ("T" .. tostring(base_id)),
                        golden = golden,
                        owner_index = pi,
                        owner_player_type = pt,
                    }
                end
            end
        end
    end
    return out
end

local function capture_pockets()
    local out = {}
    local num_players = game:GetNumPlayers() or 1
    for pi = 0, num_players - 1 do
        local pl = Isaac.GetPlayer(pi)
        if pl then
            local pt = pl:GetPlayerType() or 0
            local pfx = ""
            if pt == 20 then
                pfx = "[以扫] "
            elseif pi > 0 then
                pfx = "[P" .. tostring(pi + 1) .. "] "
            end
            for slot = 0, 3 do
                local ok_c, cid = pcall(function() return pl:GetCard(slot) end)
                if ok_c and cid and cid > 0 then
                    local cfg = itemConfig:GetCard(cid)
                    out[#out + 1] = pfx .. (cfg and cfg.Name or ("Card #" .. tostring(cid)))
                else
                    local ok_p, pcol = pcall(function() return pl:GetPill(slot) end)
                    if ok_p and pcol and pcol > 0 then
                        local peff = game:GetItemPool():GetPillEffect(pcol, pl)
                        local cfg = itemConfig:GetPillEffect(peff)
                        out[#out + 1] = pfx .. (cfg and cfg.Name or ("Pill #" .. tostring(peff)))
                    end
                end
            end
        end
    end
    return out
end

local function finalize_and_record_run(outcome_kind)
    if not persisted.config.record_runs or not activeRun or activeRun.recorded then return end
    local duration = get_elapsed_secs()
    if outcome_kind == "reset" and (not persisted.config.record_short_resets) and duration < 120 then
        activeRun.recorded = true
        return
    end
    local player = Isaac.GetPlayer(0)
    if not player then return end
    if #activeRun.floors > 0 then
        refresh_floor_deal_status(activeRun.floors[#activeRun.floors])
    end
    capture_final_items_if_missed()

    local payload = {
        seed = activeRun.seed,
        player_type = player:GetPlayerType(),
        difficulty = game.Difficulty or activeRun.difficulty or 0,
        outcome = outcome_kind,
        killed_by = activeRun.last_damage_source or "",
        ending = activeRun.last_boss_name or "",
        duration_secs = duration,
        frame_count = game:GetFrameCount() or 0,
        stats = capture_stats_snapshot(player),
        secondary_players = capture_secondary_players(),
        items = activeRun.items,
        trinkets = capture_trinkets(),
        pockets = capture_pockets(),
        floors = activeRun.floors,
    }
    activeRun.recorded = true
    persisted.runs[#persisted.runs + 1] = payload
    local ok, single_json = pcall(json.encode, payload)
    flush_persisted_data()
    if ok and single_json then
        Isaac.DebugString("ISAAC_ATLAS_RUN:" .. single_json)
    end
end

--------------------------------------------------------------------------------
-- 极简事件回调
--------------------------------------------------------------------------------
mod:AddCallback(ModCallbacks.MC_POST_GAME_STARTED, function(_, isContinued)
    load_persisted_once()
    load_desktop_sync_once()
    ensure_assets_loaded()
    if not isContinued or not activeRun then
        reset_active_run()
    else
        invalidate_hud_cache()
    end
end)

mod:AddCallback(ModCallbacks.MC_POST_NEW_LEVEL, function()
    if not activeRun then reset_active_run(); return end
    activeRun.boss_seen_in_room = {}
    record_current_floor()
    invalidate_hud_cache()
end)

mod:AddCallback(ModCallbacks.MC_POST_NEW_ROOM, function()
    if activeRun then
        activeRun.boss_seen_in_room = {}
        record_current_room_visit()
    end
end)

-- Repentance+ 原生增量拾取回调（0 轮询、0 732 循环，覆盖主副角色如雅各与以扫，并区分归属与房间！）
if ModCallbacks.MC_POST_ADD_COLLECTIBLE then
    mod:AddCallback(ModCallbacks.MC_POST_ADD_COLLECTIBLE, function(_, collectibleType, charge, firstTime, slot, varData, player)
        if not activeRun then return end
        local pidx, ptype = resolve_player_index(player)
        record_collected_item(collectibleType, true, pidx, ptype)
    end)
end

mod:AddCallback(ModCallbacks.MC_ENTITY_TAKE_DMG, function(_, entity, amount, flags, source)
    if not activeRun or not entity then return end
    if source and source.Type and source.Type > 0 then
        activeRun.last_damage_source = string.format("%d.%d.%d", source.Type, source.Variant or 0, source.Entity and source.Entity.SubType or 0)
    end
end, EntityType.ENTITY_PLAYER)

mod:AddCallback(ModCallbacks.MC_POST_NPC_DEATH, function(_, npc)
    if not activeRun or not npc or not npc:IsBoss() then return end
    local floor = activeRun.floors[#activeRun.floors]
    if not floor then
        record_current_floor()
        floor = activeRun.floors[#activeRun.floors]
    end
    if not floor then return end
    local key = string.format("%d.%d", npc.Type, npc.Variant)
    if activeRun.boss_seen_in_room[key] then return end
    activeRun.boss_seen_in_room[key] = true
    floor.bosses[#floor.bosses + 1] = {
        entity_type = npc.Type,
        variant = npc.Variant,
        sub_type = npc.SubType or 0,
        killed_secs = get_elapsed_secs(),
    }
    activeRun.last_boss_name = key
    refresh_floor_deal_status(floor)
end)

mod:AddCallback(ModCallbacks.MC_PRE_SPAWN_CLEAN_AWARD, function()
    if activeRun and #activeRun.floors > 0 then
        refresh_floor_deal_status(activeRun.floors[#activeRun.floors])
    end
end)

mod:AddCallback(ModCallbacks.MC_POST_GAME_END, function(_, isGameOver)
    finalize_and_record_run(isGameOver and "defeat" or "victory")
end)

mod:AddCallback(ModCallbacks.MC_PRE_GAME_EXIT, function(_, shouldSave)
    if not shouldSave then
        finalize_and_record_run("reset")
    end
    if configDirty then
        flush_persisted_data()
    end
end)

--------------------------------------------------------------------------------
-- 半透明长方形卡片绘制（5 次极轻量 Sprite 绘制 + 缓存文本行，零 GC 压力）
--------------------------------------------------------------------------------
local function draw_translucent_card(x, y, w, h)
    if not boxSpriteReady then return end
    -- 背景填充（2x2 像素贴图，Scale = (w/2, h/2)）
    boxSprite.Color = SPR_BG_COL
    VEC_SCALE.X = w * 0.5; VEC_SCALE.Y = h * 0.5
    boxSprite.Scale = VEC_SCALE
    VEC_POS.X = x; VEC_POS.Y = y
    boxSprite:Render(VEC_POS)

    -- 四边 1px 细边框
    boxSprite.Color = SPR_BORDER_COL
    -- 上边
    VEC_SCALE.X = w * 0.5; VEC_SCALE.Y = 0.5
    boxSprite.Scale = VEC_SCALE
    VEC_POS.X = x; VEC_POS.Y = y
    boxSprite:Render(VEC_POS)
    -- 下边
    VEC_POS.X = x; VEC_POS.Y = y + h - 1
    boxSprite:Render(VEC_POS)
    -- 左边
    VEC_SCALE.X = 0.5; VEC_SCALE.Y = h * 0.5
    boxSprite.Scale = VEC_SCALE
    VEC_POS.X = x; VEC_POS.Y = y
    boxSprite:Render(VEC_POS)
    -- 右边
    VEC_POS.X = x + w - 1; VEC_POS.Y = y
    boxSprite:Render(VEC_POS)
end

mod:AddCallback(ModCallbacks.MC_POST_RENDER, function()
    -- MCM 关闭瞬间一次性落盘配置改动，避免拖动滑块时反复写磁盘
    local mcmVis = ModConfigMenu and ModConfigMenu.IsVisible or false
    if prevMcmVisible and not mcmVis and configDirty then
        flush_persisted_data()
    end
    prevMcmVisible = mcmVis
    if mcmVis then return end

    local cfg = persisted.config

    -- 游戏内快捷显隐热键（默认 F8）：直接持久化到 enabled，重启后保持关闭/开启状态
    if cfg.toggle_key and cfg.toggle_key > 0 and Input.IsButtonTriggered(cfg.toggle_key, 0) then
        cfg.enabled = not cfg.enabled
        invalidate_hud_cache()
        flush_persisted_data()
    end
    if not cfg.enabled then return end

    local hud = game:GetHUD()
    if hud and not hud:IsVisible() then return end

    ensure_assets_loaded()
    if not hudFont:IsLoaded() then return end

    local room = game:GetRoom()
    if room then
        if cfg.hide_in_boss and room:GetType() == RoomType.ROOM_BOSS and not room:IsClear() then
            return
        end
        if cfg.hide_in_combat and not room:IsClear() then
            return
        end
    end

    local elapsed = get_elapsed_secs()
    local player = Isaac.GetPlayer(0)
    local ptype = player and player:GetPlayerType() or 0
    if hudCache.dirty or elapsed ~= hudCache.last_sec or ptype ~= hudCache.last_ptype then
        rebuild_hud_cache(elapsed, ptype)
    end

    local lines = hudCache.lines
    if #lines == 0 then return end

    local sw = Isaac.GetScreenWidth()
    local sh = Isaac.GetScreenHeight()
    local margin = (Options.HUDOffset or 0) * 12.0
    local bw, bh = hudCache.box_w, hudCache.box_h

    local x, y
    if cfg.anchor == 2 then
        -- 顶部偏左（避开顶部计时器与左上角血条）
        x = math.floor(sw * 0.25)
        y = math.floor(8 + margin * 0.6)
    elseif cfg.anchor == 3 then
        -- 左下角
        x = math.floor(14 + margin)
        y = math.floor(sh - bh - 14 - margin)
    else
        -- 默认：右下角（紧贴右下安全区，绝不超屏）
        x = math.floor(sw - bw - 14 - margin)
        y = math.floor(sh - bh - 14 - margin)
    end

    -- 叠加用户微调偏移后严格钳制在屏幕安全范围内，杜绝任何文字截断出屏！
    x = math.max(6, math.min(sw - bw - 6, x + (cfg.offset_x or 0)))
    y = math.max(6, math.min(sh - bh - 6, y + (cfg.offset_y or 0)))

    draw_translucent_card(x, y, bw, bh)

    local sc = hudCache.scale
    local lh = hudCache.line_h
    local tx = x + 7
    local ty = y + 5
    for i = 1, #lines do
        local ln = lines[i]
        local ly = ty + (i - 1) * lh
        hudFont:DrawStringScaledUTF8(ln.text, tx + 1, ly + 1, sc, sc, COL_SHADOW, 0, false)
        hudFont:DrawStringScaledUTF8(ln.text, tx, ly, sc, sc, ln.color, 0, false)
    end

    -- 图鉴首亮极简飘字（零 table 分配）
    if toastFrames > 0 and toastText then
        toastFrames = toastFrames - 1
        local p = 1.0 - (toastFrames / TOAST_MAX_FRAMES)
        local a = p < 0.12 and (p / 0.12) or (p > 0.78 and ((1.0 - p) / 0.22) or 1.0)
        COL_TOAST.Alpha = math.max(0.0, math.min(1.0, a))
        COL_SHADOW.Alpha = COL_TOAST.Alpha * 0.72
        local tsc = sc * 1.08
        local tw = hudFont:GetStringWidthUTF8(toastText) * tsc
        local ttx = math.floor((sw - tw) * 0.5)
        local tty = math.floor(sh * 0.15 - p * 6)
        hudFont:DrawStringScaledUTF8(toastText, ttx + 1, tty + 1, tsc, tsc, COL_SHADOW, 0, false)
        hudFont:DrawStringScaledUTF8(toastText, ttx, tty, tsc, tsc, COL_TOAST, 0, false)
        if toastFrames <= 0 then toastText = nil end
    end
end)

--------------------------------------------------------------------------------
-- 原生接入 Mod Config Menu Pure 中文版 (Steam ID: 2494192799)
--------------------------------------------------------------------------------
local function mark_cfg_dirty()
    configDirty = true
    invalidate_hud_cache()
end

local function save_cfg_immediately()
    invalidate_hud_cache()
    flush_persisted_data()
end

local function register_mcm()
    if not ModConfigMenu then return end
    local CAT = "IsaacAtlas"
    local SUB_HUD = "HUD 卡片"
    local SUB_REC = "对局记录"

    ModConfigMenu.UpdateCategory(CAT, {
        Info = {
            "IsaacAtlas 超轻量半透明原生 HUD (v" .. MOD_VERSION .. ")",
            "关闭本菜单时自动保存配置，调整过程零卡顿",
        }
    })

    ModConfigMenu.AddTitle(CAT, SUB_HUD, "半透明长方形 HUD 卡片")

    ModConfigMenu.AddSetting(CAT, SUB_HUD, {
        Type = ModConfigMenu.OptionType.BOOLEAN,
        CurrentSetting = function() return persisted.config.enabled end,
        Display = function() return "启用原生 HUD: " .. (persisted.config.enabled and "开启" or "关闭") end,
        OnChange = function(v) persisted.config.enabled = v; save_cfg_immediately() end,
        Info = { "控制游戏内透明长方形 HUD 卡片的总开关（修改立即保存，重启游戏后保持状态）" },
    })

    ModConfigMenu.AddSetting(CAT, SUB_HUD, {
        Type = ModConfigMenu.OptionType.KEYBIND_KEYBOARD,
        CurrentSetting = function() return persisted.config.toggle_key end,
        Display = function()
            local kname = (InputHelper and InputHelper.KeyboardToString and InputHelper.KeyboardToString[persisted.config.toggle_key]) or tostring(persisted.config.toggle_key)
            return "快捷显隐热键: " .. kname
        end,
        OnChange = function(v) persisted.config.toggle_key = v or Keyboard.KEY_F8; mark_cfg_dirty() end,
        PopupGfx = ModConfigMenu.PopupGfx and ModConfigMenu.PopupGfx.WIDE_SMALL or nil,
        PopupWidth = 280,
        Popup = function() return "请按下想要绑定的显隐快捷键（默认 F8）" end,
        Info = { "局内一键快速隐藏/显示透明 HUD 卡片" },
    })

    ModConfigMenu.AddSetting(CAT, SUB_HUD, {
        Type = ModConfigMenu.OptionType.BOOLEAN,
        CurrentSetting = function() return persisted.config.show_timers end,
        Display = function() return "显示 BR / HUSH 倒计时: " .. (persisted.config.show_timers and "开启" or "关闭") end,
        OnChange = function(v) persisted.config.show_timers = v; mark_cfg_dirty() end,
        Info = { "显示 20:00 头目车轮战与 30:00 死寂倒计时" },
    })

    ModConfigMenu.AddSetting(CAT, SUB_HUD, {
        Type = ModConfigMenu.OptionType.BOOLEAN,
        CurrentSetting = function() return persisted.config.show_missing_marks end,
        Display = function() return "显示缺失红标短名: " .. (persisted.config.show_missing_marks and "开启" or "关闭") end,
        OnChange = function(v) persisted.config.show_missing_marks = v; mark_cfg_dirty() end,
        Info = { "在矩形卡片内紧凑展示当前角色尚未完成的困难红标" },
    })

    ModConfigMenu.AddSetting(CAT, SUB_HUD, {
        Type = ModConfigMenu.OptionType.BOOLEAN,
        CurrentSetting = function() return persisted.config.show_pinned_goals end,
        Display = function() return "显示置顶目标 (最多1行): " .. (persisted.config.show_pinned_goals and "开启" or "关闭") end,
        OnChange = function(v) persisted.config.show_pinned_goals = v; mark_cfg_dirty() end,
        Info = { "展示桌面端目标反查向导置顶的首要目标" },
    })

    ModConfigMenu.AddSetting(CAT, SUB_HUD, {
        Type = ModConfigMenu.OptionType.BOOLEAN,
        CurrentSetting = function() return persisted.config.hide_in_boss end,
        Display = function() return "进 Boss 房自动隐藏: " .. (persisted.config.hide_in_boss and "开启" or "关闭") end,
        OnChange = function(v) persisted.config.hide_in_boss = v; mark_cfg_dirty() end,
        Info = { "Boss 战期间自动隐藏卡片，清房后立即恢复显示" },
    })

    ModConfigMenu.AddSetting(CAT, SUB_HUD, {
        Type = ModConfigMenu.OptionType.BOOLEAN,
        CurrentSetting = function() return persisted.config.hide_in_combat end,
        Display = function() return "所有战斗中自动隐藏: " .. (persisted.config.hide_in_combat and "开启" or "关闭") end,
        OnChange = function(v) persisted.config.hide_in_combat = v; mark_cfg_dirty() end,
        Info = { "任意未清理房间内隐藏，清房后立即显示" },
    })

    ModConfigMenu.AddSpace(CAT, SUB_HUD)

    ModConfigMenu.AddSetting(CAT, SUB_HUD, {
        Type = ModConfigMenu.OptionType.NUMBER,
        CurrentSetting = function() return persisted.config.anchor end,
        Minimum = 1, Maximum = 3,
        Display = function() return "停靠位置: " .. (ANCHOR_LABELS[persisted.config.anchor] or "右下角") end,
        OnChange = function(v) persisted.config.anchor = v; mark_cfg_dirty() end,
        Info = { "选择矩形卡片的默认停靠角落（自动钳制不超屏）" },
    })

    ModConfigMenu.AddSetting(CAT, SUB_HUD, {
        Type = ModConfigMenu.OptionType.NUMBER,
        CurrentSetting = function() return persisted.config.offset_x end,
        Minimum = -300, Maximum = 300, ModifyBy = 4,
        Display = function() return "水平偏移 X: " .. tostring(persisted.config.offset_x) end,
        OnChange = function(v) persisted.config.offset_x = v; mark_cfg_dirty() end,
    })

    ModConfigMenu.AddSetting(CAT, SUB_HUD, {
        Type = ModConfigMenu.OptionType.NUMBER,
        CurrentSetting = function() return persisted.config.offset_y end,
        Minimum = -200, Maximum = 200, ModifyBy = 4,
        Display = function() return "垂直偏移 Y: " .. tostring(persisted.config.offset_y) end,
        OnChange = function(v) persisted.config.offset_y = v; mark_cfg_dirty() end,
    })

    ModConfigMenu.AddSetting(CAT, SUB_HUD, {
        Type = ModConfigMenu.OptionType.NUMBER,
        CurrentSetting = function() return persisted.config.scale_pct end,
        Minimum = 60, Maximum = 130, ModifyBy = 5,
        Display = function() return "卡片文字缩放: " .. tostring(persisted.config.scale_pct) .. "%" end,
        OnChange = function(v) persisted.config.scale_pct = v; mark_cfg_dirty() end,
    })

    ModConfigMenu.AddSetting(CAT, SUB_HUD, {
        Type = ModConfigMenu.OptionType.NUMBER,
        CurrentSetting = function() return persisted.config.bg_alpha_pct end,
        Minimum = 15, Maximum = 90, ModifyBy = 5,
        Display = function() return "卡片背景透明度: " .. tostring(persisted.config.bg_alpha_pct) .. "%" end,
        OnChange = function(v) persisted.config.bg_alpha_pct = v; mark_cfg_dirty() end,
    })

    -- 子页 2：对局记录
    ModConfigMenu.AddTitle(CAT, SUB_REC, "局末全数值战史记录（轻量版）")

    ModConfigMenu.AddSetting(CAT, SUB_REC, {
        Type = ModConfigMenu.OptionType.BOOLEAN,
        CurrentSetting = function() return persisted.config.record_runs end,
        Display = function() return "每局结束自动记录战史: " .. (persisted.config.record_runs and "开启" or "关闭") end,
        OnChange = function(v) persisted.config.record_runs = v; mark_cfg_dirty() end,
        Info = { "仅在局末结算瞬间采集最终数值、道具、楼层与 Boss，零局内负担" },
    })

    ModConfigMenu.AddSetting(CAT, SUB_REC, {
        Type = ModConfigMenu.OptionType.BOOLEAN,
        CurrentSetting = function() return persisted.config.record_short_resets end,
        Display = function() return "记录 <2 分钟快速 R 重开: " .. (persisted.config.record_short_resets and "开启" or "关闭") end,
        OnChange = function(v) persisted.config.record_short_resets = v; mark_cfg_dirty() end,
    })

    ModConfigMenu.AddText(CAT, SUB_REC, function()
        return "Mod 轻量缓存: " .. tostring(#persisted.runs) .. " / " .. tostring(MAX_SAVED_RUNS) .. " 局 (桌面端持久化 500 局)"
    end)

    ModConfigMenu.AddText(CAT, SUB_REC, function()
        return syncData.synced and "存档缺口同步状态: 已同步 ✓" or "存档缺口同步状态: 未同步（桌面端设置页一键同步）"
    end)
end

load_persisted_once()
load_desktop_sync_once()
register_mcm()
