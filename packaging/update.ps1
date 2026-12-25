# IsaacAtlas 手动公开资料与缺失图标更新脚本（兼容 Windows PowerShell 5.1 / UTF-8 BOM）
# 隐私与安全约束：
# 1. 严禁读取、解析或上传任何玩家存档 (.dat)、Steam ID、账号信息或解锁进度。
# 2. catalog 模式对 data/offline_catalog.json（含全部 717 件）与现有 data/synced_catalog.json 做增量合并，
#    校验失败时立即中止并完整保留旧数据。
# 3. icons 模式严格按全库资源缺口工作：优先复制本机游戏目录已有图标，其次仅在用户主动触发后
#    从灰机 Wiki C<编号> 页面 API 匹配道具图标并缓存到 icons/<编号>.png。

param(
    [Parameter(Position = 0)]
    [ValidateSet("catalog", "icons", "app-check", "app-apply", "app-rollback")]
    [string]$Mode = "catalog",

    [string]$BaseDir = "",
    [string]$GameDir = "",
    [string]$IconsOutDir = "",

    # 软件热/冷更新参数（绝不触碰任何玩家存档或个人偏好）
    [string]$ManifestUrl = "",
    [string]$PackageZip = "",
    [string]$ExpectedSha256 = "",
    [string]$UpdatesDir = "",
    [string]$RollbackDir = "",
    [string]$FromVersion = "",
    [string]$ToVersion = "",
    [int]$TargetPid = 0,
    [string]$RestartExe = "",
    [switch]$NoRestart = $false,

    # 以下参数仅用于离线模拟响应测试
    [string]$MockTabxPath = "",
    [string]$MockAchHtmlPath = "",
    [string]$MockIconMapPath = "",
    [string]$MockExtractorPath = "",
    [int]$MaxDownloads = 0,
    [int]$TimeoutSec = 20
)

$ErrorActionPreference = "Stop"

try {
    [Console]::OutputEncoding = [System.Text.Encoding]::UTF8
    $OutputEncoding = [System.Text.Encoding]::UTF8
} catch { }

try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
} catch { }

if ([string]::IsNullOrWhiteSpace($BaseDir)) {
    $BaseDir = $PSScriptRoot
}

$DataDir = Join-Path $BaseDir "data"
$OfflineCatalogPath = Join-Path $DataDir "offline_catalog.json"
$SyncedCatalogPath = Join-Path $DataDir "synced_catalog.json"
if (-not [string]::IsNullOrWhiteSpace($IconsOutDir)) {
    $IconsDir = $IconsOutDir
} else {
    $IconsDir = Join-Path $BaseDir "icons"
}

$HuijiApi = "https://isaac.huijiwiki.com/api.php"
$OfficialWikiApi = "https://bindingofisaacrebirth.wiki.gg/api.php"
$HuijiTabxTitle = "Data:Item.tabx"
$HuijiTabxUrl = "https://isaac.huijiwiki.com/wiki/Data:Item.tabx"
$RepentogonAchUrl = "https://repentogon.com/enums/Achievement.html"
$UserAgent = "IsaacAtlasUpdater/1.0 (public wiki sync; no user data uploaded)"

function Write-Utf8NoBomFile {
    param([string]$Path, [string]$Content)
    $parent = Split-Path -Parent $Path
    if ($parent -and -not (Test-Path $parent)) {
        New-Item -ItemType Directory -Force -Path $parent | Out-Null
    }
    $enc = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText($Path, $Content, $enc)
}

function Read-Utf8JsonFile {
    param([string]$Path)
    $text = [System.IO.File]::ReadAllText($Path, [System.Text.Encoding]::UTF8)
    if ($text.Length -gt 0 -and $text[0] -eq [char]0xFEFF) {
        $text = $text.Substring(1)
    }
    return ($text | ConvertFrom-Json)
}

function Invoke-SafeWebText {
    param([string]$Url)
    $headers = @{ "User-Agent" = $UserAgent }
    $resp = Invoke-WebRequest -Uri $Url -Headers $headers -TimeoutSec $TimeoutSec -UseBasicParsing
    return $resp.Content
}

function Invoke-SafeWebBytes {
    param([string]$Url)
    $req = [System.Net.HttpWebRequest]::Create($Url)
    $req.Method = "GET"
    $req.UserAgent = $UserAgent
    $req.Timeout = $TimeoutSec * 1000
    $req.ReadWriteTimeout = $TimeoutSec * 1000
    $resp = $req.GetResponse()
    try {
        $stream = $resp.GetResponseStream()
        $ms = New-Object System.IO.MemoryStream
        try {
            $buf = New-Object byte[] 8192
            while ($true) {
                $read = $stream.Read($buf, 0, $buf.Length)
                if ($read -le 0) { break }
                $ms.Write($buf, 0, $read)
            }
            return $ms.ToArray()
        } finally {
            $ms.Dispose()
            $stream.Dispose()
        }
    } finally {
        $resp.Close()
    }
}

function ConvertTo-NullableInt {
    param($Value)
    if ($null -eq $Value) { return $null }
    $s = [string]$Value
    $s = $s.Trim()
    if ([string]::IsNullOrEmpty($s)) { return $null }
    # 允许 "C562" / "c562" / "562" 形式
    if ($s -match '^[cC]?(\d+)$') {
        return [int]$Matches[1]
    }
    return $null
}

function ConvertTo-CleanString {
    param($Value)
    if ($null -eq $Value) { return "" }
    $s = [string]$Value
    $s = $s.Trim()
    return $s
}

function Get-MediaWikiPageList {
    param($Pages)
    $list = @()
    if ($null -eq $Pages) { return $list }
    if ($Pages -is [System.Array]) {
        foreach ($p in $Pages) { $list += $p }
    } elseif ($null -ne $Pages.PSObject.Properties["revisions"] -or $null -ne $Pages.PSObject.Properties["title"]) {
        $list += $Pages
    } else {
        foreach ($prop in $Pages.PSObject.Properties) {
            $list += $prop.Value
        }
    }
    return $list
}

function Get-RevisionWikitext {
    param($Rev)
    if ($null -eq $Rev) { return $null }
    if ($null -ne $Rev.PSObject.Properties["slots"]) {
        $slots = $Rev.slots
        if ($null -ne $slots -and $null -ne $slots.PSObject.Properties["main"]) {
            $main = $slots.main
            if ($null -ne $main) {
                $contentProp = $main.PSObject.Properties["content"]
                if ($null -ne $contentProp -and $null -ne $contentProp.Value) {
                    return [string]$contentProp.Value
                }
                $starProp = $main.PSObject.Properties["*"]
                if ($null -ne $starProp -and $null -ne $starProp.Value) {
                    return [string]$starProp.Value
                }
            }
        }
    }
    $topStar = $Rev.PSObject.Properties["*"]
    if ($null -ne $topStar -and $null -ne $topStar.Value) {
        return [string]$topStar.Value
    }
    return $null
}

function Parse-TabxContentToEntries {
    param([string]$RawText)

    $results = @()
    if ([string]::IsNullOrWhiteSpace($RawText)) {
        return $results
    }

    $trimmed = $RawText.Trim()
    if ($trimmed.Length -gt 0 -and $trimmed[0] -eq [char]0xFEFF) {
        $trimmed = $trimmed.Substring(1)
    }

    $parsed = $trimmed | ConvertFrom-Json

    # 情况 1：MediaWiki API query 外层包裹（同时兼容 formatversion=1 对象映射与 formatversion=2 数组）
    if ($null -ne $parsed.PSObject.Properties["query"] -and $null -ne $parsed.query.pages) {
        $wikitext = $null
        $pageList = @(Get-MediaWikiPageList -Pages $parsed.query.pages)
        foreach ($page in $pageList) {
            if ($null -ne $page.revisions -and $page.revisions.Count -gt 0) {
                foreach ($rev in $page.revisions) {
                    $content = Get-RevisionWikitext -Rev $rev
                    if (-not [string]::IsNullOrWhiteSpace($content)) {
                        $wikitext = $content
                        break
                    }
                }
            }
            if (-not [string]::IsNullOrWhiteSpace($wikitext)) { break }
        }
        if ([string]::IsNullOrWhiteSpace($wikitext)) {
            throw "灰机 Wiki Data:Item.tabx 响应中未找到有效修订内容。"
        }
        $parsed = $wikitext.Trim() | ConvertFrom-Json
    }

    # 情况 2：标准 .tabx 结构（schema.fields + data 二维数组）
    if ($null -ne $parsed.PSObject.Properties["schema"] -and $null -ne $parsed.PSObject.Properties["data"]) {
        $fieldNames = @()
        foreach ($f in $parsed.schema.fields) {
            $fn = ""
            if ($null -ne $f.name) {
                $fn = ([string]$f.name).Trim().ToLowerInvariant()
            }
            $fieldNames += $fn
        }

        foreach ($row in $parsed.data) {
            $rowMap = @{}
            for ($i = 0; $i -lt $fieldNames.Count -and $i -lt $row.Count; $i++) {
                $k = $fieldNames[$i]
                if (-not [string]::IsNullOrEmpty($k)) {
                    $rowMap[$k] = $row[$i]
                }
            }
            $entry = Convert-RowMapToItemPatch -Row $rowMap
            if ($null -ne $entry) {
                $results += $entry
            }
        }
        return $results
    }

    # 情况 3：直接为对象数组或 { items: [...] }
    $itemsArray = $null
    if ($parsed -is [System.Array]) {
        $itemsArray = $parsed
    } elseif ($null -ne $parsed.PSObject.Properties["items"]) {
        $itemsArray = $parsed.items
    }
    if ($null -ne $itemsArray) {
        foreach ($obj in $itemsArray) {
            $rowMap = @{}
            foreach ($prop in $obj.PSObject.Properties) {
                $rowMap[$prop.Name.Trim().ToLowerInvariant()] = $prop.Value
            }
            $entry = Convert-RowMapToItemPatch -Row $rowMap
            if ($null -ne $entry) {
                $results += $entry
            }
        }
        return $results
    }

    throw "无法识别 Data:Item.tabx 数据格式（缺少 schema/data 或 items 数组）。"
}

function Get-FirstMapValue {
    param([hashtable]$Map, [string[]]$Keys)
    foreach ($k in $Keys) {
        if ($Map.ContainsKey($k) -and $null -ne $Map[$k]) {
            return $Map[$k]
        }
    }
    return $null
}

