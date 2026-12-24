# Windows x64 便携版打包脚本
# 重要隐私规则：分享包严格排除任何个人存档 (.dat)、Steam ID、preferences.json、
# data/synced_catalog.json 或玩家图标缓存目录 (icons/)。

param(
    [string]$OutDir = "dist",
    [switch]$IncludeDesktop = $false,
    [switch]$Offline = $false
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

    # 安全检查：确保分享包内不包含任何玩家数据、同步缓存或图标缓存
    $Forbidden = @()
    $AllEntries = @(Get-ChildItem -Path $Stage -Recurse -Force -ErrorAction SilentlyContinue)
    foreach ($entry in $AllEntries) {
        $name = $entry.Name
        if ($name -like "*.dat" -or
            $name -ieq "preferences.json" -or
            $name -like "*icon_cache*" -or
            $name -like "synced_catalog.json" -or
            $name -like "*.tmp" -or
            $name -like "*.bak" -or
            ($entry.PSIsContainer -and $name -ieq "icons")) {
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
            "新增非道具掉落物（饰品/胶囊/塔罗牌/符文魂石/特殊箱子）全量解锁分析",
            "新增目标反查与解锁依赖向导，支持多目标置顶及悬浮窗置顶缺口模式",
            "新增本地脱敏战绩卡 PNG 导出、道具效果语义标签检索与未收集池组合建议",
            "全软件译名对齐灰机 Wiki《Project:译名表》，内置 GitHub Releases 免填链接自动冷更新"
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
