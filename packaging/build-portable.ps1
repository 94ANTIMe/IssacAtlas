# Windows x64 便携版打包脚本
# 重要隐私规则：分享包严格排除任何个人存档 (.dat)、Steam ID、preferences.json、
# data/synced_catalog.json 或玩家图标缓存目录 (icons/)。

param(
    [string]$OutDir = "dist",
    [switch]$IncludeDesktop = $false,
    [switch]$Offline = $false,
    [string]$BundleIconsDir = ""
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
Push-Location $Root

try {
    Write-Host "1. 构建核心库与 CLI (release)..."
    if ($Offline) {
        Write-Host "   使用 -Offline：仅使用本机 Cargo 缓存离线构建。"
    } else {
        Write-Host "   联网构建；如需离线可使用 -Offline 开关。"
    }
    $CoreCargoArgs = @("build", "--release", "--workspace")
    if ($Offline) { $CoreCargoArgs += "--offline" }
    & cargo @CoreCargoArgs
    if ($LASTEXITCODE -ne 0) {
        throw "核心库与 CLI cargo build 失败（退出码 $LASTEXITCODE）。"
    }

    $Stage = Join-Path ([System.IO.Path]::GetTempPath()) ("isaac_atlas_stage_" + [System.Guid]::NewGuid().ToString("N"))
    New-Item -ItemType Directory -Force -Path $Stage | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-Path $Stage "data") | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-Path $Stage "sql") | Out-Null

    Copy-Item "target\release\isaac-atlas.exe" (Join-Path $Stage "isaac-atlas.exe")
    Copy-Item "data\offline_catalog.json" (Join-Path $Stage "data\offline_catalog.json")
    Copy-Item "sql\schema.sql" (Join-Path $Stage "sql\schema.sql")
    Copy-Item "README.md" (Join-Path $Stage "README.md")
    Copy-Item "LICENSE_NOTICES.md" (Join-Path $Stage "LICENSE_NOTICES.md")
    Copy-Item "packaging\update.ps1" (Join-Path $Stage "update.ps1")

    if ($IncludeDesktop) {
        Write-Host "2. 构建 GPUI Kit 桌面端 (release，仅 -IncludeDesktop 时打包)..."
        $DesktopCargoArgs = @("build", "--release")
        if ($Offline) { $DesktopCargoArgs += "--offline" }
        Push-Location "crates\isaac-atlas-desktop"
        try {
            & cargo @DesktopCargoArgs
            if ($LASTEXITCODE -ne 0) {
                throw "GPUI Kit 桌面端 cargo build 失败（退出码 $LASTEXITCODE）。"
            }
        } finally {
            Pop-Location
        }
        Copy-Item "crates\isaac-atlas-desktop\target\release\isaac-atlas-desktop.exe" (Join-Path $Stage "isaac-atlas-desktop.exe")
    }

    # 3. 附带随包超轻量原生 HUD Lua Mod（递归包含 resources/gfx/ui/ 透明卡片微贴图，接入前置 MCM 2494192799）
    $ModSrcDir = Join-Path $Root "mods\isaac_atlas_hud"
    if (Test-Path -LiteralPath (Join-Path $ModSrcDir "main.lua")) {
        Write-Host "3. 附带原生 HUD Lua 模组（含透明卡片微贴图）：$ModSrcDir ..."
        $StageMod = Join-Path $Stage "mods\isaac_atlas_hud"
        New-Item -ItemType Directory -Force -Path $StageMod | Out-Null
        $modFiles = @(Get-ChildItem -LiteralPath $ModSrcDir -Recurse -File | Where-Object {
            $_.Name -ine "isaac_atlas_sync.lua" -and $_.Extension -ine ".dat"
        })
        foreach ($mf in $modFiles) {
            $relMod = $mf.FullName.Substring($ModSrcDir.Length).TrimStart('\', '/')
            $dstMod = Join-Path $StageMod $relMod
            $dstModParent = Split-Path -Parent $dstMod
            if ($dstModParent -and -not (Test-Path -LiteralPath $dstModParent)) {
                New-Item -ItemType Directory -Force -Path $dstModParent | Out-Null
            }
            Copy-Item -LiteralPath $mf.FullName -Destination $dstMod -Force
        }
    }

    # 4. 附带全量内置图标包（717 道具 + 34 角色 + 12 首领 + 188 饰品，仅随便携包发布，不提交 Git 源码树）
    $ResolvedIconsSrc = $BundleIconsDir
    if ([string]::IsNullOrWhiteSpace($ResolvedIconsSrc)) {
        $cand1 = Join-Path $Root "assets\bundled_icons"
        $cand2 = Join-Path $env:LOCALAPPDATA "IsaacAtlas\icons"
        if (Test-Path -LiteralPath (Join-Path $cand1 "1.png")) {
            $ResolvedIconsSrc = $cand1
        } elseif (Test-Path -LiteralPath (Join-Path $cand2 "1.png")) {
            $ResolvedIconsSrc = $cand2
        }
    }
    $BundledIconCount = 0
    if (-not [string]::IsNullOrWhiteSpace($ResolvedIconsSrc) -and (Test-Path -LiteralPath $ResolvedIconsSrc -PathType Container)) {
        Write-Host "3. 附带全量内置图标包（免在线更新）：$ResolvedIconsSrc ..."
        $StageIcons = Join-Path $Stage "icons"
        New-Item -ItemType Directory -Force -Path $StageIcons | Out-Null
        $iconFiles = @(Get-ChildItem -LiteralPath $ResolvedIconsSrc -Recurse -File | Where-Object {
            $_.Extension -ieq ".png" -or $_.Extension -ieq ".webp"
        })
        foreach ($ic in $iconFiles) {
            $rel = $ic.FullName.Substring($ResolvedIconsSrc.Length).TrimStart('\', '/')
            $dst = Join-Path $StageIcons $rel
            $dstParent = Split-Path -Parent $dst
            if ($dstParent -and -not (Test-Path -LiteralPath $dstParent)) {
                New-Item -ItemType Directory -Force -Path $dstParent | Out-Null
            }
            Copy-Item -LiteralPath $ic.FullName -Destination $dst -Force
            $BundledIconCount++
        }
        Write-Host "   已内置图标文件：$BundledIconCount 张"
    } else {
        Write-Warning "未找到内置图标源目录，将仅打包程序本体（可通过 -BundleIconsDir 指定）。"
    }

    # 安全检查：确保分享包内不包含任何玩家个人存档、偏好或同步缓存
    $Forbidden = @()
    $AllEntries = @(Get-ChildItem -Path $Stage -Recurse -Force -ErrorAction SilentlyContinue)
    foreach ($entry in $AllEntries) {
        $name = $entry.Name
        if ($name -like "*.dat" -or
            $name -ieq "preferences.json" -or
            $name -ieq "runs_history.json" -or
            $name -ieq "isaac_atlas_sync.lua" -or
            $name -like "*icon_cache*" -or
            $name -like "synced_catalog.json" -or
            $name -like "*.tmp" -or
            $name -like "*.bak") {
            $Forbidden += $entry
        }
    }
    if ($Forbidden.Count -gt 0) {
        throw "打包安全拦截：发现禁止分发的个人数据、同步缓存或图标缓存：$($Forbidden.FullName -join ', ')"
    }

    # 扫描文本/JSON 文件，确保不含 SteamID64 或本机用户目录绝对路径（例如 C:\Users\）
    $BinaryExtensions = @(".exe", ".dll", ".pdb", ".png", ".jpg", ".jpeg", ".webp", ".ico", ".zip", ".gz", ".bin", ".dat")
    $TextFiles = @(Get-ChildItem -Path $Stage -Recurse -File -Force -ErrorAction SilentlyContinue | Where-Object {
        $BinaryExtensions -notcontains $_.Extension.ToLowerInvariant()
    })
    foreach ($tf in $TextFiles) {
        $content = ""
        try {
            $content = [System.IO.File]::ReadAllText($tf.FullName, [System.Text.Encoding]::UTF8)
        } catch {
            continue
        }
        if ($content -match '7656119\d{10}') {
            throw "打包安全拦截：文件包含疑似 SteamID64：$($tf.FullName)"
        }
        if ($content -match '(?i)C:\\Users\\') {
            throw "打包安全拦截：文件包含本机用户目录路径：$($tf.FullName)"
        }
    }

    $ZipPath = Join-Path $Root "$OutDir\IsaacAtlas-win64-portable.zip"
    if (-not (Test-Path (Join-Path $Root $OutDir))) {
        New-Item -ItemType Directory -Force -Path (Join-Path $Root $OutDir) | Out-Null
    }
    if (Test-Path $ZipPath) { Remove-Item -Force $ZipPath }
    Compress-Archive -Path "$Stage\*" -DestinationPath $ZipPath -Force

    # 尝试同步更新展开目录（若旧版 exe 正运行导致占用，保留最新 ZIP 并给出提示）
    $FinalDir = Join-Path $Root "$OutDir\IsaacAtlas-win64-portable"
    try {
        if (Test-Path $FinalDir) { Remove-Item -Recurse -Force $FinalDir }
        New-Item -ItemType Directory -Force -Path $FinalDir | Out-Null
        Copy-Item -Path "$Stage\*" -Destination $FinalDir -Recurse -Force
    } catch {
        Write-Warning "展开目录 $FinalDir 正被运行中的程序占用（已跳过覆盖，但最新压缩包 $ZipPath 已生成；关闭旧窗口后解压或重跑即可）。"
    } finally {
        if (Test-Path $Stage) { Remove-Item -Recurse -Force $Stage -ErrorAction SilentlyContinue }
    }

    # 自动生成标准冷更新清单 update_manifest.json（位于 dist/ 下，不写入 ZIP，便于托管或本地校验）
    $cargoToml = [System.IO.File]::ReadAllText((Join-Path $Root "Cargo.toml"), [System.Text.Encoding]::UTF8)
    $appVer = "0.1.0"
    if ($cargoToml -match 'version\s*=\s*"([^"]+)"') {
        $appVer = $Matches[1]
    }
    $shaObj = [System.Security.Cryptography.SHA256]::Create()
    try {
        $fs = [System.IO.File]::OpenRead($ZipPath)
        try {
            $zipSha = ([System.BitConverter]::ToString($shaObj.ComputeHash($fs)).Replace("-", "").ToLowerInvariant())
        } finally {
            $fs.Dispose()
        }
    } finally {
        $shaObj.Dispose()
    }
    $ghZipUrl = "https://github.com/94ANTIMe/IssacAtlas/releases/download/v$appVer/IsaacAtlas-win64-portable.zip"
    $ghCatalogUrl = "https://raw.githubusercontent.com/94ANTIMe/IssacAtlas/main/data/offline_catalog.json"
    $manifestObj = [ordered]@{
        app_version         = $appVer
        published_at        = (Get-Date).ToString("yyyy-MM-dd")
        release_notes       = @(
            "彻底根治进游戏狂闪黑框与局内卡顿：核心层全部 reg.exe 改为纯 Win32 注册表 API（零子进程）；原生 HUD Lua Mod v0.5.0 重构为极轻量透明长方形小卡片（1Hz 缓存、零渲染帧 GC、支持 F8 显隐与 Boss 房自动隐藏，绝不超屏）",
            "原版游戏真实素材深度换肤 + 毛躁典雅视觉升级：基于原版 emptyscreen/10_cathedral/09_sheol 地砖与天使/撒但雕像圣门构建全屏毛躁底板，新增「曜石暗夜 Vektor」典雅深色主题，去掉总览主页切换横幅，并在设置页支持一键切换「左侧边栏 ↔ 全局顶部悬浮胶囊栏（含当前存档下拉浮层与快捷切主题）」",
            "全站图标零死角预加载补齐：全量 1,050+ 图标（含新解包的 97 项胶囊/塔罗牌/符文魂石/特殊掉落物真实像素图标）常驻内存 Arc<Image> 零闪烁秒开，补齐刷池未解锁区、对局战史 Boss/角色筛选、角色标记、目标反查向导与成就/挑战全部图标",
            "全局架构丝滑跟手优化与统一 Mod 中心：所有 Mod 按钮唯一归拢至「数据与设置」并全面异步化 + 全局悬浮 Toast 明确反馈；移除 24-48 卡并发动画、全屏/每卡 Canvas 与每帧 717 道具深拷贝，点哪哪秒开"
        )
        portable_zip_url    = $ghZipUrl
        portable_zip_sha256 = $zipSha
        catalog_url         = $ghCatalogUrl
        catalog_sha256      = ""
    }
    $manifestJson = $manifestObj | ConvertTo-Json -Depth 4
    $manifestPath = Join-Path $Root "$OutDir\update_manifest.json"
    $rootManifestPath = Join-Path $Root "update_manifest.json"
    $encNoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($manifestPath, $manifestJson, $encNoBom)
    [System.IO.File]::WriteAllText($rootManifestPath, $manifestJson, $encNoBom)

    Write-Host "打包完成（不含任何个人存档、Steam ID、同步缓存、偏好或图标缓存）：$ZipPath"
    Write-Host "已生成冷更新清单（SHA-256=$zipSha）：$manifestPath & $rootManifestPath"
}
finally {
    Pop-Location
}