function Convert-RowMapToItemPatch {
    param([hashtable]$Row)
    $rawId = Get-FirstMapValue -Map $Row -Keys @("id", "item_id", "collectible_id", "编号", "道具id", "cid")
    $id = ConvertTo-NullableInt $rawId
    if ($null -eq $id -or $id -le 0) {
        return $null
    }

    $nameZh = ConvertTo-CleanString (Get-FirstMapValue -Map $Row -Keys @("name_zh", "name", "zh", "cn", "名称", "中文名", "道具名"))
    $nameEn = ConvertTo-CleanString (Get-FirstMapValue -Map $Row -Keys @("name_en", "en", "english", "英文名"))
    $qRepPlus = ConvertTo-NullableInt (Get-FirstMapValue -Map $Row -Keys @("quality_rep_plus", "quality_plus", "rep_plus_quality", "quality", "品质", "忏悔+品质"))
    $qRep = ConvertTo-NullableInt (Get-FirstMapValue -Map $Row -Keys @("quality_rep", "rep_quality", "old_quality", "忏悔品质", "旧品质"))
    $effectZh = ConvertTo-CleanString (Get-FirstMapValue -Map $Row -Keys @("effect_zh", "effect", "description", "desc", "text", "效果", "简介", "描述"))
    $achId = ConvertTo-NullableInt (Get-FirstMapValue -Map $Row -Keys @("achievement_id", "achievement", "unlock_id", "成就", "成就编号"))
    $itemType = ConvertTo-CleanString (Get-FirstMapValue -Map $Row -Keys @("item_type", "type", "类型"))
    $rawPools = Get-FirstMapValue -Map $Row -Keys @("pools", "pool", "item_pool", "道具池")
    $pools = @()
    if ($null -ne $rawPools) {
        if ($rawPools -is [System.Array]) {
            foreach ($p in $rawPools) {
                $ps = ConvertTo-CleanString $p
                if (-not [string]::IsNullOrEmpty($ps)) { $pools += $ps }
            }
        } else {
            $ps = ConvertTo-CleanString $rawPools
            if (-not [string]::IsNullOrEmpty($ps)) {
                foreach ($part in ($ps -split '[,，/、;；]')) {
                    $t = $part.Trim()
                    if (-not [string]::IsNullOrEmpty($t)) { $pools += $t }
                }
            }
        }
    }

    return [PSCustomObject]@{
        id               = $id
        name_zh          = $nameZh
        name_en          = $nameEn
        item_type        = $itemType
        quality_rep      = $qRep
        quality_rep_plus = $qRepPlus
        effect_zh        = $effectZh
        achievement_id   = $achId
        pools            = $pools
    }
}

function Parse-RepentogonAchievements {
    param([string]$Html)
    $map = @{}
    if ([string]::IsNullOrWhiteSpace($Html)) {
        return $map
    }
    $matches1 = [regex]::Matches($Html, '([A-Z][A-Z0-9_]{2,})\s*=\s*(\d{1,3})')
    foreach ($m in $matches1) {
        $id = [int]$m.Groups[2].Value
        if ($id -ge 1 -and $id -le 700 -and -not $map.ContainsKey($id)) {
            $map[$id] = $m.Groups[1].Value
        }
    }
    $matches2 = [regex]::Matches($Html, '<td[^>]*>\s*(\d{1,3})\s*</td>\s*<td[^>]*>\s*([A-Z][A-Z0-9_]{2,})\s*</td>')
    foreach ($m in $matches2) {
        $id = [int]$m.Groups[1].Value
        if ($id -ge 1 -and $id -le 700 -and -not $map.ContainsKey($id)) {
            $map[$id] = $m.Groups[2].Value
        }
    }
    return $map
}

function Set-ItemField {
    param($Item, [string]$Name, $Value)
    if ($null -eq $Item.PSObject.Properties[$Name]) {
        $Item | Add-Member -MemberType NoteProperty -Name $Name -Value $Value
    } else {
        $Item.$Name = $Value
    }
}

function Add-UniqueSourceRef {
    param($Item, [string]$Kind, [string]$Label, [string]$Url)
    $list = @()
    if ($null -ne $Item.sources) {
        foreach ($s in $Item.sources) {
            $list += $s
            if ([string]$s.url -eq $Url) {
                return
            }
        }
    }
    $list += [PSCustomObject]@{
        kind  = $Kind
        label = $Label
        url   = $Url
    }
    Set-ItemField -Item $Item -Name "sources" -Value $list
}

function Test-CatalogIntegrity {
    param($OldCatalog, $NewCatalog)
    $errors = @()

    if ($null -eq $NewCatalog -or $null -eq $NewCatalog.meta) {
        $errors += "资料库缺少 meta 节点。"
        return $errors
    }
    if ($null -eq $NewCatalog.meta.schema_version -or [int]$NewCatalog.meta.schema_version -le 0) {
        $errors += "meta.schema_version 必须大于 0。"
    }
    if ([string]::IsNullOrWhiteSpace([string]$NewCatalog.meta.data_version)) {
        $errors += "meta.data_version 不能为空。"
    }
    if ($null -eq $NewCatalog.items -or $NewCatalog.items.Count -eq 0) {
        $errors += "items 列表为空，拒绝写入。"
    }
    if ($null -eq $NewCatalog.characters -or $NewCatalog.characters.Count -eq 0) {
        $errors += "characters 列表为空，拒绝写入。"
    }

    $seen = @{}
    $rbItem = $null
    foreach ($item in $NewCatalog.items) {
        if ($null -eq $item.id) {
            $errors += "存在缺少 id 的道具条目。"
            continue
        }
        $iid = [int]$item.id
        if ($seen.ContainsKey($iid)) {
            $errors += "存在重复道具编号：C$iid"
        } else {
            $seen[$iid] = $true
        }
        if ($null -ne $item.quality_rep) {
            $qr = [int]$item.quality_rep
            if ($qr -lt 0 -or $qr -gt 4) {
                $errors += "道具 C$iid 的 quality_rep 越界：$qr"
            }
        }
        if ($null -ne $item.quality_rep_plus) {
            $qp = [int]$item.quality_rep_plus
            if ($qp -lt 0 -or $qp -gt 4) {
                $errors += "道具 C$iid 的 quality_rep_plus 越界：$qp"
            }
        }
        if ($iid -eq 562) {
            $rbItem = $item
        }
    }

    # 防止截断覆盖（增量合并后数量绝对不能低于旧基准）
    if ($null -ne $OldCatalog -and $null -ne $OldCatalog.items) {
        if ($NewCatalog.items.Count -lt $OldCatalog.items.Count) {
            $errors += "新资料库道具数减少（旧 $($OldCatalog.items.Count) -> 新 $($NewCatalog.items.Count)），拒绝覆盖。"
        }
    }

    # 已知锚点交叉核验：谷底石 C562 必须对应成就 433（不允许 achievement_id 为空绕过）
    if ($null -ne $rbItem) {
        if ($null -eq $rbItem.achievement_id) {
            $errors += "交叉核验失败：谷底石(C562) 缺少成就编号，应为 433。"
        } elseif ([int]$rbItem.achievement_id -ne 433) {
            $errors += "交叉核验失败：谷底石(C562) 的成就编号被改为 $($rbItem.achievement_id)，应为 433。"
        }
    }

    return $errors
}

function Load-BaseCatalog {
    # 优先读取已同步库；若损坏或不存在则回退内置 offline_catalog.json
    if (Test-Path $SyncedCatalogPath) {
        try {
            $synced = Read-Utf8JsonFile $SyncedCatalogPath
            $errs = Test-CatalogIntegrity -OldCatalog $null -NewCatalog $synced
            if ($errs.Count -eq 0) {
                return @{ Catalog = $synced; Origin = $SyncedCatalogPath }
            }
            Write-Warning "现有 synced_catalog.json 校验失败，回退至 offline_catalog.json 作为合并基准。"
        } catch {
            Write-Warning "无法读取 synced_catalog.json：$($_.Exception.Message)，回退至 offline_catalog.json。"
        }
    }
    if (-not (Test-Path $OfflineCatalogPath)) {
        throw "未找到基准资料库：$OfflineCatalogPath"
    }
    $offline = Read-Utf8JsonFile $OfflineCatalogPath
    return @{ Catalog = $offline; Origin = $OfflineCatalogPath }
}

