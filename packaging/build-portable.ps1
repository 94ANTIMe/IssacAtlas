# Windows x64 便携版打包脚本
# 重要隐私规则：分享包严格排除任何个人存档 (.dat)、Steam ID、preferences.json、
# data/synced_catalog.json 或运行期缓存。图标使用明确指定的内置资源目录。

param(
    [string]$OutDir = "dist",
    [switch]$IncludeDesktop = $false,
    [switch]$Offline = $false,
    [string]$BundleIconsDir = "",
    [switch]$LocalOnly
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
if ($LocalOnly) {
    if ($OutDir -notmatch '^dist[\\/]v[0-9]+\.[0-9]+\.[0-9]+$') { throw "本地包请使用独立的 dist/vX.Y.Z 目录" }
    if (Test-Path -LiteralPath (Join-Path $Root $OutDir)) { throw "目标目录已存在，已保留之前的所有文件。" }
    if ((Get-Item -LiteralPath (Join-Path $Root "dist") -ErrorAction SilentlyContinue).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "dist 目录不能是联接" }
}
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

    if ($LocalOnly) {
        # 本地交付直接在全新的版本目录组装，保留所有既有发行文件。
        $Destination = Join-Path $Root $OutDir
        New-Item -ItemType Directory -Path $Destination -ErrorAction Stop | Out-Null
        $Stage = Join-Path $Destination "IsaacAtlas-win64-portable"
    } else {
        $Stage = Join-Path ([System.IO.Path]::GetTempPath()) ("isaac_atlas_stage_" + [System.Guid]::NewGuid().ToString("N"))
    }
    New-Item -ItemType Directory -Force -Path $Stage | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-Path $Stage "data") | Out-Null
    New-Item -ItemType Directory -Force -Path (Join-Path $Stage "sql") | Out-Null

    Copy-Item "target\release\isaac-atlas.exe" (Join-Path $Stage "isaac-atlas.exe")
    Copy-Item "data\offline_catalog.json" (Join-Path $Stage "data\offline_catalog.json")
    Copy-Item "sql\schema.sql" (Join-Path $Stage "sql\schema.sql")
    Copy-Item "README.md" (Join-Path $Stage "README.md")
    foreach ($doc in @("CHANGELOG.md","DATA_COVERAGE.md")) {
        if (Test-Path -LiteralPath (Join-Path $Root $doc)) {
            Copy-Item -LiteralPath (Join-Path $Root $doc) -Destination (Join-Path $Stage $doc)
        }
    }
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
            $name -in @("backups","templates","favorites.json","backups_index.json","history.json","last_cold_update.json") -or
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
    if (-not $LocalOnly -and (Test-Path $ZipPath)) { Remove-Item -Force $ZipPath }
    # 允许图标被运行中的预览窗口以只读方式复用。只在压缩成功后才公布 ZIP。
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $PartialZip = "$ZipPath.$([Guid]::NewGuid().ToString('N')).partial"
    [System.IO.Compression.ZipFile]::CreateFromDirectory(
        $Stage, $PartialZip, [System.IO.Compression.CompressionLevel]::Optimal, $false
    )
    [System.IO.File]::Move($PartialZip, $ZipPath)

    # 尝试同步更新展开目录（若旧版 exe 正运行导致占用，保留最新 ZIP 并给出提示）
    if (-not $LocalOnly) {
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
    if ($LocalOnly) {
        $ghZipUrl = "IsaacAtlas-win64-portable.zip"
        $ghCatalogUrl = "IsaacAtlas-win64-portable/data/offline_catalog.json"
    }
    $manifestObj = [ordered]@{
        app_version         = $appVer
        published_at        = (Get-Date).ToString("yyyy-MM-dd")
        release_notes       = @(
            "数据工作台支持行内编辑、批选、差异预览、快照与选择性合并。",
            "百科全书新增分类词条、品质详解、本地识图、收藏、组合查询和机制实验室。",
            "九个页面按任务重新布局，角色矩阵支持多选和组合标记奖励校验。"
        )
        portable_zip_url    = $ghZipUrl
        portable_zip_sha256 = $zipSha
        catalog_url         = $ghCatalogUrl
        catalog_sha256      = (Get-FileHash -LiteralPath (Join-Path $Root "data\offline_catalog.json") -Algorithm SHA256).Hash.ToLowerInvariant()
    }
    $manifestJson = $manifestObj | ConvertTo-Json -Depth 4
    $manifestPath = Join-Path $Root "$OutDir\update_manifest.json"
    $rootManifestPath = Join-Path $Root "update_manifest.json"
    $encNoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($manifestPath, $manifestJson, $encNoBom)
    if (-not $LocalOnly) {
        [System.IO.File]::WriteAllText($rootManifestPath, $manifestJson, $encNoBom)
    } else {
        $Destination = Join-Path $Root $OutDir
        foreach ($doc in @("CHANGELOG.md","DATA_COVERAGE.md","TEST_REPORT.md")) {
            if (Test-Path -LiteralPath (Join-Path $Root $doc)) {
                Copy-Item -LiteralPath (Join-Path $Root $doc) -Destination (Join-Path $Destination $doc)
            }
        }
        $sum = $zipSha + "  IsaacAtlas-win64-portable.zip" + [Environment]::NewLine
        $sum += (Get-FileHash -LiteralPath $manifestPath -Algorithm SHA256).Hash.ToLowerInvariant() + "  update_manifest.json" + [Environment]::NewLine
        [System.IO.File]::WriteAllText((Join-Path $Destination "SHA256SUMS.txt"),$sum,$encNoBom)
    }

    Write-Host "打包完成（不含任何个人存档、Steam ID、同步缓存、偏好或图标缓存）：$ZipPath"
    Write-Host "已生成冷更新清单（SHA-256=$zipSha）：$manifestPath"
}
finally {
    Pop-Location
}
