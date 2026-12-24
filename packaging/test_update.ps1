# packaging/update.ps1 离线模拟响应测试（兼容 Windows PowerShell 5.1 / UTF-8 BOM）
# 严格约束：不联网、不读取真实存档、不修改项目现有 data/offline_catalog.json。

$ErrorActionPreference = "Stop"

try {
    [Console]::OutputEncoding = [System.Text.Encoding]::UTF8
} catch { }

$ScriptDir = $PSScriptRoot
$UpdateScript = Join-Path $ScriptDir "update.ps1"
$PassCount = 0
$FailCount = 0

function Assert-True {
    param([bool]$Condition, [string]$Message)
    if ($Condition) {
        $script:PassCount++
        Write-Host "[PASS] $Message"
    } else {
        $script:FailCount++
        Write-Host "[FAIL] $Message"
    }
}

function Write-Utf8NoBom {
    param([string]$Path, [string]$Content)
    $parent = Split-Path -Parent $Path
    if ($parent -and -not (Test-Path $parent)) {
        New-Item -ItemType Directory -Force -Path $parent | Out-Null
    }
    [System.IO.File]::WriteAllText($Path, $Content, (New-Object System.Text.UTF8Encoding($false)))
}

function Read-JsonUtf8 {
    param([string]$Path)
    return ([System.IO.File]::ReadAllText($Path, [System.Text.Encoding]::UTF8) | ConvertFrom-Json)
}

function Run-Update {
    param([string[]]$Arguments)
    $prev = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        $out = & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $UpdateScript @Arguments 2>&1
        $code = $LASTEXITCODE
        return @{ Code = $code; Output = ($out -join "`n") }
    } finally {
        $ErrorActionPreference = $prev
    }
}