function Run-CatalogUpdate {
    Write-Output "[catalog] 开始加载本地基准资料库..."
    $baseInfo = Load-BaseCatalog
    $baseCatalog = $baseInfo.Catalog
    $oldCount = $baseCatalog.items.Count
    Write-Output "[catalog] 基准来源：$($baseInfo.Origin)（共 $oldCount 件道具）"

    # 克隆为可修改对象（通过 JSON 往返，保证不污染旧引用）
    $merged = ($baseCatalog | ConvertTo-Json -Depth 32 | ConvertFrom-Json)

    # 1. 拉取灰机 Wiki Data:Item.tabx
    $rawTabx = ""
    if (-not [string]::IsNullOrWhiteSpace($MockTabxPath)) {
        Write-Output "[catalog] 使用模拟 Data:Item.tabx 响应：$MockTabxPath"
        $rawTabx = [System.IO.File]::ReadAllText($MockTabxPath, [System.Text.Encoding]::UTF8)
    } else {
        $apiUrl = "$HuijiApi`?action=query&prop=revisions&rvprop=content&rvslots=main&titles=$([System.Uri]::EscapeDataString($HuijiTabxTitle))&format=json&formatversion=2"
        Write-Output "[catalog] 请求灰机 Wiki API：$HuijiTabxTitle"
        $rawTabx = Invoke-SafeWebText -Url $apiUrl
    }

    $patches = Parse-TabxContentToEntries -RawText $rawTabx
    Write-Output "[catalog] 解析到 $($patches.Count) 条公开道具记录。"
    if ($patches.Count -eq 0) {
        throw "Data:Item.tabx 未返回任何有效道具条目，保留旧资料库。"
    }

    # 2. 拉取 REPENTOGON 成就枚举（用于交叉验证；失败时告警不中断，不覆盖已核实值）
    $repAchMap = @{}
    if (-not [string]::IsNullOrWhiteSpace($MockAchHtmlPath)) {
        Write-Output "[catalog] 使用模拟 REPENTOGON 成就枚举：$MockAchHtmlPath"
        $achHtml = [System.IO.File]::ReadAllText($MockAchHtmlPath, [System.Text.Encoding]::UTF8)
        $repAchMap = Parse-RepentogonAchievements -Html $achHtml
    } else {
        try {
            Write-Output "[catalog] 请求 REPENTOGON 成就枚举以交叉验证..."
            $achHtml = Invoke-SafeWebText -Url $RepentogonAchUrl
            $repAchMap = Parse-RepentogonAchievements -Html $achHtml
        } catch {
            Write-Output "[catalog][警告] REPENTOGON 成就表暂不可达，将保留本地已核实成就映射：$($_.Exception.Message)"
        }
    }
    Write-Output "[catalog] REPENTOGON 解析成就枚举数：$($repAchMap.Count)"

    # 3. 建立现有道具索引，执行增量合并（绝不丢弃旧库字段）
    $itemIndex = @{}
    $itemList = @()
    foreach ($it in $merged.items) {
        $itemList += $it
        $itemIndex[[int]$it.id] = $it
    }

    $updatedCount = 0
    $addedCount = 0
    $conflictCount = 0

    foreach ($patch in $patches) {
        $id = [int]$patch.id
        if ($itemIndex.ContainsKey($id)) {
            $cur = $itemIndex[$id]
            $changed = $false

            if (-not [string]::IsNullOrWhiteSpace($patch.name_zh) -and [string]$cur.name_zh -ne $patch.name_zh) {
                $cur.name_zh = $patch.name_zh
                $changed = $true
            }
            if (-not [string]::IsNullOrWhiteSpace($patch.name_en) -and [string]::IsNullOrWhiteSpace([string]$cur.name_en)) {
                $cur.name_en = $patch.name_en
                $changed = $true
            }
            if (-not [string]::IsNullOrWhiteSpace($patch.effect_zh) -and [string]$cur.effect_zh -ne $patch.effect_zh) {
                $cur.effect_zh = $patch.effect_zh
                $changed = $true
            }
            if (-not [string]::IsNullOrWhiteSpace($patch.item_type) -and ([string]::IsNullOrWhiteSpace([string]$cur.item_type) -or [string]$cur.item_type -eq "unknown")) {
                $cur.item_type = $patch.item_type
                $changed = $true
            }
            if ($null -ne $patch.quality_rep) {
                if ($patch.quality_rep -lt 0 -or $patch.quality_rep -gt 4) {
                    throw "完整性校验未通过：道具 C$id 的新 quality_rep 越界（$($patch.quality_rep)），已保留旧资料库。"
                }
                if ($null -eq $cur.quality_rep -or [int]$cur.quality_rep -ne [int]$patch.quality_rep) {
                    $cur.quality_rep = [int]$patch.quality_rep
                    $changed = $true
                }
            }
            if ($null -ne $patch.quality_rep_plus) {
                if ($patch.quality_rep_plus -lt 0 -or $patch.quality_rep_plus -gt 4) {
                    throw "完整性校验未通过：道具 C$id 的新 quality_rep_plus 越界（$($patch.quality_rep_plus)），已保留旧资料库。"
                }
                if ($null -eq $cur.quality_rep_plus -or [int]$cur.quality_rep_plus -ne [int]$patch.quality_rep_plus) {
                    $cur.quality_rep_plus = [int]$patch.quality_rep_plus
                    $changed = $true
                }
            }
            if ($patch.pools.Count -gt 0 -and ($null -eq $cur.pools -or $cur.pools.Count -eq 0)) {
                $cur.pools = $patch.pools
                $changed = $true
            }
            if ($null -ne $patch.achievement_id) {
                $newAid = [int]$patch.achievement_id
                if ($null -eq $cur.achievement_id) {
                    # 若 REPENTOGON 枚举可用，则验证编号存在；否则保留待核实
                    if ($repAchMap.Count -gt 0 -and $repAchMap.ContainsKey($newAid)) {
                        Set-ItemField -Item $cur -Name "achievement_id" -Value $newAid
                        $changed = $true
                    } elseif ($repAchMap.Count -eq 0) {
                        Set-ItemField -Item $cur -Name "achievement_id" -Value $newAid
                        Set-ItemField -Item $cur -Name "verification_status" -Value "pending_verification"
                        Set-ItemField -Item $cur -Name "verification_note" -Value "灰机 Wiki 成就编号 $newAid 未经 REPENTOGON 枚举核验，暂标为待核实。"
                        $changed = $true
                        Add-UniqueSourceRef -Item $cur -Kind "huiji_wiki" -Label "灰机 Wiki Data:Item.tabx" -Url $HuijiTabxUrl
                    } else {
                        Set-ItemField -Item $cur -Name "verification_status" -Value "pending_verification"
                        Set-ItemField -Item $cur -Name "verification_note" -Value "灰机 Wiki 成就编号 $newAid 未在 REPENTOGON 枚举中找到，暂不采用待人工复核。"
                        $conflictCount++
                        $changed = $true
                        Add-UniqueSourceRef -Item $cur -Kind "huiji_wiki" -Label "灰机 Wiki Data:Item.tabx" -Url $HuijiTabxUrl
                    }
                } elseif ([int]$cur.achievement_id -ne $newAid) {
                    # 发生冲突时严禁盲目覆盖已有核实值，标记待人工复核并追加灰机 Wiki 来源
                    Set-ItemField -Item $cur -Name "verification_status" -Value "pending_verification"
                    Set-ItemField -Item $cur -Name "verification_note" -Value "成就编号冲突：旧=$($cur.achievement_id)，新=$newAid（已保留旧核实值待人工复核）。"
                    $conflictCount++
                    $changed = $true
                    Add-UniqueSourceRef -Item $cur -Kind "huiji_wiki" -Label "灰机 Wiki Data:Item.tabx" -Url $HuijiTabxUrl
                }
            }

            if ($changed) {
                Add-UniqueSourceRef -Item $cur -Kind "huiji_wiki" -Label "灰机 Wiki Data:Item.tabx" -Url $HuijiTabxUrl
                $updatedCount++
            }
        } else {
            # 新增道具条目（保留默认安全状态：若缺成就依据则标待核实）
            $status = "pending_verification"
            $note = "由 Data:Item.tabx 增量新增，成就与解锁条件待进一步核实。"
            if ($null -ne $patch.achievement_id -and $repAchMap.Count -gt 0 -and $repAchMap.ContainsKey([int]$patch.achievement_id)) {
                $status = "verified"
                $note = "由 Data:Item.tabx 新增，成就编号经 REPENTOGON 枚举核对存在（$($repAchMap[[int]$patch.achievement_id])）。"
            } elseif ($null -ne $patch.achievement_id) {
                $status = "pending_verification"
                $note = "由 Data:Item.tabx 新增，灰机 Wiki 成就编号 $($patch.achievement_id) 未在 REPENTOGON 枚举中核验通过，待人工复核。"
            }

            $newItem = [PSCustomObject]@{
                id                  = $id
                name_zh             = if ($patch.name_zh) { $patch.name_zh } else { "道具 C$id" }
                name_en             = $patch.name_en
                item_type           = if ($patch.item_type) { $patch.item_type } else { "unknown" }
                quality_rep         = $patch.quality_rep
                quality_rep_plus    = $patch.quality_rep_plus
                effect_zh           = $patch.effect_zh
                pools               = $patch.pools
                achievement_id      = $patch.achievement_id
                default_unlocked    = $false
                unlock_method_zh    = if ($null -ne $patch.achievement_id) { "对应成就 $($patch.achievement_id)（详情待补全）" } else { "待核实" }
                unlock_category     = "unknown"
                icon_filename       = ("collectibles_{0:D3}.png" -f $id)
                huiji_page          = "https://isaac.huijiwiki.com/wiki/C$id"
                verification_status = $status
                verification_note   = $note
                sources             = @(
                    [PSCustomObject]@{
                        kind  = "huiji_wiki"
                        label = "灰机 Wiki Data:Item.tabx"
                        url   = $HuijiTabxUrl
                    }
                )
            }
            $itemList += $newItem
            $itemIndex[$id] = $newItem
            $addedCount++
        }
    }

    # 按道具编号升序稳定排序
    $sortedItems = @($itemList | Sort-Object { [int]$_.id })
    $merged.items = $sortedItems

    # 交叉验证现有成就表与 REPENTOGON 版本信息（只补充缺失的 name_en 与来源）
    $achMatched = 0
    if ($repAchMap.Count -gt 0 -and $null -ne $merged.achievements) {
        foreach ($ach in $merged.achievements) {
            $aid = [int]$ach.id
            if ($repAchMap.ContainsKey($aid)) {
                $achMatched++
                if ([string]::IsNullOrWhiteSpace([string]$ach.name_en)) {
                    $ach.name_en = $repAchMap[$aid]
                }
                Add-UniqueSourceRef -Item $ach -Kind "repentogon" -Label "REPENTOGON Achievement::$($repAchMap[$aid])" -Url $RepentogonAchUrl
            }
        }
    }

    # 更新 meta
    $nowIso = [DateTimeOffset]::Now.ToString("yyyy-MM-ddTHH:mm:sszzz")
    $merged.meta.data_version = "$(Get-Date -Format 'yyyy-MM-dd')-sync"
    $merged.meta.updated_at = $nowIso
    if ($patches.Count -ge 500 -and $merged.items.Count -ge 700) {
        $merged.meta.completeness = "full_synced"
    } elseif ([string]::IsNullOrWhiteSpace([string]$merged.meta.completeness)) {
        $merged.meta.completeness = "rep_plus_items"
    }
    $merged.meta.source_summary = "本地离线基准增量合并：灰机 Wiki Data:Item.tabx + REPENTOGON 成就枚举"

    # 4. 完整性校验（失败立即抛错，保留旧 data/synced_catalog.json 不变）
    $validationErrors = Test-CatalogIntegrity -OldCatalog $baseCatalog -NewCatalog $merged
    if ($validationErrors.Count -gt 0) {
        throw "完整性校验未通过，已保留旧资料库：$($validationErrors -join '；')"
    }

    # 5. 原子写入 data/synced_catalog.json
    $jsonOut = $merged | ConvertTo-Json -Depth 32
    $null = ($jsonOut | ConvertFrom-Json) # 再次验证 JSON 可回读

    if (-not (Test-Path $DataDir)) {
        New-Item -ItemType Directory -Force -Path $DataDir | Out-Null
    }
    $tmpPath = "$SyncedCatalogPath.tmp"
    $bakPath = "$SyncedCatalogPath.bak"
    try {
        Write-Utf8NoBomFile -Path $tmpPath -Content $jsonOut
        if (Test-Path $SyncedCatalogPath) {
            Copy-Item -Force -Path $SyncedCatalogPath -Destination $bakPath
        }
        Move-Item -Force -Path $tmpPath -Destination $SyncedCatalogPath
    } catch {
        if (Test-Path $tmpPath) {
            Remove-Item -Force -Path $tmpPath -ErrorAction SilentlyContinue
        }
        if (-not (Test-Path $SyncedCatalogPath) -and (Test-Path $bakPath)) {
            try {
                Copy-Item -Force -Path $bakPath -Destination $SyncedCatalogPath
            } catch { }
        }
        throw "原子写入 data/synced_catalog.json 失败，已清理临时文件并保留旧资料库：$($_.Exception.Message)"
    }

    Write-Output "[catalog] 更新完成：$SyncedCatalogPath"
    Write-Output "[catalog] 汇总：总计 $($merged.items.Count) 件（更新 $updatedCount，新增 $addedCount，冲突保留旧值 $conflictCount，REPENTOGON 匹配 $achMatched 条）"
}

