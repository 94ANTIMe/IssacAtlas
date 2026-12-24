-- IsaacAtlas 版本化公开资料库 SQLite Schema
-- 重要隐私约束：本数据库仅保存公开游戏资料与来源记录，严禁写入任何玩家存档、Steam ID 或通关进度。

PRAGMA foreign_keys = ON;

CREATE TABLE IF NOT EXISTS catalog_meta (
    id                  INTEGER PRIMARY KEY CHECK (id = 1),
    schema_version      INTEGER NOT NULL,
    game_version        TEXT NOT NULL,          -- 'repentance' | 'repentance_plus'
    data_version        TEXT NOT NULL,          -- e.g. '2026-12-24-seed.1'
    completeness        TEXT NOT NULL,          -- 'seed_verified_partial' | 'full_synced'
    source_summary      TEXT NOT NULL,
    updated_at          TEXT NOT NULL,
    item_count          INTEGER NOT NULL,
    character_count     INTEGER NOT NULL,
    achievement_count   INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS items (
    id                  INTEGER PRIMARY KEY,    -- Collectible ID (e.g. 562)
    name_zh             TEXT NOT NULL,
    name_en             TEXT NOT NULL,
    item_type           TEXT NOT NULL,          -- 'passive' | 'active' | 'familiar' | 'unknown'
    quality_rep         INTEGER,                -- 0..4 or NULL (unknown)
    quality_rep_plus    INTEGER,                -- 0..4 or NULL (unknown)
    effect_zh           TEXT NOT NULL,
    pools_json          TEXT NOT NULL,          -- JSON array of pool names
    achievement_id      INTEGER,                -- NULL if default unlocked or unknown
    default_unlocked    INTEGER NOT NULL,       -- 0 | 1
    unlock_method_zh    TEXT NOT NULL,
    unlock_category     TEXT NOT NULL,          -- 'default' | 'completion_mark' | 'challenge' | 'milestone' | 'other' | 'unknown'
    icon_filename       TEXT,                   -- relative filename under local resources/gfx/items
    huiji_page          TEXT,
    verification_status TEXT NOT NULL,          -- 'verified' | 'pending_verification'
    verification_note   TEXT NOT NULL,
    sources_json        TEXT NOT NULL           -- JSON array of SourceRef
);

CREATE TABLE IF NOT EXISTS achievements (
    id                  INTEGER PRIMARY KEY,    -- Achievement / Secret ID (e.g. 433)
    name_zh             TEXT NOT NULL,
    name_en             TEXT,
    unlock_method_zh    TEXT NOT NULL,
    reward_kind         TEXT NOT NULL,          -- 'item' | 'character' | 'trinket' | 'card' | 'pill' | 'baby' | 'other'
    reward_ref_id       INTEGER,
    character_id        INTEGER,
    mark_kind           TEXT,                   -- e.g. 'boss_rush', 'beast', 'mother', ...
    is_hard_only        INTEGER NOT NULL DEFAULT 0,
    verification_status TEXT NOT NULL,
    sources_json        TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS characters (
    id                      INTEGER PRIMARY KEY, -- Internal character index 0..33
    name_zh                 TEXT NOT NULL,
    name_en                 TEXT NOT NULL,
    is_tainted              INTEGER NOT NULL,    -- 0 | 1
    unlock_achievement_id   INTEGER,             -- NULL if default unlocked (Isaac) or unverified
    unlock_method_zh        TEXT NOT NULL,
    verification_status     TEXT NOT NULL,
    sources_json            TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS completion_mark_rewards (
    character_id            INTEGER NOT NULL,
    mark_kind               TEXT NOT NULL,       -- 'moms_heart' | 'isaac' | 'satan' | 'boss_rush' | 'blue_baby' | 'lamb' | 'mega_satan' | 'greedier' | 'hush' | 'delirium' | 'mother' | 'beast' | 'all_hard'
    achievement_id          INTEGER,
    reward_item_id          INTEGER,
    reward_name_zh          TEXT NOT NULL,
    reward_kind             TEXT NOT NULL,
    verification_status     TEXT NOT NULL,
    sources_json            TEXT NOT NULL,
    PRIMARY KEY (character_id, mark_kind),
    FOREIGN KEY (character_id) REFERENCES characters(id)
);

CREATE INDEX IF NOT EXISTS idx_items_achievement ON items(achievement_id);
CREATE INDEX IF NOT EXISTS idx_items_quality_rep_plus ON items(quality_rep_plus);
CREATE INDEX IF NOT EXISTS idx_items_verification ON items(verification_status);
CREATE INDEX IF NOT EXISTS idx_mark_rewards_item ON completion_mark_rewards(reward_item_id);