$TempRoot = Join-Path $env:TEMP ("isaac_atlas_update_test_" + [Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $TempRoot | Out-Null

try {
    # --------------------------------------------------------------
    # 测试 0：脚本文件必须为 UTF-8 BOM（兼容 Windows PowerShell 5.1）
    # --------------------------------------------------------------
    $bytes = [System.IO.File]::ReadAllBytes($UpdateScript)
    Assert-True ($bytes.Length -ge 3 -and $bytes[0] -eq 0xEF -and $bytes[1] -eq 0xBB -and $bytes[2] -eq 0xBF) "update.ps1 为 UTF-8 BOM 编码"

    # 准备合成 2 件基准资料库（含 C562 谷底石 与 C689 错误王冠）
    $baseDir = Join-Path $TempRoot "case1"
    $baseData = Join-Path $baseDir "data"
    New-Item -ItemType Directory -Force -Path $baseData | Out-Null
    $baseCatalog = @{
        meta = @{
            schema_version = 1
            game_version   = "repentance_plus"
            data_version   = "2026-12-24-base"
            completeness   = "full_synced"
            source_summary = "synthetic"
            updated_at     = "2026-12-24T00:00:00+08:00"
        }
        items = @(
            @{
                id                  = 562
                name_zh             = "谷底石"
                name_en             = "Rock Bottom"
                item_type           = "passive"
                quality_rep         = 3
                quality_rep_plus    = 4
                effect_zh           = "旧效果文本"
                pools               = @("秘密房间")
                achievement_id      = 433
                default_unlocked    = $false
                unlock_method_zh    = "雅各和以扫 Boss Rush"
                unlock_category     = "completion_mark"
                icon_filename       = "collectibles_562_rockbottom.png"
                huiji_page          = "https://isaac.huijiwiki.com/wiki/C562"
                verification_status = "verified"
                verification_note   = "旧备注"
                sources             = @(@{ kind = "huiji_wiki"; label = "成就/433"; url = "https://isaac.huijiwiki.com/wiki/成就/433" })
            },
            @{
                id                  = 689
                name_zh             = "错误王冠"
                name_en             = "Glitched Crown"
                item_type           = "passive"
                quality_rep         = 4
                quality_rep_plus    = 4
                effect_zh           = "基座轮换"
                pools               = @("秘密房间")
                achievement_id      = 491
                default_unlocked    = $false
                unlock_method_zh    = "堕化以撒祸兽"
                unlock_category     = "completion_mark"
                icon_filename       = "collectibles_689_glitchedcrown.png"
                huiji_page          = "https://isaac.huijiwiki.com/wiki/C689"
                verification_status = "verified"
                verification_note   = ""
                sources             = @(@{ kind = "huiji_wiki"; label = "成就/491"; url = "https://isaac.huijiwiki.com/wiki/成就/491" })
            }
        )
        achievements = @(
            @{ id = 433; name_zh = "谷底石"; name_en = ""; unlock_method_zh = "雅各和以扫 BR"; reward_kind = "item"; reward_ref_id = 562; character_id = 16; mark_kind = "boss_rush"; is_hard_only = $false; verification_status = "verified"; sources = @() }
        )
        characters = @(
            @{ id = 0; name_zh = "以撒"; name_en = "Isaac"; is_tainted = $false; unlock_achievement_id = $null; unlock_method_zh = "初始"; verification_status = "verified"; sources = @() }
        )
        mark_rewards = @()
    }
    Write-Utf8NoBom (Join-Path $baseData "offline_catalog.json") ($baseCatalog | ConvertTo-Json -Depth 20)

    # --------------------------------------------------------------
    # 测试 1：catalog 增量合并（保留旧条目、更新效果、新增条目、成就冲突保留旧值）
    # --------------------------------------------------------------
    $mockTabxObj = @{
        query = @{
            pages = @{
                "10" = @{
                    title = "Data:Item.tabx"
                    revisions = @(
                        @{
                            slots = @{
                                main = @{
                                    content = (@{
                                        schema = @{
                                            fields = @(
                                                @{ name = "id" },
                                                @{ name = "name_zh" },
                                                @{ name = "name_en" },
                                                @{ name = "quality_rep_plus" },
                                                @{ name = "effect_zh" },
                                                @{ name = "achievement_id" }
                                            )
                                        }
                                        data = @(
                                            @(562, "谷底石", "Rock Bottom", 4, "锁定属性历史最高值", 999),
                                            @(105, "六面骰", "The D6", 4, "重置当前房间底座道具", 29)
                                        )
                                    } | ConvertTo-Json -Depth 10 -Compress)
                                }
                            }
                        }
                    )
                }
            }
        }
    }
    $mockTabxPath = Join-Path $TempRoot "mock_tabx.json"
    Write-Utf8NoBom $mockTabxPath ($mockTabxObj | ConvertTo-Json -Depth 16)

    $mockAchPath = Join-Path $TempRoot "mock_ach.html"
    Write-Utf8NoBom $mockAchPath "ROCK_BOTTOM = 433`nTHE_D6 = 29`nGLITCHED_CROWN = 491`nDEAD_GOD = 637`n"

    $r1 = Run-Update @("catalog", "-BaseDir", $baseDir, "-MockTabxPath", $mockTabxPath, "-MockAchHtmlPath", $mockAchPath)
    Assert-True ($r1.Code -eq 0) "catalog 模拟更新返回退出码 0（输出：$($r1.Output)）"

    $syncedPath = Join-Path $baseData "synced_catalog.json"
    Assert-True (Test-Path $syncedPath) "已生成 data/synced_catalog.json"
    $synced = Read-JsonUtf8 $syncedPath
    Assert-True ($synced.items.Count -eq 3) "增量合并保留旧条目 689 并新增 105，共 3 件"
    $rb = $synced.items | Where-Object { $_.id -eq 562 }
    Assert-True ($rb.effect_zh -eq "锁定属性历史最高值") "谷底石效果已按 tabx 更新"
    Assert-True ([int]$rb.achievement_id -eq 433) "谷底石成就冲突时保留旧核实值 433"
    Assert-True ($rb.verification_note -match "冲突") "谷底石冲突已写入 verification_note"
    Assert-True ($rb.verification_status -eq "pending_verification") "成就冲突时将 verification_status 标记为 pending_verification"
    Assert-True ($rb.sources.Count -ge 2 -and ($rb.sources | Where-Object { $_.url -eq "https://isaac.huijiwiki.com/wiki/Data:Item.tabx" })) "成就冲突时追加灰机 Wiki 来源引用"
    $d6 = $synced.items | Where-Object { $_.id -eq 105 }
    Assert-True ($d6.verification_status -eq "verified") "新增 C105 成就 29 经 REPENTOGON 核验标记 verified"
    $ach433 = $synced.achievements | Where-Object { $_.id -eq 433 }
    Assert-True ($ach433.name_en -eq "ROCK_BOTTOM") "成就 433 已补充 REPENTOGON 枚举名"

    # --------------------------------------------------------------
    # 测试 2：完整性校验失败（非法品质 9）必须保留旧 synced_catalog.json
    # --------------------------------------------------------------
    $beforeContent = [System.IO.File]::ReadAllText($syncedPath, [System.Text.Encoding]::UTF8)
    $badTabxPath = Join-Path $TempRoot "bad_tabx.json"
    Write-Utf8NoBom $badTabxPath '{"schema":{"fields":[{"name":"id"},{"name":"quality_rep_plus"}]},"data":[[562,9]]}'
    $r2 = Run-Update @("catalog", "-BaseDir", $baseDir, "-MockTabxPath", $badTabxPath, "-MockAchHtmlPath", $mockAchPath)
    $afterContent = [System.IO.File]::ReadAllText($syncedPath, [System.Text.Encoding]::UTF8)
    Assert-True ($r2.Code -ne 0) "非法品质 9 时校验失败并返回非零退出码"
    Assert-True ($beforeContent -eq $afterContent) "校验失败后旧 synced_catalog.json 内容完全未变"

    # --------------------------------------------------------------
    # 测试 2b：空 tabx 响应必须拒绝覆盖旧数据
    # --------------------------------------------------------------
    $emptyTabxPath = Join-Path $TempRoot "empty_tabx.json"
    Write-Utf8NoBom $emptyTabxPath '{"schema":{"fields":[{"name":"id"}]},"data":[]}'
    $r2b = Run-Update @("catalog", "-BaseDir", $baseDir, "-MockTabxPath", $emptyTabxPath, "-MockAchHtmlPath", $mockAchPath)
    $afterEmpty = [System.IO.File]::ReadAllText($syncedPath, [System.Text.Encoding]::UTF8)
    Assert-True ($r2b.Code -ne 0) "空 Data:Item.tabx 响应返回非零退出码"
    Assert-True ($beforeContent -eq $afterEmpty) "空响应后旧 synced_catalog.json 内容完全未变"

    # --------------------------------------------------------------
    # 测试 3：icons 模式优先本地游戏目录，其次模拟 Wiki 补图，输出 icons/<id>.png
    # --------------------------------------------------------------
    $fakeGame = Join-Path $TempRoot "fake_game"
    $fakeGameItems = Join-Path $fakeGame "resources-dlc3\gfx\items"
    New-Item -ItemType Directory -Force -Path $fakeGameItems | Out-Null
    # 最小合法 PNG 魔数头（16 字节）
    $validPng = [byte[]](0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52)
    [System.IO.File]::WriteAllBytes((Join-Path $fakeGameItems "collectibles_562_rockbottom.png"), $validPng)

    $mockWikiPng = Join-Path $TempRoot "mock_689.png"
    [System.IO.File]::WriteAllBytes($mockWikiPng, $validPng)
    $badFile = Join-Path $TempRoot "mock_bad.txt"
    Write-Utf8NoBom $badFile "not an image at all"

    $mockIconMapPath = Join-Path $TempRoot "mock_icon_map.json"
    Write-Utf8NoBom $mockIconMapPath ((@{ "689" = $mockWikiPng; "105" = $badFile }) | ConvertTo-Json)

    $r3 = Run-Update @("icons", "-BaseDir", $baseDir, "-GameDir", $fakeGame, "-MockIconMapPath", $mockIconMapPath)
    Assert-True ($r3.Code -eq 0) "icons 模拟补全返回退出码 0（输出：$($r3.Output)）"
    Assert-True (Test-Path (Join-Path $baseDir "icons\562.png")) "本地游戏图标已复制为 icons/562.png"
    Assert-True (Test-Path (Join-Path $baseDir "icons\689.png")) "缺图 C689 已由模拟 Wiki 源缓存为 icons/689.png"
    Assert-True (-not (Test-Path (Join-Path $baseDir "icons\105.png"))) "非法非图片响应被魔数校验拒绝，未写入 icons/105.png"
    Assert-True ($r3.Output -match "本地游戏补齐 1") "输出统计正确记录本地游戏补齐 1"
    Assert-True ($r3.Output -match "灰机 Wiki 补齐 1") "输出统计正确记录灰机 Wiki 补齐 1"

    # --------------------------------------------------------------
    # 回归测试 1：MediaWiki formatversion=1（slots.main."*"）响应可正确解析
    # --------------------------------------------------------------
    $fmtBaseDir = Join-Path $TempRoot "case_fmt1"
    $fmtData = Join-Path $fmtBaseDir "data"
    New-Item -ItemType Directory -Force -Path $fmtData | Out-Null
    $fmtCatalog = @{
        meta = @{
            schema_version = 1
            game_version   = "repentance_plus"
            data_version   = "2026-12-24-fmt1"
            completeness   = "rep_plus_items"
            source_summary = "synthetic-fmt1"
            updated_at     = "2026-12-24T00:00:00+08:00"
        }
        items = @(
            @{
                id                  = 562
                name_zh             = "谷底石"
                name_en             = "Rock Bottom"
                item_type           = "passive"
                quality_rep         = 3
                quality_rep_plus    = 4
                effect_zh           = "旧效果"
                pools               = @("秘密房间")
                achievement_id      = 433
                default_unlocked    = $false
                unlock_method_zh    = "旧"
                unlock_category     = "completion_mark"
                icon_filename       = "collectibles_562.png"
                huiji_page          = "https://isaac.huijiwiki.com/wiki/C562"
                verification_status = "verified"
                verification_note   = ""
                sources             = @()
            }
        )
        achievements = @(
            @{ id = 433; name_zh = "谷底石"; name_en = ""; unlock_method_zh = "BR"; reward_kind = "item"; reward_ref_id = 562; character_id = 16; mark_kind = "boss_rush"; is_hard_only = $false; verification_status = "verified"; sources = @() }
        )
        characters = @(
            @{ id = 0; name_zh = "以撒"; name_en = "Isaac"; is_tainted = $false; unlock_achievement_id = $null; unlock_method_zh = "初始"; verification_status = "verified"; sources = @() }
        )
        mark_rewards = @()
    }
    Write-Utf8NoBom (Join-Path $fmtData "offline_catalog.json") ($fmtCatalog | ConvertTo-Json -Depth 20)

    $fmtTabxContent = (@{
        schema = @{
            fields = @(
                @{ name = "id" },
                @{ name = "name_zh" },
                @{ name = "name_en" },
                @{ name = "quality_rep_plus" },
                @{ name = "effect_zh" },
                @{ name = "achievement_id" }
            )
        }
        data = @(
            @(562, "谷底石", "Rock Bottom", 4, "formatversion1 合并结果", 433),
            @(105, "六面骰", "The D6", 4, "新增自 formatversion1", 29)
        )
    } | ConvertTo-Json -Depth 10 -Compress)
    $fmtMockTabx = @{
        query = @{
            pages = @{
                "10" = @{
                    title = "Data:Item.tabx"
                    revisions = @(
                        @{
                            slots = @{
                                main = @{
                                    "*" = $fmtTabxContent
                                }
                            }
                        }
                    )
                }
            }
        }
    }
    $fmtMockTabxPath = Join-Path $TempRoot "mock_tabx_fmt1.json"
    Write-Utf8NoBom $fmtMockTabxPath ($fmtMockTabx | ConvertTo-Json -Depth 16)

    $rfmt = Run-Update @("catalog", "-BaseDir", $fmtBaseDir, "-MockTabxPath", $fmtMockTabxPath, "-MockAchHtmlPath", $mockAchPath)
    Assert-True ($rfmt.Code -eq 0) "formatversion=1（slots.main.'*'）模拟响应解析并更新成功（输出：$($rfmt.Output)）"
    $fmtSyncedPath = Join-Path $fmtData "synced_catalog.json"
    $fmtSynced = Read-JsonUtf8 $fmtSyncedPath
    $fmtRb = $fmtSynced.items | Where-Object { $_.id -eq 562 }
    $fmtD6 = $fmtSynced.items | Where-Object { $_.id -eq 105 }
    Assert-True ($fmtRb.effect_zh -eq "formatversion1 合并结果" -and $null -ne $fmtD6) "formatversion=1 响应正确更新 C562 并新增 C105"

    # --------------------------------------------------------------
    # 回归测试 2：生成资料库不含本机绝对路径或临时测试目录路径
    # --------------------------------------------------------------
    $syncedRaw = [System.IO.File]::ReadAllText($syncedPath, [System.Text.Encoding]::UTF8)
    $fmtRaw = [System.IO.File]::ReadAllText($fmtSyncedPath, [System.Text.Encoding]::UTF8)
    Assert-True ($syncedRaw -notmatch '(?i)[A-Z]:\\' -and $fmtRaw -notmatch '(?i)[A-Z]:\\') "synced_catalog.json 不含盘符绝对路径"
    $tempEscaped = $TempRoot.Replace('\', '\\')
    Assert-True ($syncedRaw.IndexOf($TempRoot, [System.StringComparison]::OrdinalIgnoreCase) -lt 0 -and
        $syncedRaw.IndexOf($tempEscaped, [System.StringComparison]::OrdinalIgnoreCase) -lt 0 -and
        $fmtRaw.IndexOf($TempRoot, [System.StringComparison]::OrdinalIgnoreCase) -lt 0 -and
        $fmtRaw.IndexOf($tempEscaped, [System.StringComparison]::OrdinalIgnoreCase) -lt 0) "synced_catalog.json 不含临时测试目录路径"

    # --------------------------------------------------------------
    # 回归测试 3：编号 < 100 的道具（C1）可匹配 collectibles_001_*.png 本地补图
    # --------------------------------------------------------------
    $smallBaseDir = Join-Path $TempRoot "case_small"
    $smallData = Join-Path $smallBaseDir "data"
    New-Item -ItemType Directory -Force -Path $smallData | Out-Null
    $smallCatalog = @{
        meta = @{
            schema_version = 1
            game_version   = "repentance_plus"
            data_version   = "2026-12-24-small"
            completeness   = "rep_plus_items"
            source_summary = "synthetic-small"
            updated_at     = "2026-12-24T00:00:00+08:00"
        }
        items = @(
            @{
                id = 1; name_zh = "悲伤洋葱"; name_en = "The Sad Onion"; item_type = "passive";
                quality_rep = 3; quality_rep_plus = 3; effect_zh = "泪弹+0.7"; pools = @("宝箱房");
                achievement_id = $null; default_unlocked = $true; unlock_method_zh = "初始";
                unlock_category = "other"; icon_filename = ""; huiji_page = "https://isaac.huijiwiki.com/wiki/C1";
                verification_status = "verified"; verification_note = ""; sources = @()
            }
        )
        achievements = @()
        characters = @(
            @{ id = 0; name_zh = "以撒"; name_en = "Isaac"; is_tainted = $false; unlock_achievement_id = $null; unlock_method_zh = "初始"; verification_status = "verified"; sources = @() }
        )
        mark_rewards = @()
    }
    Write-Utf8NoBom (Join-Path $smallData "offline_catalog.json") ($smallCatalog | ConvertTo-Json -Depth 20)
    $smallGame = Join-Path $TempRoot "fake_game_small"
    $smallGameItems = Join-Path $smallGame "resources-dlc3\gfx\items"
    New-Item -ItemType Directory -Force -Path $smallGameItems | Out-Null
    [System.IO.File]::WriteAllBytes((Join-Path $smallGameItems "collectibles_001_thesadonion.png"), $validPng)
    $rsmall = Run-Update @("icons", "-BaseDir", $smallBaseDir, "-GameDir", $smallGame)
    Assert-True ($rsmall.Code -eq 0) "C1 本地补图返回退出码 0（输出：$($rsmall.Output)）"
    Assert-True (Test-Path (Join-Path $smallBaseDir "icons\1.png")) "编号 < 100 的 C1 通过 collectibles_001_*.png 补齐为 icons/1.png"

    # --------------------------------------------------------------
    # 回归测试 4：WebP 响应按格式保存为 icons/<id>.webp（不误存为 .png）
    # --------------------------------------------------------------
    $validWebp = [byte[]](0x52, 0x49, 0x46, 0x46, 0x24, 0x00, 0x00, 0x00, 0x57, 0x45, 0x42, 0x50, 0x56, 0x50, 0x38, 0x20)
    $mockWikiWebp = Join-Path $TempRoot "mock_105.webp"
    [System.IO.File]::WriteAllBytes($mockWikiWebp, $validWebp)
    $mockIconMapWebpPath = Join-Path $TempRoot "mock_icon_map_webp.json"
    Write-Utf8NoBom $mockIconMapWebpPath ((@{ "105" = $mockWikiWebp }) | ConvertTo-Json)
    $r4 = Run-Update @("icons", "-BaseDir", $baseDir, "-GameDir", $fakeGame, "-MockIconMapPath", $mockIconMapWebpPath)
    Assert-True ($r4.Code -eq 0) "WebP 模拟补图返回退出码 0（输出：$($r4.Output)）"
    Assert-True ((Test-Path (Join-Path $baseDir "icons\105.webp")) -and (-not (Test-Path (Join-Path $baseDir "icons\105.png")))) "WebP 响应按格式保存为 icons/105.webp"

    # --------------------------------------------------------------
    # 回归测试 5：resources\gfx\items\collectibles 路径可被 Find-LocalGameItemsDirs 命中并补齐
    # --------------------------------------------------------------
    $collectBaseDir = Join-Path $TempRoot "case_collectibles"
    $collectData = Join-Path $collectBaseDir "data"
    New-Item -ItemType Directory -Force -Path $collectData | Out-Null
    $collectCatalog = @{
        meta = @{
            schema_version = 1
            game_version   = "repentance_plus"
            data_version   = "2026-12-24-collectibles"
            completeness   = "rep_plus_items"
            source_summary = "synthetic-collectibles"
            updated_at     = "2026-12-24T00:00:00+08:00"
        }
        items = @(
            @{
                id = 562; name_zh = "谷底石"; name_en = "Rock Bottom"; item_type = "passive";
                quality_rep = 3; quality_rep_plus = 4; effect_zh = "测试"; pools = @("秘密房间");
                achievement_id = 433; default_unlocked = $false; unlock_method_zh = "测试";
                unlock_category = "completion_mark"; icon_filename = "collectibles_562_rockbottom.png";
                huiji_page = "https://isaac.huijiwiki.com/wiki/C562";
                verification_status = "verified"; verification_note = ""; sources = @()
            }
        )
        achievements = @()
        characters = @(
            @{ id = 0; name_zh = "以撒"; name_en = "Isaac"; is_tainted = $false; unlock_achievement_id = $null; unlock_method_zh = "初始"; verification_status = "verified"; sources = @() }
        )
        mark_rewards = @()
    }
    Write-Utf8NoBom (Join-Path $collectData "offline_catalog.json") ($collectCatalog | ConvertTo-Json -Depth 20)
    $collectGame = Join-Path $TempRoot "fake_game_collectibles"
    $collectItems = Join-Path $collectGame "resources\gfx\items\collectibles"
    New-Item -ItemType Directory -Force -Path $collectItems | Out-Null
    [System.IO.File]::WriteAllBytes((Join-Path $collectItems "collectibles_562_rockbottom.png"), $validPng)
    $r5 = Run-Update @("icons", "-BaseDir", $collectBaseDir, "-GameDir", $collectGame)
    Assert-True ($r5.Code -eq 0) "resources\gfx\items\collectibles 本地补图返回退出码 0（输出：$($r5.Output)）"
    Assert-True ($r5.Output -match "检测到本地游戏图标目录数：[1-9]") "Find-LocalGameItemsDirs 正确命中 resources\gfx\items\collectibles 目录"
    Assert-True (Test-Path (Join-Path $collectBaseDir "icons\562.png")) "resources\gfx\items\collectibles 下图标补齐为 icons/562.png"

    # --------------------------------------------------------------
    # 回归测试 6：只读 ResourceExtractor 临时解包流程 + 路径过滤 + 临时目录清理
    # --------------------------------------------------------------
    $extractBaseDir = Join-Path $TempRoot "case_extract"
    $extractData = Join-Path $extractBaseDir "data"
    New-Item -ItemType Directory -Force -Path $extractData | Out-Null
    Write-Utf8NoBom (Join-Path $extractData "offline_catalog.json") ($collectCatalog | ConvertTo-Json -Depth 20)

    $extractGame = Join-Path $TempRoot "fake_game_extract"
    $extractPacked = Join-Path $extractGame "resources\packed"
    $extractTools = Join-Path $extractGame "tools\ResourceExtractor"
    New-Item -ItemType Directory -Force -Path $extractPacked | Out-Null
    New-Item -ItemType Directory -Force -Path $extractTools | Out-Null
    [System.IO.File]::WriteAllBytes((Join-Path $extractPacked "src.png"), $validPng)
    $fakeFileListLines = @(
        "resources/gfx/items/collectibles/collectibles_562_rockbottom.png",
        "resources-dlc3/gfx/items/collectibles/collectibles_562_rockbottom.png",
        "resources/gfx/items/other.png",
        "resources/audio/soundtrack.ogg",
        "resources/gfx/ui/hud.png",
        "resources/gfx/ui/stage/playerportrait_isaac.png",
        "resources/gfx/ui/stage/playerportrait_isaac_b.png",
        "resources/gfx/ui/boss/portrait_delirium.png",
        "resources/gfx/ui/main menu/savedrawings/beast.png",
        "resources/gfx/ui/boss/other.png"
    )
    [System.IO.File]::WriteAllText((Join-Path $extractTools "filelist.txt"), ($fakeFileListLines -join "`r`n") + "`r`n", (New-Object System.Text.UTF8Encoding($false)))

    $stubHelper = Join-Path $TempRoot "stub_extractor_helper.ps1"
    $helperContent = @'
param([string]$GameRoot, [string]$OutRoot)
$m = $env:ISAAC_TEST_MARKER
$cwd = (Get-Location).Path
$enc = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllLines($m + ".cwd", @($cwd), $enc)
$lines = @(Get-Content -LiteralPath (Join-Path $cwd "filelist.txt"))
[System.IO.File]::WriteAllLines($m + ".lines", $lines, $enc)
[System.IO.File]::WriteAllLines($m + ".args", @($GameRoot, $OutRoot), $enc)
$gr = $GameRoot -replace "/", "\"
$or = $OutRoot -replace "/", "\"
$cd = Join-Path $or "resources\gfx\items\collectibles"
New-Item -ItemType Directory -Force -Path $cd | Out-Null
Copy-Item -LiteralPath (Join-Path $gr "resources\packed\src.png") -Destination (Join-Path $cd "collectibles_562_rockbottom.png") -Force
exit 0
'@
    Write-Utf8NoBom $stubHelper $helperContent
    $stubExtractor = Join-Path $TempRoot "stub_extractor.cmd"
    $stubContent = "@echo off`r`n`"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe`" -NoProfile -ExecutionPolicy Bypass -File `"%~dp0stub_extractor_helper.ps1`" `"%~1`" `"%~2`"`r`nexit /b %ERRORLEVEL%`r`n"
    Write-Utf8NoBom $stubExtractor $stubContent

    $gameFilesBefore = @(Get-ChildItem -LiteralPath $extractGame -Recurse -File | ForEach-Object { $_.FullName + "|" + $_.Length } | Sort-Object)
    $tempDirsBefore = @(Get-ChildItem -LiteralPath $env:TEMP -Directory -Filter "isaac_atlas_extract_*" -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName })
    $markerBase = Join-Path $TempRoot "extract_marker"
    $oldMarkerEnv = $env:ISAAC_TEST_MARKER
    $env:ISAAC_TEST_MARKER = $markerBase
    try {
        $r6 = Run-Update @("icons", "-BaseDir", $extractBaseDir, "-GameDir", $extractGame, "-MockExtractorPath", $stubExtractor)
    } finally {
        $env:ISAAC_TEST_MARKER = $oldMarkerEnv
    }
    $gameFilesAfter = @(Get-ChildItem -LiteralPath $extractGame -Recurse -File | ForEach-Object { $_.FullName + "|" + $_.Length } | Sort-Object)
    $tempDirsAfter = @(Get-ChildItem -LiteralPath $env:TEMP -Directory -Filter "isaac_atlas_extract_*" -ErrorAction SilentlyContinue | ForEach-Object { $_.FullName })
    $leftoverTemp = @($tempDirsAfter | Where-Object { $tempDirsBefore -notcontains $_ })

    Assert-True ($r6.Code -eq 0) "模拟 ResourceExtractor 临时解包返回退出码 0（输出：$($r6.Output)）"
    Assert-True ($r6.Output -match "检测到本地游戏图标目录数：0") "解包前本地图标目录数为 0"
    Assert-True (Test-Path (Join-Path $extractBaseDir "icons\562.png")) "临时解包得到的图标补齐为 icons/562.png"
    Assert-True (Test-Path ($markerBase + ".lines")) "模拟 ResourceExtractor 已被调用"
    $markerLines = @()
    if (Test-Path ($markerBase + ".lines")) {
        $markerLines = @([System.IO.File]::ReadAllLines($markerBase + ".lines", [System.Text.Encoding]::UTF8) | Where-Object { -not [string]::IsNullOrWhiteSpace($_) })
    }
    $markerCwd = ""
    if (Test-Path ($markerBase + ".cwd")) {
        $markerCwd = ([System.IO.File]::ReadAllLines($markerBase + ".cwd", [System.Text.Encoding]::UTF8) -join "").Trim()
    }
    $markerArgs = @()
    if (Test-Path ($markerBase + ".args")) {
        $markerArgs = @([System.IO.File]::ReadAllLines($markerBase + ".args", [System.Text.Encoding]::UTF8))
    }
    Assert-True ($markerLines.Count -eq 6 -and
        (($markerLines | Where-Object { $_ -match '^resources(-dlc3)?/gfx/items/collectibles/.*\.png$' }).Count -eq 2) -and
        (($markerLines | Where-Object { $_ -match '^resources/gfx/ui/stage/playerportrait_.*\.png$' }).Count -eq 2) -and
        (($markerLines | Where-Object { $_ -match '^resources/gfx/ui/boss/portrait_.*\.png$' }).Count -eq 1) -and
        (($markerLines | Where-Object { $_ -eq "resources/gfx/ui/main menu/savedrawings/beast.png" }).Count -eq 1)) "临时 filelist.txt 仅保留 2 条 collectibles 与 4 条角色/首领头像 PNG 路径"
    Assert-True ($markerCwd -ne $extractGame -and $markerCwd -match 'isaac_atlas_extract_') "ResourceExtractor 工作目录为临时解包目录"
    Assert-True ($markerArgs.Count -ge 2 -and $markerArgs[0] -notmatch '\\' -and $markerArgs[1] -notmatch '\\') "传给 ResourceExtractor 的路径全部使用正斜杠"
    Assert-True (($gameFilesBefore -join "`n") -eq ($gameFilesAfter -join "`n") -and
        -not (Test-Path (Join-Path $extractGame "ResourceExtractor_log.txt"))) "临时解包全程未写入或修改游戏目录"
    Assert-True ($leftoverTemp.Count -eq 0) "临时解包目录在结束后已被彻底清理"

    # --------------------------------------------------------------
    # 回归测试 7：道具已全齐时，角色/首领头像缺失仍触发模拟临时解包并按映射补齐
    # --------------------------------------------------------------
    $portraitBaseDir = Join-Path $TempRoot "case_portraits"
    $portraitData = Join-Path $portraitBaseDir "data"
    New-Item -ItemType Directory -Force -Path $portraitData | Out-Null
    Write-Utf8NoBom (Join-Path $portraitData "offline_catalog.json") ($collectCatalog | ConvertTo-Json -Depth 20)
    $portraitIcons = Join-Path $portraitBaseDir "icons"
    New-Item -ItemType Directory -Force -Path $portraitIcons | Out-Null
    [System.IO.File]::WriteAllBytes((Join-Path $portraitIcons "562.png"), $validPng)

    $portraitGame = Join-Path $TempRoot "fake_game_portraits"
    $portraitPacked = Join-Path $portraitGame "resources\packed"
    $portraitTools = Join-Path $portraitGame "tools\ResourceExtractor"
    New-Item -ItemType Directory -Force -Path $portraitPacked | Out-Null
    New-Item -ItemType Directory -Force -Path $portraitTools | Out-Null
    [System.IO.File]::WriteAllBytes((Join-Path $portraitPacked "src.png"), $validPng)
    $portraitFileListLines = @(
        "resources/gfx/ui/stage/playerportrait_isaac.png",
        "resources/gfx/ui/stage/playerportrait_isaac_b.png",
        "resources/gfx/ui/boss/portrait_delirium.png",
        "resources/gfx/ui/main menu/savedrawings/beast.png"
    )
    [System.IO.File]::WriteAllText((Join-Path $portraitTools "filelist.txt"), ($portraitFileListLines -join "`r`n") + "`r`n", (New-Object System.Text.UTF8Encoding($false)))

    $portraitStubHelper = Join-Path $TempRoot "stub_extractor_portraits_helper.ps1"
    $portraitHelperContent = @'
param([string]$GameRoot, [string]$OutRoot)
$m = $env:ISAAC_TEST_MARKER
$enc = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllLines($m + ".called", @("1"), $enc)
$gr = $GameRoot -replace "/", "\"
$or = $OutRoot -replace "/", "\"
$stage = Join-Path $or "resources\gfx\ui\stage"
$boss = Join-Path $or "resources\gfx\ui\boss"
$saved = Join-Path $or "resources\gfx\ui\main menu\savedrawings"
New-Item -ItemType Directory -Force -Path $stage | Out-Null
New-Item -ItemType Directory -Force -Path $boss | Out-Null
New-Item -ItemType Directory -Force -Path $saved | Out-Null
$src = Join-Path $gr "resources\packed\src.png"
Copy-Item -LiteralPath $src -Destination (Join-Path $stage "playerportrait_isaac.png") -Force
Copy-Item -LiteralPath $src -Destination (Join-Path $stage "playerportrait_isaac_b.png") -Force
Copy-Item -LiteralPath $src -Destination (Join-Path $boss "portrait_delirium.png") -Force
Copy-Item -LiteralPath $src -Destination (Join-Path $saved "beast.png") -Force
exit 0
'@
    Write-Utf8NoBom $portraitStubHelper $portraitHelperContent
    $portraitStubExtractor = Join-Path $TempRoot "stub_extractor_portraits.cmd"
    $portraitStubContent = "@echo off`r`n`"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe`" -NoProfile -ExecutionPolicy Bypass -File `"%~dp0stub_extractor_portraits_helper.ps1`" `"%~1`" `"%~2`"`r`nexit /b %ERRORLEVEL%`r`n"
    Write-Utf8NoBom $portraitStubExtractor $portraitStubContent

    $portraitMarker = Join-Path $TempRoot "extract_portrait_marker"
    $oldMarkerEnv2 = $env:ISAAC_TEST_MARKER
    $env:ISAAC_TEST_MARKER = $portraitMarker
    try {
        $r7 = Run-Update @("icons", "-BaseDir", $portraitBaseDir, "-GameDir", $portraitGame, "-MockExtractorPath", $portraitStubExtractor)
    } finally {
        $env:ISAAC_TEST_MARKER = $oldMarkerEnv2
    }

    Assert-True ($r7.Code -eq 0) "角色/首领头像补齐返回退出码 0（输出：$($r7.Output)）"
    Assert-True (Test-Path ($portraitMarker + ".called")) "道具已齐但头像缺失时仍触发模拟 ResourceExtractor 临时解包"
    $char0Path = Join-Path $portraitBaseDir "icons\chars\0.png"
    Assert-True ((Test-Path $char0Path) -and
        ([System.Convert]::ToBase64String([System.IO.File]::ReadAllBytes($char0Path)) -eq [System.Convert]::ToBase64String($validPng))) "角色头像 icons/chars/0.png 由 playerportrait_isaac.png 正确补齐"
    $char17Path = Join-Path $portraitBaseDir "icons\chars\17.png"
    Assert-True (Test-Path $char17Path) "堕化角色头像 icons/chars/17.png 由 playerportrait_isaac_b.png 正确补齐"
    Assert-True (Test-Path (Join-Path $portraitBaseDir "icons\bosses\delirium.png")) "首领头像 icons/bosses/delirium.png 由 portrait_delirium.png 正确补齐"
    Assert-True (Test-Path (Join-Path $portraitBaseDir "icons\bosses\beast.png")) "首领头像 icons/bosses/beast.png 由备选 savedrawings\beast.png 正确补齐"
    Assert-True ($r7.Output -match "角色与首领头像：角色 2/34 \| 首领 2/12") "输出汇报角色与首领头像补齐结果 2/34 与 2/12"

    # Case 8: 冷更新端到端测试（app-check / SHA-256 拒绝 / app-apply + 自动回滚快照 / app-rollback 恢复旧版）
    $coldAppDir = Join-Path $TempRoot "cold_app"
    $coldUpdDir = Join-Path $TempRoot "cold_updates"
    $coldPkgStage = Join-Path $TempRoot "cold_pkg_stage"
    New-Item -ItemType Directory -Force -Path $coldAppDir | Out-Null
    New-Item -ItemType Directory -Force -Path $coldPkgStage | Out-Null
    Write-Utf8NoBom (Join-Path $coldAppDir "isaac-atlas-desktop.exe") "OLD_EXE_V010"
    Write-Utf8NoBom (Join-Path $coldAppDir "README.md") "OLD_README"
    Write-Utf8NoBom (Join-Path $coldPkgStage "isaac-atlas-desktop.exe") "NEW_EXE_V020"
    Write-Utf8NoBom (Join-Path $coldPkgStage "README.md") "NEW_README"
    New-Item -ItemType Directory -Force -Path (Join-Path $coldPkgStage "icons\chars"), (Join-Path $coldPkgStage "icons\trinkets"), (Join-Path $coldPkgStage "icons\themes"), (Join-Path $coldPkgStage "icons\unlockables"), (Join-Path $coldPkgStage "mods\isaac_atlas_hud\resources\gfx\ui") | Out-Null
    Write-Utf8NoBom (Join-Path $coldPkgStage "icons\1.png") "PNG_ITEM_1"
    Write-Utf8NoBom (Join-Path $coldPkgStage "icons\chars\0.png") "PNG_CHAR_0"
    Write-Utf8NoBom (Join-Path $coldPkgStage "icons\trinkets\1.png") "PNG_TRINKET_1"
    Write-Utf8NoBom (Join-Path $coldPkgStage "icons\themes\parchment_bg.png") "PNG_THEME_PARCHMENT"
    Write-Utf8NoBom (Join-Path $coldPkgStage "icons\unlockables\cat_pill.png") "PNG_UNLOCKABLE_PILL"
    Write-Utf8NoBom (Join-Path $coldPkgStage "mods\isaac_atlas_hud\main.lua") "-- mod v0.5.0"
    Write-Utf8NoBom (Join-Path $coldPkgStage "mods\isaac_atlas_hud\metadata.xml") "<metadata><version>0.5.0</version></metadata>"
    Write-Utf8NoBom (Join-Path $coldPkgStage "mods\isaac_atlas_hud\resources\gfx\ui\atlas_box.anm2") "<AnimatedActor/>"
    $coldZip = Join-Path $TempRoot "IsaacAtlas-v0.2.0-test.zip"
    Compress-Archive -Path "$coldPkgStage\*" -DestinationPath $coldZip -Force

    $shaObj = [System.Security.Cryptography.SHA256]::Create()
    $fsZip = [System.IO.File]::OpenRead($coldZip)
    $zipSha = ([System.BitConverter]::ToString($shaObj.ComputeHash($fsZip)).Replace("-", "").ToLowerInvariant())
    $fsZip.Dispose()
    $shaObj.Dispose()

    $manifestFile = Join-Path $TempRoot "manifest_test.json"
    Write-Utf8NoBom $manifestFile "{`"app_version`":`"0.2.0`",`"portable_zip_sha256`":`"$zipSha`"}"
    $r8Check = Run-Update @("app-check", "-ManifestUrl", $manifestFile)
    Assert-True ($r8Check.Code -eq 0 -and $r8Check.Output -match '"app_version"\s*:\s*"0\.2\.0"') "app-check 正确读取本地更新清单"

    $r8BadSha = Run-Update @("app-apply", "-BaseDir", $coldAppDir, "-UpdatesDir", $coldUpdDir, "-PackageZip", $coldZip, "-ExpectedSha256", "0000000000000000", "-NoRestart")
    Assert-True ($r8BadSha.Code -ne 0) "SHA-256 不匹配时 app-apply 立即中止"
    Assert-True ((Get-Content (Join-Path $coldAppDir "isaac-atlas-desktop.exe") -Raw) -eq "OLD_EXE_V010") "SHA-256 校验失败后旧版 EXE 保持原样"

    $r8Apply = Run-Update @("app-apply", "-BaseDir", $coldAppDir, "-UpdatesDir", $coldUpdDir, "-PackageZip", $coldZip, "-ExpectedSha256", $zipSha, "-FromVersion", "0.1.0", "-ToVersion", "0.2.0", "-NoRestart")
    Assert-True ($r8Apply.Code -eq 0) "app-apply 校验通过并替换完成（输出：$($r8Apply.Output)）"
    Assert-True ((Get-Content (Join-Path $coldAppDir "isaac-atlas-desktop.exe") -Raw) -eq "NEW_EXE_V020") "app-apply 后程序已替换为新版 V020"
    Assert-True (Test-Path (Join-Path $coldAppDir "icons\1.png")) "app-apply 自动代入包内道具图标 icons/1.png"
    Assert-True (Test-Path (Join-Path $coldAppDir "icons\chars\0.png")) "app-apply 自动代入包内角色图标 icons/chars/0.png"
    Assert-True (Test-Path (Join-Path $coldAppDir "icons\trinkets\1.png")) "app-apply 自动代入包内饰品图标 icons/trinkets/1.png"
    Assert-True (Test-Path (Join-Path $coldAppDir "icons\themes\parchment_bg.png")) "app-apply 自动代入原版主题底纹 icons/themes/parchment_bg.png"
    Assert-True (Test-Path (Join-Path $coldAppDir "icons\unlockables\cat_pill.png")) "app-apply 自动代入掉落物图标 icons/unlockables/cat_pill.png"
    Assert-True (Test-Path (Join-Path $coldAppDir "mods\isaac_atlas_hud\main.lua")) "app-apply 自动代入内置原生 HUD Mod main.lua"
    Assert-True (Test-Path (Join-Path $coldAppDir "mods\isaac_atlas_hud\metadata.xml")) "app-apply 自动代入内置原生 HUD Mod metadata.xml"
    Assert-True (Test-Path (Join-Path $coldAppDir "mods\isaac_atlas_hud\resources\gfx\ui\atlas_box.anm2")) "app-apply 递归代入 Mod 透明矩形卡片资源 atlas_box.anm2"
    $rbDirs = @(Get-ChildItem -LiteralPath $coldUpdDir -Directory | Where-Object { $_.Name -like "rollback_*" })
    Assert-True ($rbDirs.Count -ge 1) "app-apply 已自动创建旧版冷回滚快照目录"
    Assert-True (Test-Path (Join-Path $coldUpdDir "last_cold_update.json")) "app-apply 已写入 last_cold_update.json 状态"

    $r8Rb = Run-Update @("app-rollback", "-BaseDir", $coldAppDir, "-UpdatesDir", $coldUpdDir, "-RollbackDir", $rbDirs[0].FullName, "-FromVersion", "0.2.0", "-ToVersion", "0.1.0", "-NoRestart")
    Assert-True ($r8Rb.Code -eq 0) "app-rollback 执行成功（输出：$($r8Rb.Output)）"
    Assert-True ((Get-Content (Join-Path $coldAppDir "isaac-atlas-desktop.exe") -Raw) -eq "OLD_EXE_V010") "app-rollback 完整还原旧版 EXE"

    Write-Host "`n测试汇总：$PassCount 通过，$FailCount 失败"
    if ($FailCount -gt 0) { exit 1 }
    exit 0
} finally {
    if (Test-Path $TempRoot) {
        Remove-Item -Recurse -Force $TempRoot -ErrorAction SilentlyContinue
    }
}