function Find-LocalGameRoots {
    param([string]$ExplicitGameDir)
    $candidates = @()
    if (-not [string]::IsNullOrWhiteSpace($ExplicitGameDir)) {
        # 保留对直接传入模拟游戏根目录的兼容
        $candidates += $ExplicitGameDir
    } else {
        # 优先从当前用户 Steam 注册表配置定位 Steam 根目录与 libraryfolders.vdf 中的游戏库
        $steamRoots = @()
        try {
            $steamReg = Get-ItemProperty -Path "HKCU:\Software\Valve\Steam" -Name "SteamPath" -ErrorAction SilentlyContinue
            if ($null -ne $steamReg -and -not [string]::IsNullOrWhiteSpace([string]$steamReg.SteamPath)) {
                $steamRoots += [string]$steamReg.SteamPath
            }
        } catch { }

        foreach ($steamRoot in $steamRoots) {
            if ([string]::IsNullOrWhiteSpace($steamRoot)) { continue }
            $candidates += (Join-Path $steamRoot "steamapps\common\The Binding of Isaac Rebirth")
            $vdfPath = Join-Path $steamRoot "steamapps\libraryfolders.vdf"
            if (Test-Path -LiteralPath $vdfPath) {
                try {
                    $vdfText = [System.IO.File]::ReadAllText($vdfPath, [System.Text.Encoding]::UTF8)
                    $pathMatches = [regex]::Matches($vdfText, '(?i)"path"\s+"([^"]+)"')
                    foreach ($m in $pathMatches) {
                        $libPath = $m.Groups[1].Value.Replace('\\', '\')
                        if (-not [string]::IsNullOrWhiteSpace($libPath)) {
                            $candidates += (Join-Path $libPath "steamapps\common\The Binding of Isaac Rebirth")
                        }
                    }
                    # 兼容旧版 libraryfolders.vdf 的数字键条目
                    $legacyMatches = [regex]::Matches($vdfText, '(?m)^\s*"\d+"\s+"([^"]+)"')
                    foreach ($m in $legacyMatches) {
                        $libPath = $m.Groups[1].Value.Replace('\\', '\')
                        if (-not [string]::IsNullOrWhiteSpace($libPath)) {
                            $candidates += (Join-Path $libPath "steamapps\common\The Binding of Isaac Rebirth")
                        }
                    }
                } catch { }
            }
        }

        $candidates += @(
            "C:\Program Files (x86)\Steam\steamapps\common\The Binding of Isaac Rebirth",
            "C:\Program Files\Steam\steamapps\common\The Binding of Isaac Rebirth",
            "D:\Steam\steamapps\common\The Binding of Isaac Rebirth",
            "D:\SteamLibrary\steamapps\common\The Binding of Isaac Rebirth",
            "E:\Steam\steamapps\common\The Binding of Isaac Rebirth",
            "E:\SteamLibrary\steamapps\common\The Binding of Isaac Rebirth"
        )
    }

    $roots = @()
    $seenRoots = @{}
    foreach ($root in $candidates) {
        if ([string]::IsNullOrWhiteSpace($root)) { continue }
        $trimmedRoot = $root.TrimEnd('\', '/')
        if ([string]::IsNullOrWhiteSpace($trimmedRoot)) { continue }
        $rootKey = $trimmedRoot.ToLowerInvariant()
        if ($seenRoots.ContainsKey($rootKey)) { continue }
        $seenRoots[$rootKey] = $true
        if (-not (Test-Path -LiteralPath $trimmedRoot -PathType Container)) { continue }
        $roots += $trimmedRoot
    }
    return $roots
}

function Find-LocalGameItemsDirs {
    param([string]$ExplicitGameDir)
    $roots = @(Find-LocalGameRoots -ExplicitGameDir $ExplicitGameDir)
    $relativeCandidates = @(
        "resources-dlc3\gfx\items\collectibles",
        "resources\gfx\items\collectibles",
        "resources-dlc3\gfx\items",
        "resources\gfx\items"
    )
    $dirs = @()
    $seenDirs = @{}
    foreach ($root in $roots) {
        foreach ($rel in $relativeCandidates) {
            $d = Join-Path $root $rel
            if (-not (Test-Path -LiteralPath $d -PathType Container)) { continue }
            $key = $d.TrimEnd('\').ToLowerInvariant()
            if ($seenDirs.ContainsKey($key)) { continue }
            $seenDirs[$key] = $true
            $dirs += $d
        }
    }
    return $dirs
}

function Extract-CollectibleIconsToTemp {
    param(
        [string]$GameRoot,
        [string]$TempWorkDir,
        [string]$ExtractorPath = ""
    )
    # 只读提取：仅从游戏目录读取 filelist.txt，所有中间文件与日志均写入 TempWorkDir。
    $fileListSrc = Join-Path $GameRoot "tools\ResourceExtractor\filelist.txt"
    if (-not (Test-Path -LiteralPath $fileListSrc)) { return @() }

    $extractorExe = $ExtractorPath
    if ([string]::IsNullOrWhiteSpace($extractorExe)) {
        $extractorExe = Join-Path $GameRoot "tools\ResourceExtractor\ResourceExtractor.exe"
    }
    if (-not (Test-Path -LiteralPath $extractorExe)) { return @() }

    if (-not (Test-Path -LiteralPath $TempWorkDir)) {
        New-Item -ItemType Directory -Force -Path $TempWorkDir | Out-Null
    }

    $filterPattern = '^(resources(/|-dlc3/)?gfx/items/(collectibles|trinkets)/.*\.png|resources/gfx/ui/stage/playerportrait_.*\.png|resources/gfx/ui/boss/portrait_.*\.png|resources/gfx/ui/main menu/savedrawings/beast\.png)$'
    $srcLines = [System.IO.File]::ReadAllLines($fileListSrc, [System.Text.Encoding]::UTF8)
    $filtered = New-Object System.Collections.Generic.List[string]
    foreach ($line in $srcLines) {
        $trimmedLine = ([string]$line).Trim()
        if ($trimmedLine -match $filterPattern) {
            $filtered.Add($trimmedLine)
        }
    }
    if ($filtered.Count -eq 0) { return @() }

    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    $workFileList = Join-Path $TempWorkDir "filelist.txt"
    $nl = [string][char]10
    [System.IO.File]::WriteAllText($workFileList, (($filtered.ToArray()) -join $nl) + $nl, $utf8NoBom)

    $inFile = Join-Path $TempWorkDir "in.txt"
    [System.IO.File]::WriteAllText($inFile, ($nl + $nl), $utf8NoBom)

    $outDir = Join-Path $TempWorkDir "out"
    if (-not (Test-Path -LiteralPath $outDir)) {
        New-Item -ItemType Directory -Force -Path $outDir | Out-Null
    }
    $logFile = Join-Path $TempWorkDir "ResourceExtractor_log.txt"

    # ResourceExtractor 内部按 / 切分路径，传入反斜杠会导致崩溃，必须全部替换为正斜杠。
    $gameSlash = $GameRoot.TrimEnd('\', '/').Replace('\', '/')
    $outSlash = $outDir.TrimEnd('\', '/').Replace('\', '/')
    $prevEap = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    Push-Location $TempWorkDir
    try {
        & cmd.exe /c "`"$extractorExe`" `"$gameSlash`" `"$outSlash`" < `"$inFile`" > `"$logFile`" 2>&1"
    } finally {
        Pop-Location
        $ErrorActionPreference = $prevEap
    }

    $resultDirs = @()
    $collectiblesDir = Join-Path $outDir "resources\gfx\items\collectibles"
    if (Test-Path -LiteralPath $collectiblesDir -PathType Container) {
        $pngCount = @(Get-ChildItem -LiteralPath $collectiblesDir -Filter "*.png" -File -ErrorAction SilentlyContinue).Count
        if ($pngCount -gt 0) { $resultDirs += $collectiblesDir }
    }
    $collectiblesDlcDir = Join-Path $outDir "resources-dlc3\gfx\items\collectibles"
    if (Test-Path -LiteralPath $collectiblesDlcDir -PathType Container) {
        $pngCountDlc = @(Get-ChildItem -LiteralPath $collectiblesDlcDir -Filter "*.png" -File -ErrorAction SilentlyContinue).Count
        if ($pngCountDlc -gt 0) { $resultDirs += $collectiblesDlcDir }
    }

    # 角色头像、首领头像与通关目标野兽头像（只读临时解包产物）
    $portraitDirsToCheck = @(
        "resources\gfx\ui\stage",
        "resources\gfx\ui\boss",
        "resources\gfx\ui\main menu\savedrawings"
    )
    foreach ($relDir in $portraitDirsToCheck) {
        $portraitDir = Join-Path $outDir $relDir
        if (Test-Path -LiteralPath $portraitDir -PathType Container) {
            $portraitPngCount = @(Get-ChildItem -LiteralPath $portraitDir -Filter "*.png" -File -ErrorAction SilentlyContinue).Count
            if ($portraitPngCount -gt 0) { $resultDirs += $portraitDir }
        }
    }
    return $resultDirs
}

function Get-ImageFormatFromBytes {
    param([byte[]]$Bytes)
    if ($null -eq $Bytes -or $Bytes.Length -lt 12) { return $null }
    # PNG: 89 50 4E 47 0D 0A 1A 0A
    if ($Bytes[0] -eq 0x89 -and $Bytes[1] -eq 0x50 -and $Bytes[2] -eq 0x4E -and $Bytes[3] -eq 0x47) {
        return "png"
    }
    # WebP: RIFF....WEBP
    if ($Bytes[0] -eq 0x52 -and $Bytes[1] -eq 0x49 -and $Bytes[2] -eq 0x46 -and $Bytes[3] -eq 0x46 -and
        $Bytes[8] -eq 0x57 -and $Bytes[9] -eq 0x45 -and $Bytes[10] -eq 0x42 -and $Bytes[11] -eq 0x50) {
        return "webp"
    }
    return $null
}

function Test-ImageHeaderBytes {
    param([byte[]]$Bytes)
    return ($null -ne (Get-ImageFormatFromBytes -Bytes $Bytes))
}

function Save-IconBytesAtomic {
    param([string]$DestPath, [byte[]]$Bytes)
    $tmp = "$DestPath.tmp"
    try {
        [System.IO.File]::WriteAllBytes($tmp, $Bytes)
        Move-Item -Force -Path $tmp -Destination $DestPath
    } catch {
        if (Test-Path $tmp) {
            Remove-Item -Force -Path $tmp -ErrorAction SilentlyContinue
        }
        throw
    }
}

function Find-LocalIconForItem {
    param($Item, [string[]]$GameItemDirs)
    $id = [int]$Item.id
    foreach ($dir in $GameItemDirs) {
        if (-not [string]::IsNullOrWhiteSpace([string]$Item.icon_filename)) {
            $direct = Join-Path $dir ([string]$Item.icon_filename)
            if (Test-Path $direct) {
                return $direct
            }
        }
        $patterns = @(
            "collectibles_$id`_*.png",
            ("collectibles_{0:D3}_*.png" -f $id)
        )
        foreach ($pattern in $patterns) {
            $found = Get-ChildItem -Path $dir -Filter $pattern -File -ErrorAction SilentlyContinue | Select-Object -First 1
            if ($null -ne $found) {
                return $found.FullName
            }
        }
        $exactPadded = Join-Path $dir ("collectibles_{0:D3}.png" -f $id)
        if (Test-Path $exactPadded) {
            return $exactPadded
        }
        $exact = Join-Path $dir "collectibles_$id.png"
        if (Test-Path $exact) {
            return $exact
        }
    }
    return $null
}

function Resolve-HuijiIconUrlForItem {
    param($Item)
    $id = [int]$Item.id
    $pageTitle = "C$id"
    $qUrl = "$HuijiApi`?action=query&titles=$([System.Uri]::EscapeDataString($pageTitle))&prop=pageimages|images&piprop=original&imlimit=50&format=json"
    $raw = Invoke-SafeWebText -Url $qUrl
    $data = $raw | ConvertFrom-Json
    if ($null -eq $data.query -or $null -eq $data.query.pages) {
        return $null
    }

    $chosenFileTitle = $null
    $directOriginal = $null
    foreach ($prop in $data.query.pages.PSObject.Properties) {
        $page = $prop.Value
        if ($null -ne $page.original -and -not [string]::IsNullOrWhiteSpace([string]$page.original.source)) {
            $directOriginal = [string]$page.original.source
        }
        if ($null -ne $page.images) {
            $candidates = @()
            foreach ($im in $page.images) {
                $t = [string]$im.title
                if ($t -notmatch '\.(png|webp)$') { continue }
                if ($t -match '(Achievement|成就|UI|Pool|Quality|品质|DLC|Icon_Repentance|Icon_Afterbirth)') { continue }
                $candidates += $t
            }
            # 优先匹配带道具编号的文件名
            $preferred = $candidates | Where-Object {
                $_ -match "(?i)(collectible[s]?[_ ]*0*$id\b|C0*$id\b)"
            } | Select-Object -First 1
            if ($preferred) {
                $chosenFileTitle = $preferred
            } elseif (-not [string]::IsNullOrWhiteSpace([string]$Item.icon_filename)) {
                $fname = [string]$Item.icon_filename
                $byName = $candidates | Where-Object { $_ -like "*$fname" } | Select-Object -First 1
                if ($byName) { $chosenFileTitle = $byName }
            }
            if (-not $chosenFileTitle -and $candidates.Count -gt 0) {
                $chosenFileTitle = $candidates[0]
            }
        }
    }

    if ($null -ne $chosenFileTitle) {
        $infoUrl = "$HuijiApi`?action=query&titles=$([System.Uri]::EscapeDataString($chosenFileTitle))&prop=imageinfo&iiprop=url&format=json"
        $infoData = (Invoke-SafeWebText -Url $infoUrl) | ConvertFrom-Json
        if ($null -ne $infoData.query -and $null -ne $infoData.query.pages) {
            foreach ($prop in $infoData.query.pages.PSObject.Properties) {
                $pg = $prop.Value
                if ($null -ne $pg.imageinfo -and $pg.imageinfo.Count -gt 0 -and -not [string]::IsNullOrWhiteSpace([string]$pg.imageinfo[0].url)) {
                    return [string]$pg.imageinfo[0].url
                }
            }
        }
    }

    return $directOriginal
}

function Resolve-OfficialWikiIconUrlForItem {
    param($Item)
    $nameEn = ""
    if ($null -ne $Item.name_en) {
        $nameEn = ([string]$Item.name_en).Trim()
    }
    if ([string]::IsNullOrWhiteSpace($nameEn)) { return $null }

    $fileTitle = "File:Collectible_" + ($nameEn -replace '\s+', '_') + "_icon.png"
    $qUrl = "$OfficialWikiApi`?action=query&titles=$([System.Uri]::EscapeDataString($fileTitle))&prop=imageinfo&iiprop=url&format=json"
    $raw = Invoke-SafeWebText -Url $qUrl
    if ([string]::IsNullOrWhiteSpace($raw)) { return $null }
    $data = $raw | ConvertFrom-Json
    if ($null -eq $data.query -or $null -eq $data.query.pages) { return $null }

    $pageList = @()
    $pages = $data.query.pages
    if ($pages -is [System.Array]) {
        $pageList = @($pages)
    } else {
        foreach ($prop in $pages.PSObject.Properties) {
            $pageList += $prop.Value
        }
    }
    foreach ($pg in $pageList) {
        if ($null -eq $pg) { continue }
        $infoProp = $pg.PSObject.Properties["imageinfo"]
        if ($null -ne $infoProp -and $null -ne $pg.imageinfo -and $pg.imageinfo.Count -gt 0) {
            $u = [string]$pg.imageinfo[0].url
            if (-not [string]::IsNullOrWhiteSpace($u)) {
                return $u
            }
        }
    }
    return $null
}

function Test-ForbiddenError {
    param($ErrorRecord)
    try {
        $ex = $ErrorRecord.Exception
        if ($null -ne $ex -and $null -ne $ex.Response -and $null -ne $ex.Response.StatusCode) {
            if ([int]$ex.Response.StatusCode -eq 403) { return $true }
        }
    } catch { }
    $msg = ""
    try { $msg = [string]$ErrorRecord.Exception.Message } catch { }
    if ($msg -match '(?i)\b403\b|Forbidden') { return $true }
    return $false
}

function Find-LocalPortraitFile {
    param([string[]]$Dirs, [string]$FileName)
    if ([string]::IsNullOrWhiteSpace($FileName)) { return $null }
    foreach ($dir in $Dirs) {
        if ([string]::IsNullOrWhiteSpace($dir)) { continue }
        $candidate = Join-Path $dir $FileName
        if (Test-Path -LiteralPath $candidate -PathType Leaf) {
            return $candidate
        }
    }
    return $null
}

function Run-IconsUpdate {
    Write-Output "[icons] 开始按全库资源缺口补全图标（与任何玩家存档无关）..."
    $baseInfo = Load-BaseCatalog
    $catalog = $baseInfo.Catalog
    if (-not (Test-Path $IconsDir)) {
        New-Item -ItemType Directory -Force -Path $IconsDir | Out-Null
    }

    $gameDirs = Find-LocalGameItemsDirs -ExplicitGameDir $GameDir
    Write-Output "[icons] 检测到本地游戏图标目录数：$($gameDirs.Count)"

    $mockMap = @{}
    if (-not [string]::IsNullOrWhiteSpace($MockIconMapPath)) {
        Write-Output "[icons] 使用模拟图标映射：$MockIconMapPath"
        $mockObj = Read-Utf8JsonFile $MockIconMapPath
        foreach ($prop in $mockObj.PSObject.Properties) {
            $mockMap[$prop.Name] = [string]$prop.Value
        }
    }

    $charDir = Join-Path $IconsDir "chars"
    $bossDir = Join-Path $IconsDir "bosses"
    if (-not (Test-Path -LiteralPath $charDir -PathType Container)) {
        New-Item -ItemType Directory -Force -Path $charDir | Out-Null
    }
    if (-not (Test-Path -LiteralPath $bossDir -PathType Container)) {
        New-Item -ItemType Directory -Force -Path $bossDir | Out-Null
    }

    $charPortraitBases = @(
        "isaac", "magdalene", "cain", "judas", "bluebaby", "eve", "samson", "azazel",
        "lazarus", "eden", "thelost", "lilith", "keeper", "apollyon", "theforgotten",
        "bethany", "jacob"
    )
    $charFileNames = @()
    for ($cid = 0; $cid -le 33; $cid++) {
        $baseIdx = $cid % 17
        $suffix = ""
        if ($cid -ge 17) { $suffix = "_b" }
        $charFileNames += ("playerportrait_" + $charPortraitBases[$baseIdx] + $suffix + ".png")
    }

    $bossPortraitSpecs = @(
        @{ Key = "moms_heart"; Candidates = @(
            @{ Group = "Boss"; Name = "portrait_78.0_momsheart.png" },
            @{ Group = "Boss"; Name = "portrait_78.1_itlives.png" }
        ) },
        @{ Key = "isaac"; Candidates = @(@{ Group = "Boss"; Name = "portrait_102.0_isaac.png" }) },
        @{ Key = "satan"; Candidates = @(@{ Group = "Boss"; Name = "portrait_84.0_satan.png" }) },
        @{ Key = "boss_rush"; Candidates = @(@{ Group = "Boss"; Name = "portrait_45.0_mom.png" }) },
        @{ Key = "blue_baby"; Candidates = @(@{ Group = "Boss"; Name = "portrait_102.1_bluebaby.png" }) },
        @{ Key = "lamb"; Candidates = @(@{ Group = "Boss"; Name = "portrait_273.0_thelamb.png" }) },
        @{ Key = "mega_satan"; Candidates = @(@{ Group = "Boss"; Name = "portrait_274.0_megasatan.png" }) },
        @{ Key = "greedier"; Candidates = @(@{ Group = "Boss"; Name = "portrait_406.0_ultragreed.png" }) },
        @{ Key = "hush"; Candidates = @(@{ Group = "Boss"; Name = "portrait_407.0_hush.png" }) },
        @{ Key = "delirium"; Candidates = @(@{ Group = "Boss"; Name = "portrait_delirium.png" }) },
        @{ Key = "mother"; Candidates = @(@{ Group = "Boss"; Name = "portrait_mother.png" }) },
        @{ Key = "beast"; Candidates = @(
            @{ Group = "Boss"; Name = "portrait_dogma.png" },
            @{ Group = "Saved"; Name = "beast.png" }
        ) }
    )

    $roots = @(Find-LocalGameRoots -ExplicitGameDir $GameDir)
    $portraitDirs = @{
        Stage = @()
        Boss  = @()
        Saved = @()
    }
    foreach ($root in $roots) {
        $stageDir = Join-Path $root "resources\gfx\ui\stage"
        $bossUiDir = Join-Path $root "resources\gfx\ui\boss"
        $savedDir = Join-Path $root "resources\gfx\ui\main menu\savedrawings"
        if ((Test-Path -LiteralPath $stageDir -PathType Container) -and -not ($portraitDirs.Stage -contains $stageDir)) { $portraitDirs.Stage += $stageDir }
        if ((Test-Path -LiteralPath $bossUiDir -PathType Container) -and -not ($portraitDirs.Boss -contains $bossUiDir)) { $portraitDirs.Boss += $bossUiDir }
        if ((Test-Path -LiteralPath $savedDir -PathType Container) -and -not ($portraitDirs.Saved -contains $savedDir)) { $portraitDirs.Saved += $savedDir }
    }

    # 若仍有未补齐道具/角色头像/首领头像、未传模拟图标映射，则尝试从本地游戏资源只读临时解包图标
    $tempWorkDir = $null
    if ([string]::IsNullOrWhiteSpace($MockIconMapPath)) {
        $missingBeforeExtract = 0
        foreach ($item in $catalog.items) {
            $checkId = [int]$item.id
            if (-not (Test-Path (Join-Path $IconsDir "$checkId.png")) -and -not (Test-Path (Join-Path $IconsDir "$checkId.webp"))) {
                $missingBeforeExtract++
            }
        }
        if ($missingBeforeExtract -eq 0) {
            for ($cid = 0; $cid -le 33; $cid++) {
                if (-not (Test-Path (Join-Path $charDir "$cid.png"))) {
                    $missingBeforeExtract++
                    break
                }
            }
        }
        if ($missingBeforeExtract -eq 0) {
            foreach ($spec in $bossPortraitSpecs) {
                if (-not (Test-Path (Join-Path $bossDir "$($spec.Key).png"))) {
                    $missingBeforeExtract++
                    break
                }
            }
        }
        if ($missingBeforeExtract -gt 0) {
            $extractRoot = $null
            foreach ($root in $roots) {
                $packedDir = Join-Path $root "resources\packed"
                $fileListPath = Join-Path $root "tools\ResourceExtractor\filelist.txt"
                $realExe = Join-Path $root "tools\ResourceExtractor\ResourceExtractor.exe"
                if (-not (Test-Path -LiteralPath $packedDir -PathType Container)) { continue }
                if (-not (Test-Path -LiteralPath $fileListPath -PathType Leaf)) { continue }
                if ([string]::IsNullOrWhiteSpace($MockExtractorPath) -and -not (Test-Path -LiteralPath $realExe -PathType Leaf)) { continue }
                $extractRoot = $root
                break
            }

            if ($null -ne $extractRoot) {
                $tempWorkDir = Join-Path ([System.IO.Path]::GetTempPath()) ("isaac_atlas_extract_" + [Guid]::NewGuid().ToString("N"))
            }
        }
    }

    try {
        if ($null -ne $tempWorkDir) {
            try {
                New-Item -ItemType Directory -Force -Path $tempWorkDir | Out-Null
                Write-Output "[icons] 检测到本地游戏资源包，尝试只读临时解包图标（不写入游戏目录）..."
                $extractedDirs = @(Extract-CollectibleIconsToTemp -GameRoot $extractRoot -TempWorkDir $tempWorkDir -ExtractorPath $MockExtractorPath)
                if ($extractedDirs.Count -gt 0) {
                    foreach ($ed in $extractedDirs) {
                        $edNorm = ([string]$ed).Replace('\', '/').ToLowerInvariant()
                        if ($edNorm -match '/gfx/ui/stage$') {
                            if (-not ($portraitDirs.Stage -contains $ed)) { $portraitDirs.Stage += $ed }
                        } elseif ($edNorm -match '/gfx/ui/boss$') {
                            if (-not ($portraitDirs.Boss -contains $ed)) { $portraitDirs.Boss += $ed }
                        } elseif ($edNorm -match '/gfx/ui/main menu/savedrawings$') {
                            if (-not ($portraitDirs.Saved -contains $ed)) { $portraitDirs.Saved += $ed }
                        } elseif (-not ($gameDirs -contains $ed)) {
                            $gameDirs += $ed
                        }
                    }
                    Write-Output "[icons] ResourceExtractor 临时解包提取图标目录数：$($extractedDirs.Count)"
                } else {
                    Write-Output "[icons][警告] ResourceExtractor 临时解包未取得图标。"
                }
            } catch {
                Write-Output "[icons][警告] ResourceExtractor 临时解包失败：$($_.Exception.Message)"
            }
        }

    $total = $catalog.items.Count
    $already = 0
    $fromLocal = 0
    $fromWiki = 0
    $failed = 0
    $skippedByLimit = 0
    $attemptedRemote = 0
    $huiji403Streak = 0
    $huijiBlocked = $false

    foreach ($item in $catalog.items) {
        $id = [int]$item.id
        $destPng = Join-Path $IconsDir "$id.png"
        $destWebp = Join-Path $IconsDir "$id.webp"
        if ((Test-Path $destPng) -or (Test-Path $destWebp)) {
            $already++
            continue
        }

        # 优先级 1：从本地游戏已有文件复制
        $localPath = Find-LocalIconForItem -Item $item -GameItemDirs $gameDirs
        if ($null -ne $localPath) {
            $bytes = [System.IO.File]::ReadAllBytes($localPath)
            $localFmt = Get-ImageFormatFromBytes -Bytes $bytes
            if ($null -ne $localFmt) {
                $dest = Join-Path $IconsDir "$id.$localFmt"
                Save-IconBytesAtomic -DestPath $dest -Bytes $bytes
                $fromLocal++
                continue
            }
        }

        # 优先级 2：用户点击触发后，从模拟源、Official Wiki 或灰机 Wiki 下载
        if ($MaxDownloads -gt 0 -and $attemptedRemote -ge $MaxDownloads) {
            $skippedByLimit++
            continue
        }
        $attemptedRemote++

        try {
            $imgBytes = $null
            if ($mockMap.Count -gt 0) {
                $key = "$id"
                if ($mockMap.ContainsKey($key)) {
                    $mockFile = $mockMap[$key]
                    if (Test-Path $mockFile) {
                        $imgBytes = [System.IO.File]::ReadAllBytes($mockFile)
                    }
                }
            } else {
                # 优先 Official Wiki（bindingofisaacrebirth.wiki.gg），避免灰机 Wiki Cloudflare 403 阻断
                $officialUrl = $null
                try {
                    $officialUrl = Resolve-OfficialWikiIconUrlForItem -Item $item
                } catch {
                    $officialUrl = $null
                }
                if (-not [string]::IsNullOrWhiteSpace($officialUrl)) {
                    try {
                        $imgBytes = Invoke-SafeWebBytes -Url $officialUrl
                    } catch {
                        $imgBytes = $null
                    }
                }

                # Official Wiki 未命中时回退灰机 Wiki；连续 403 后停止无意义重试
                if ($null -eq $imgBytes -and -not $huijiBlocked) {
                    try {
                        $url = Resolve-HuijiIconUrlForItem -Item $item
                        $huiji403Streak = 0
                        if (-not [string]::IsNullOrWhiteSpace($url)) {
                            $imgBytes = Invoke-SafeWebBytes -Url $url
                        }
                    } catch {
                        if (Test-ForbiddenError -ErrorRecord $_) {
                            $huiji403Streak++
                            if ($huiji403Streak -ge 3) {
                                $huijiBlocked = $true
                                Write-Output "[icons][提示] 灰机 Wiki 连续返回 403（Cloudflare 拦截），已停止后续灰机 Wiki 请求，继续使用 Official Wiki 回退。"
                            } elseif ($huiji403Streak -eq 1) {
                                Write-Output "[icons][提示] 灰机 Wiki 返回 403（Cloudflare 拦截），后续优先使用 Official Wiki 回退。"
                            }
                        } else {
                            Write-Output "[icons][跳过] C$id 灰机 Wiki 请求失败：$($_.Exception.Message)"
                        }
                    }
                }
                Start-Sleep -Milliseconds 120
            }

            $imgFmt = Get-ImageFormatFromBytes -Bytes $imgBytes
            if ($null -ne $imgFmt) {
                $dest = Join-Path $IconsDir "$id.$imgFmt"
                Save-IconBytesAtomic -DestPath $dest -Bytes $imgBytes
                $fromWiki++
            } else {
                $failed++
            }
        } catch {
            $failed++
            Write-Output "[icons][跳过] C$id 补图失败：$($_.Exception.Message)"
        }
    }

    Write-Output "[icons] 完成：全库 $total 件 | 已有 $already | 本地游戏补齐 $fromLocal | 灰机 Wiki 补齐 $fromWiki | 未取得/失败 $failed | 限额跳过 $skippedByLimit"

    # 角色头像（34 名角色，含 17 名堕化角色）
    $charPresent = 0
    for ($cid = 0; $cid -le 33; $cid++) {
        $dest = Join-Path $charDir "$cid.png"
        if (Test-Path -LiteralPath $dest) {
            $charPresent++
            continue
        }
        $src = Find-LocalPortraitFile -Dirs $portraitDirs.Stage -FileName $charFileNames[$cid]
        if ($null -ne $src) {
            try {
                $bytes = [System.IO.File]::ReadAllBytes($src)
                if ($null -ne (Get-ImageFormatFromBytes -Bytes $bytes)) {
                    Save-IconBytesAtomic -DestPath $dest -Bytes $bytes
                    $charPresent++
                }
            } catch {
                Write-Output "[icons][跳过] 角色 $cid 头像复制失败：$($_.Exception.Message)"
            }
        }
    }

    # 首领 / 通关目标头像（12 个）
    $bossPresent = 0
    foreach ($spec in $bossPortraitSpecs) {
        $dest = Join-Path $bossDir "$($spec.Key).png"
        if (Test-Path -LiteralPath $dest) {
            $bossPresent++
            continue
        }
        $src = $null
        foreach ($cand in $spec.Candidates) {
            $dirs = @()
            if ($cand.Group -eq "Boss") { $dirs = $portraitDirs.Boss }
            elseif ($cand.Group -eq "Saved") { $dirs = $portraitDirs.Saved }
            elseif ($cand.Group -eq "Stage") { $dirs = $portraitDirs.Stage }
            $src = Find-LocalPortraitFile -Dirs $dirs -FileName $cand.Name
            if ($null -ne $src) { break }
        }
        if ($null -ne $src) {
            try {
                $bytes = [System.IO.File]::ReadAllBytes($src)
                if ($null -ne (Get-ImageFormatFromBytes -Bytes $bytes)) {
                    Save-IconBytesAtomic -DestPath $dest -Bytes $bytes
                    $bossPresent++
                }
            } catch {
                Write-Output "[icons][跳过] 首领 $($spec.Key) 头像复制失败：$($_.Exception.Message)"
            }
        }
    }

    Write-Output "[icons] 角色与首领头像：角色 $charPresent/34 | 首领 $bossPresent/12"
    } finally {
        if ($null -ne $tempWorkDir -and (Test-Path -LiteralPath $tempWorkDir)) {
            Remove-Item -LiteralPath $tempWorkDir -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}

function Get-EffectiveUpdatesDir {
    if (-not [string]::IsNullOrWhiteSpace($UpdatesDir)) {
        return $UpdatesDir
    }
    if (-not [string]::IsNullOrWhiteSpace($env:LOCALAPPDATA)) {
        return (Join-Path (Join-Path $env:LOCALAPPDATA "IsaacAtlas") "updates")
    }
    return (Join-Path $BaseDir "updates")
}

function Get-FileSha256Hex {
    param([string]$Path)
    $sha = [System.Security.Cryptography.SHA256]::Create()
    try {
        $fs = [System.IO.File]::OpenRead($Path)
        try {
            $hash = $sha.ComputeHash($fs)
            return ([System.BitConverter]::ToString($hash).Replace("-", "").ToLowerInvariant())
        } finally {
            $fs.Dispose()
        }
    } finally {
        $sha.Dispose()
    }
}

function Wait-TargetProcessExit {
    param([int]$PidToWait, [int]$MaxWaitSec = 15)
    if ($PidToWait -le 0) { return }
    $deadline = (Get-Date).AddSeconds($MaxWaitSec)
    while ((Get-Date) -lt $deadline) {
        $proc = Get-Process -Id $PidToWait -ErrorAction SilentlyContinue
        if ($null -eq $proc) { break }
        Start-Sleep -Milliseconds 250
    }
    Start-Sleep -Milliseconds 300
}

function Write-ColdUpdateStatusJson {
    param(
        [string]$Dir,
        [bool]$Success,
        [string]$Action,
        [string]$FromVer,
        [string]$ToVer,
        [string]$Message,
        [string]$RollbackPath = ""
    )
    if (-not (Test-Path -LiteralPath $Dir)) {
        New-Item -ItemType Directory -Force -Path $Dir | Out-Null
    }
    $obj = [ordered]@{
        success      = $Success
        action       = $Action
        from_version = $FromVer
        to_version   = $ToVer
        timestamp    = (Get-Date).ToString("yyyy-MM-dd HH:mm:ss")
        message      = $Message
        rollback_dir = $RollbackPath
    }
    $json = $obj | ConvertTo-Json -Depth 4
    Write-Utf8NoBomFile -Path (Join-Path $Dir "last_cold_update.json") -Content $json
}

function Run-AppCheck {
    $defaultReleaseApi = "https://api.github.com/repos/94ANTIMe/IssacAtlas/releases/latest"
    $defaultRawManifest = "https://raw.githubusercontent.com/94ANTIMe/IssacAtlas/main/update_manifest.json"
    $defaultGitCodeManifest = "https://raw.gitcode.com/ANTIMelody/IssacAtlas/raw/main/update_manifest.json"

    $isDefaultUrl = [string]::IsNullOrWhiteSpace($ManifestUrl) -or
        ($ManifestUrl.Trim() -ieq $defaultReleaseApi) -or
        ($ManifestUrl.Trim() -ieq $defaultRawManifest) -or
        ($ManifestUrl.Trim() -ieq $defaultGitCodeManifest)

    if (-not $isDefaultUrl) {
        $targetUrl = $ManifestUrl.Trim()
        if ($targetUrl -match '^https?://') {
            $raw = Invoke-SafeWebText -Url $targetUrl
            Write-Output $raw
            return
        } elseif (Test-Path -LiteralPath $targetUrl) {
            $file = (Resolve-Path -LiteralPath $targetUrl).ProviderPath
            $raw = [System.IO.File]::ReadAllText($file, [System.Text.Encoding]::UTF8)
            $local = $raw | ConvertFrom-Json
            if ($local.PSObject.Properties['portable_zip_url'] -and $local.portable_zip_url -eq 'IsaacAtlas-win64-portable.zip') {
                $local.portable_zip_url = Join-Path (Split-Path -Parent $file) 'IsaacAtlas-win64-portable.zip'
                if ($local.PSObject.Properties['catalog_url'] -and $local.catalog_url -eq 'IsaacAtlas-win64-portable/data/offline_catalog.json') {
                    $local.catalog_url = Join-Path (Split-Path -Parent $file) $local.catalog_url
                }
                $raw = $local | ConvertTo-Json -Depth 8
            }
            Write-Output $raw
            return
        } else {
            throw "无法访问更新清单地址：$targetUrl"
        }
    }

    # 双源并发测速：同时竞速 GitCode 国内源 与 GitHub Raw 清单（绕开 api.github.com 匿名 403 限流），选择响应最快且有效的一方
    $candidates = @(
        @{ name = "GitCode 国内源"; url = $defaultGitCodeManifest },
        @{ name = "GitHub 官方源"; url = $defaultRawManifest }
    )

    $jobs = @()
    foreach ($c in $candidates) {
        $j = Start-Job -ScriptBlock {
            param($name, $url)
            $sw = [System.Diagnostics.Stopwatch]::StartNew()
            try {
                [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
                $req = [System.Net.HttpWebRequest]::Create($url)
                $req.Timeout = 12000
                $req.ReadWriteTimeout = 12000
                $req.UserAgent = "IsaacAtlas-Updater"
                $resp = $req.GetResponse()
                try {
                    $sr = New-Object System.IO.StreamReader($resp.GetResponseStream(), [System.Text.Encoding]::UTF8)
                    $txt = $sr.ReadToEnd()
                    $sr.Close()
                } finally {
                    $resp.Close()
                }
                $sw.Stop()
                return @{ ok = $true; name = $name; url = $url; ms = [int]$sw.ElapsedMilliseconds; raw = $txt }
            } catch {
                $sw.Stop()
                return @{ ok = $false; name = $name; url = $url; ms = [int]$sw.ElapsedMilliseconds; err = $_.Exception.Message }
            }
        } -ArgumentList $c.name, $c.url
        $jobs += $j
    }

    $winner = $null
    $deadline = (Get-Date).AddSeconds(15)
    try {
        while ((Get-Date) -lt $deadline) {
            $doneJobs = @($jobs | Where-Object { $_.State -eq 'Completed' -or $_.State -eq 'Failed' })
            foreach ($dj in $doneJobs) {
                if ($dj.State -eq 'Completed') {
                    $res = Receive-Job -Job $dj -ErrorAction SilentlyContinue
                    if ($res -and $res.ok -and -not [string]::IsNullOrWhiteSpace($res.raw)) {
                        try {
                            $parsed = $res.raw | ConvertFrom-Json
                            if ($null -ne $parsed -and $parsed.PSObject.Properties['app_version']) {
                                $winner = $res
                                break
                            }
                        } catch { }
                    }
                }
            }
            if ($winner) { break }
            if ($doneJobs.Count -eq $jobs.Count) { break }
            Start-Sleep -Milliseconds 120
        }
    } finally {
        foreach ($j in $jobs) {
            Stop-Job -Job $j -ErrorAction SilentlyContinue | Out-Null
            Remove-Job -Job $j -Force -ErrorAction SilentlyContinue | Out-Null
        }
    }

    if ($winner) {
        try {
            $obj = $winner.raw | ConvertFrom-Json
            if ($null -ne $obj -and $obj.PSObject.Properties['app_version']) {
                $obj | Add-Member -NotePropertyName "mirror_name" -NotePropertyValue $winner.name -Force
                $obj | Add-Member -NotePropertyName "mirror_latency_ms" -NotePropertyValue $winner.ms -Force
                Write-Output ($obj | ConvertTo-Json -Depth 6)
                return
            }
        } catch { }
        Write-Output $winner.raw
        return
    }

    # 双源均未即时返回时，最后回退到 GitHub raw 清单
    $rawFallback = Invoke-SafeWebText -Url $defaultRawManifest
    Write-Output $rawFallback
}

function Run-AppApply {
    if ([string]::IsNullOrWhiteSpace($PackageZip)) {
        throw "缺少 -PackageZip 参数（支持本地便携 .zip 或 https:// 下载地址）。"
    }

    $updDir = Get-EffectiveUpdatesDir
    if (-not (Test-Path -LiteralPath $updDir)) {
        New-Item -ItemType Directory -Force -Path $updDir | Out-Null
    }

    $zipPath = $PackageZip
    $downloadedTmp = $null
    $stageDir = Join-Path ([System.IO.Path]::GetTempPath()) ("isaac_atlas_cold_" + [System.Guid]::NewGuid().ToString("N"))

    try {
        if ($PackageZip -match '^https?://') {
            Write-Output "[cold-update] 正在下载新版便携包：$PackageZip"
            $bytes = Invoke-SafeWebBytes -Url $PackageZip
            $downloadedTmp = Join-Path $updDir ("download_" + (Get-Date).ToString("yyyyMMdd_HHmmss") + ".zip")
            [System.IO.File]::WriteAllBytes($downloadedTmp, $bytes)
            $zipPath = $downloadedTmp
        }

        if (-not (Test-Path -LiteralPath $zipPath)) {
            throw "未找到便携更新包：$zipPath"
        }

        $actualSha = Get-FileSha256Hex -Path $zipPath
        Write-Output "[cold-update] 更新包 SHA-256：$actualSha"
        if (-not [string]::IsNullOrWhiteSpace($ExpectedSha256)) {
            $cleanExp = $ExpectedSha256.Trim().ToLowerInvariant() -replace '^sha256:', ''
            if ($actualSha -ne $cleanExp) {
                throw "便携包 SHA-256 校验失败：期望 $cleanExp，实际 $actualSha"
            }
            Write-Output "[cold-update] SHA-256 完整性校验通过。"
        }

        New-Item -ItemType Directory -Force -Path $stageDir | Out-Null
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        [System.IO.Compression.ZipFile]::ExtractToDirectory($zipPath, $stageDir)

        # 兼容根目录直放或单层子目录包裹的 ZIP 结构
        $sourceRoot = $stageDir
        if (-not (Test-Path -LiteralPath (Join-Path $sourceRoot "isaac-atlas-desktop.exe")) -and
            -not (Test-Path -LiteralPath (Join-Path $sourceRoot "isaac-atlas.exe"))) {
            $subDirs = @(Get-ChildItem -LiteralPath $stageDir -Directory)
            if ($subDirs.Count -eq 1) {
                $sourceRoot = $subDirs[0].FullName
            }
        }
        if (-not (Test-Path -LiteralPath (Join-Path $sourceRoot "isaac-atlas-desktop.exe")) -and
            -not (Test-Path -LiteralPath (Join-Path $sourceRoot "isaac-atlas.exe"))) {
            throw "无效的更新包：压缩包内未找到 isaac-atlas-desktop.exe 或 isaac-atlas.exe。"
        }

        # 等待旧主程序退出释放 EXE 文件锁
        Wait-TargetProcessExit -PidToWait $TargetPid -MaxWaitSec 15

        # 创建回滚快照（仅备份公开程序文件，绝不动用户个人数据）
        $ts = (Get-Date).ToString("yyyyMMdd_HHmmss")
        $rbDir = Join-Path $updDir ("rollback_" + $ts)
        New-Item -ItemType Directory -Force -Path $rbDir | Out-Null

        $managedFiles = @(
            "isaac-atlas-desktop.exe",
            "isaac-atlas.exe",
            "data\offline_catalog.json",
            "sql\schema.sql",
            "update.ps1",
            "README.md",
            "LICENSE_NOTICES.md"
        )

        foreach ($rel in $managedFiles) {
            $existing = Join-Path $BaseDir $rel
            if (Test-Path -LiteralPath $existing) {
                $rbTarget = Join-Path $rbDir $rel
                $rbParent = Split-Path -Parent $rbTarget
                if ($rbParent -and -not (Test-Path -LiteralPath $rbParent)) {
                    New-Item -ItemType Directory -Force -Path $rbParent | Out-Null
                }
                Copy-Item -LiteralPath $existing -Destination $rbTarget -Force
            }
        }
        $rbMeta = [ordered]@{
            from_version = $(if ([string]::IsNullOrWhiteSpace($FromVersion)) { "unknown" } else { $FromVersion })
            to_version   = $(if ([string]::IsNullOrWhiteSpace($ToVersion)) { "new" } else { $ToVersion })
            created_at   = (Get-Date).ToString("yyyy-MM-dd HH:mm:ss")
            base_dir     = $BaseDir
        } | ConvertTo-Json -Depth 3
        Write-Utf8NoBomFile -Path (Join-Path $rbDir "rollback_meta.json") -Content $rbMeta

        # 替换公开文件并自动代入包内内置 icons/；若中途任意失败立即自动回滚！
        $copiedCount = 0
        $iconsCopied = 0
        try {
            foreach ($rel in $managedFiles) {
                $src = Join-Path $sourceRoot $rel
                if (-not (Test-Path -LiteralPath $src)) { continue }
                $dst = Join-Path $BaseDir $rel
                $dstParent = Split-Path -Parent $dst
                if ($dstParent -and -not (Test-Path -LiteralPath $dstParent)) {
                    New-Item -ItemType Directory -Force -Path $dstParent | Out-Null
                }
                Copy-Item -LiteralPath $src -Destination $dst -Force
                $copiedCount++
            }
            $srcIconsDir = Join-Path $sourceRoot "icons"
            if (Test-Path -LiteralPath $srcIconsDir -PathType Container) {
                $dstIconsDir = Join-Path $BaseDir "icons"
                if (-not (Test-Path -LiteralPath $dstIconsDir)) {
                    New-Item -ItemType Directory -Force -Path $dstIconsDir | Out-Null
                }
                $iconFiles = @(Get-ChildItem -LiteralPath $srcIconsDir -Recurse -File | Where-Object {
                    $_.Extension -ieq ".png" -or $_.Extension -ieq ".webp"
                })
                foreach ($ic in $iconFiles) {
                    $relIcon = $ic.FullName.Substring($srcIconsDir.Length).TrimStart('\', '/')
                    $dstIcon = Join-Path $dstIconsDir $relIcon
                    $dstIconParent = Split-Path -Parent $dstIcon
                    if ($dstIconParent -and -not (Test-Path -LiteralPath $dstIconParent)) {
                        New-Item -ItemType Directory -Force -Path $dstIconParent | Out-Null
                    }
                    Copy-Item -LiteralPath $ic.FullName -Destination $dstIcon -Force
                    $iconsCopied++
                }
                Write-Output "[cold-update] 已自动代入内置图标 $iconsCopied 张至 $dstIconsDir。"
            }
            $srcModDir = Join-Path $sourceRoot "mods\isaac_atlas_hud"
            if (Test-Path -LiteralPath $srcModDir -PathType Container) {
                $dstModDir = Join-Path $BaseDir "mods\isaac_atlas_hud"
                if (-not (Test-Path -LiteralPath $dstModDir)) {
                    New-Item -ItemType Directory -Force -Path $dstModDir | Out-Null
                }
                $modFiles = @(Get-ChildItem -LiteralPath $srcModDir -Recurse -File)
                foreach ($mf in $modFiles) {
                    $relMod = $mf.FullName.Substring($srcModDir.Length).TrimStart('\', '/')
                    $dstMod = Join-Path $dstModDir $relMod
                    $dstModParent = Split-Path -Parent $dstMod
                    if ($dstModParent -and -not (Test-Path -LiteralPath $dstModParent)) {
                        New-Item -ItemType Directory -Force -Path $dstModParent | Out-Null
                    }
                    Copy-Item -LiteralPath $mf.FullName -Destination $dstMod -Force
                }
                Write-Output "[cold-update] 已递归同步内置原生 HUD 模组文件 $($modFiles.Count) 个至 $dstModDir。"
            }
        } catch {
            Write-Output "[cold-update][回滚] 写入新版失败，正在自动还原旧版本：$($_.Exception.Message)"
            foreach ($rel in $managedFiles) {
                $rbSrc = Join-Path $rbDir $rel
                if (Test-Path -LiteralPath $rbSrc) {
                    $dst = Join-Path $BaseDir $rel
                    Copy-Item -LiteralPath $rbSrc -Destination $dst -Force -ErrorAction SilentlyContinue
                }
            }
            Write-ColdUpdateStatusJson -Dir $updDir -Success $false -Action "apply" -FromVer $FromVersion -ToVer $ToVersion -Message ("冷更新失败并已自动回滚：" + $_.Exception.Message) -RollbackPath $rbDir
            throw
        }

        $iconNote = if ($iconsCopied -gt 0) { "，并已自动代入内置图标 $iconsCopied 张" } else { "" }
        $msg = "冷更新成功：已替换 $copiedCount 个程序/公开文件$iconNote，旧版本已快照备份至 $rbDir。"
        Write-ColdUpdateStatusJson -Dir $updDir -Success $true -Action "apply" -FromVer $FromVersion -ToVer $ToVersion -Message $msg -RollbackPath $rbDir
        Write-Output "[cold-update] $msg"

        if (-not $NoRestart) {
            $exeToStart = $RestartExe
            if ([string]::IsNullOrWhiteSpace($exeToStart)) {
                $exeToStart = Join-Path $BaseDir "isaac-atlas-desktop.exe"
            }
            if (Test-Path -LiteralPath $exeToStart) {
                Start-Process -FilePath $exeToStart -WorkingDirectory $BaseDir | Out-Null
            }
        }
    } finally {
        if (Test-Path -LiteralPath $stageDir) {
            Remove-Item -LiteralPath $stageDir -Recurse -Force -ErrorAction SilentlyContinue
        }
        if ($null -ne $downloadedTmp -and (Test-Path -LiteralPath $downloadedTmp)) {
            Remove-Item -LiteralPath $downloadedTmp -Force -ErrorAction SilentlyContinue
        }
    }
}

function Run-AppRollback {
    if ([string]::IsNullOrWhiteSpace($RollbackDir) -or -not (Test-Path -LiteralPath $RollbackDir)) {
        throw "未找到有效的回滚目录：$RollbackDir"
    }
    $updDir = Get-EffectiveUpdatesDir
    Wait-TargetProcessExit -PidToWait $TargetPid -MaxWaitSec 15

    $managedFiles = @(
        "isaac-atlas-desktop.exe",
        "isaac-atlas.exe",
        "data\offline_catalog.json",
        "sql\schema.sql",
        "update.ps1",
        "README.md",
        "LICENSE_NOTICES.md"
    )
    $restored = 0
    foreach ($rel in $managedFiles) {
        $src = Join-Path $RollbackDir $rel
        if (-not (Test-Path -LiteralPath $src)) { continue }
        $dst = Join-Path $BaseDir $rel
        $dstParent = Split-Path -Parent $dst
        if ($dstParent -and -not (Test-Path -LiteralPath $dstParent)) {
            New-Item -ItemType Directory -Force -Path $dstParent | Out-Null
        }
        Copy-Item -LiteralPath $src -Destination $dst -Force
        $restored++
    }
    if ($restored -eq 0) {
        throw "回滚目录内没有可恢复的程序文件：$RollbackDir"
    }
    $msg = "已成功回滚至上一程序版本（恢复 $restored 个文件）。"
    Write-ColdUpdateStatusJson -Dir $updDir -Success $true -Action "rollback" -FromVer $FromVersion -ToVer $ToVersion -Message $msg -RollbackPath $RollbackDir
    Write-Output "[cold-rollback] $msg"

    if (-not $NoRestart) {
        $exeToStart = $RestartExe
        if ([string]::IsNullOrWhiteSpace($exeToStart)) {
            $exeToStart = Join-Path $BaseDir "isaac-atlas-desktop.exe"
        }
        if (Test-Path -LiteralPath $exeToStart) {
            Start-Process -FilePath $exeToStart -WorkingDirectory $BaseDir | Out-Null
        }
    }
}

try {
    switch ($Mode) {
        "catalog"      { Run-CatalogUpdate }
        "icons"        { Run-IconsUpdate }
        "app-check"    { Run-AppCheck }
        "app-apply"    { Run-AppApply }
        "app-rollback" { Run-AppRollback }
    }
    exit 0
} catch {
    Write-Error "[错误] $($_.Exception.Message)"
    exit 1
}
