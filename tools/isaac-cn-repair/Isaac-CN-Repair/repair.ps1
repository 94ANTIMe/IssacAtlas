param([string]$Game,[switch]$ScanOnly,[switch]$LibraryOnly)
$ErrorActionPreference='Stop'
$vault=Join-Path $env:LOCALAPPDATA 'Isaac-CN-Repair\History'
$utf=New-Object Text.UTF8Encoding($false,$true)
function Find-Games {
 $roots=@((Get-ItemProperty HKCU:\Software\Valve\Steam -ErrorAction SilentlyContinue).SteamPath,(Get-ItemProperty 'HKLM:\SOFTWARE\WOW6432Node\Valve\Steam' -ErrorAction SilentlyContinue).InstallPath)
 foreach($r in @($roots)){
  if(!$r){continue}
  $f="$r\steamapps\libraryfolders.vdf"
  if([IO.File]::Exists($f)){foreach($m in [regex]::Matches([IO.File]::ReadAllText($f),'(?im)^\s*"(?:path|\d+)"\s*"([^"]+)"')){$roots+=$m.Groups[1].Value.Replace('\\','\')}}
 }
 foreach($r in $roots){
  if(!$r){continue}
  $dir="$r\steamapps\common\The Binding of Isaac Rebirth"
  if([IO.File]::Exists("$dir\isaac-ng.exe")){[IO.Path]::GetFullPath($dir)}
 }
}
function Get-Digest($p){(Get-FileHash -LiteralPath $p -Algorithm SHA256).Hash}
function Test-Running { [bool](Get-Process -Name isaac-ng -ErrorAction SilentlyContinue) }
function Read-Lang($p){
 $s=$utf.GetString([IO.File]::ReadAllBytes($p))
 $obj=ConvertFrom-Json -InputObject ($s.TrimStart([char]65279))
 $matchesLang=[regex]::Matches($s,'("Language"\s*:\s*")([a-zA-Z0-9_-]+)"')
 if($matchesLang.Count -ne 1 -or $obj.Language -cne $matchesLang[0].Groups[2].Value -or $obj -is [array]){throw '无法识别 EID 语言字段'}
 [pscustomobject]@{Text=$s;Lang=$obj.Language;Part=$matchesLang[0].Groups[2];Title=$obj.TranslateItemName}
}
function Get-Entry($n){
 $eid="$Game\mods\external item descriptions_836319872"
 $source="$Game\mods\cn_rep+_3568677664\repentance_zh.a"
 $path="$Game\data\external item descriptions\save$($n-1).dat"
 $label="EID 槽位 $($n-1)"
 if($n -eq 1){$path="$Game\resources\packed\repentance_zh.a";$label='游戏中文资源'}
 $x=[pscustomobject]@{N=$n;Label=$label;Path=$path;Source=$source;Status='';Can=$false;Selected=$false;Hash='';SourceHash='';Lang='';Color='Yellow'}
 try{
  if(![IO.File]::Exists($path)){throw '未找到目标文件，跳过'}
  $x.Hash=Get-Digest $path
  if($n -eq 1){
   if(![IO.File]::Exists($source) -or (Get-Item -LiteralPath $source).Length -lt 1MB){throw '缺少 CN Patch 或资源不完整'}
   $x.SourceHash=Get-Digest $source
   if($x.Hash -eq $x.SourceHash){$x.Status='与手动汉化包一致';$x.Color='Green'}
   else{$x.Can=$true;$x.Status='内容不同，确认游戏为英文后手动选择'
    if([IO.File]::Exists("$Game\language_unlocker.dll") -or [IO.File]::Exists("$Game\bootstp.dll")){$x.Status='有完整补丁痕迹，覆盖可能影响原汉化'}
   }
  }else{
   if(![IO.File]::Exists("$eid\descriptions\rep\zh_cn.lua")){throw '未找到 EID 中文包'}
   $a=Read-Lang $path;$x.Lang=$a.Lang
   if($a.Lang -eq 'zh_cn'){$x.Status='简体中文';$x.Color='Green'}
   else{$x.Can=$true;$x.Status="已指定 $($a.Lang)，默认保留"
    if($a.Lang -eq 'auto'){
     $x.Status='自动跟随，若显示英文请手动选择'
     $opt=Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'My Games\Binding of Isaac Repentance+\options.ini'
     if([IO.File]::Exists($opt) -and [IO.File]::ReadAllText($opt) -match '(?m)^Language=0\s*$' -and ![IO.File]::Exists("$Game\language_unlocker.dll") -and ![IO.File]::Exists("$Game\bootstp.dll")){
      $x.Status='自动跟随英文设置，建议改为简中';$x.Selected=$true
     }
    }
   }
   if($a.Title -eq 1){$x.Status+='（标题单独设为英文，保留）';$x.Color='Yellow'}
  }
 }catch{$x.Status=$_.Exception.Message;$x.Color='DarkGray';$x.Can=$false;$x.Selected=$false}
 $x
}
function Set-Entry($x,$history=$null){
 if(Test-Running){throw '游戏运行中，请先退出游戏'}
 if(!$history -and !$x.Can){throw '此项无需修复或不可用'}
 $p=$x.Path
 if((Get-Digest $p) -ne $x.Hash){throw '文件已变化，请重新检测'}
 $exe=Get-Digest "$Game\isaac-ng.exe"
 $lang='zh_cn';$src=$x.Source;$expected=$x.SourceHash
 if($history){
  $meta=Get-Content -LiteralPath "$history\info.json" -Encoding UTF8 -Raw|ConvertFrom-Json
  $src="$history\original.bak"
  if($meta.Game -ne $Game -or $meta.N -ne $x.N -or (Get-Digest $src) -ne $meta.Before){throw '备份无效'}
  if($x.N -eq 1){
   if($exe -ne $meta.Exe -or $x.Hash -ne $meta.After){throw '游戏或资源已更新，跳过恢复'}
   $expected=$meta.Before
  }else{
   if((Read-Lang $p).Lang -ne $meta.NewLang){throw '语言已再次更改，跳过恢复'}
   $lang=(Read-Lang $src).Lang
  }
 }
 $dir=Join-Path $vault ((Get-Date -Format 'yyyyMMdd-HHmmss-fff')+'-'+[guid]::NewGuid().ToString('N').Substring(0,8))
 [IO.Directory]::CreateDirectory($dir)|Out-Null
 $bak="$dir\original.bak";[IO.File]::Copy($p,$bak)
 if((Get-Digest $bak) -ne $x.Hash){throw '备份校验失败'}
 $tmp=$p+'.'+[guid]::NewGuid().ToString('N')+'.tmp'
 try{
  if($x.N -eq 1){[IO.File]::Copy($src,$tmp)}
  else{
   $a=Read-Lang $bak
   $new=$a.Text.Remove($a.Part.Index,$a.Part.Length).Insert($a.Part.Index,$lang)
   [IO.File]::WriteAllBytes($tmp,$utf.GetBytes($new))
   if((Read-Lang $tmp).Lang -ne $lang){throw '配置验证失败'}
   $expected=Get-Digest $tmp
  }
  if(!$expected -or (Get-Digest $tmp) -ne $expected -or (Get-Digest $p) -ne $x.Hash -or (Test-Running)){throw '写入前校验失败或游戏已启动'}
  @{Game=$Game;N=$x.N;Label=$x.Label;Before=$x.Hash;After=$expected;Exe=$exe;NewLang=$lang;Action=$(if($history){'恢复'}else{'修复'})}|ConvertTo-Json|Set-Content -LiteralPath "$dir\info.json" -Encoding UTF8
  [IO.File]::Replace($tmp,$p,"$tmp.bak")
  if((Get-Digest $p) -ne $expected){throw "写入后验证失败，原件在 $bak"}
  [IO.File]::Delete("$tmp.bak")
  Write-Host "$($x.Label) 文件已验证。请进游戏核对主菜单和道具说明。" -ForegroundColor Green
 }finally{if([IO.File]::Exists($tmp)){[IO.File]::Delete($tmp)}}
}

function Show-History {
 $list=@()
 if(Test-Path -LiteralPath $vault){
  foreach($d in (Get-ChildItem -LiteralPath $vault -Directory|Sort-Object Name -Descending)){
   try{$a=Get-Content -LiteralPath "$($d.FullName)\info.json" -Raw -Encoding UTF8|ConvertFrom-Json
    if($a.Game -eq $Game -and $a.N -in (1..4)){$list+=$d;Write-Host "[$($list.Count)] $($d.Name) $($a.Action)前 $($a.Label)"}
   }catch{continue}
  }
 }
 if(!$list.Count){Write-Host '暂无备份';return}
 $i=Read-Host '选择备份序号，回车返回'
 if($i -match '^\d+$' -and [int]$i -in (1..$list.Count)){
  $dir=$list[[int]$i-1].FullName
  $n=(Get-Content -LiteralPath "$dir\info.json" -Raw -Encoding UTF8|ConvertFrom-Json).N
  if((Read-Host '还原所选项目？输入 Y 确认') -eq 'y'){Set-Entry (Get-Entry $n) $dir}
 }
}
if($LibraryOnly){return}
if(!$Game){
 $games=@(Find-Games|Sort-Object -Unique)
 if($games.Count -eq 1){$Game=$games[0]}else{$games|ForEach-Object {Write-Host $_}}
}
while($true){
 if(!$Game -or ![IO.File]::Exists("$Game\isaac-ng.exe")){
  Write-Host '请选择含 isaac-ng.exe 的游戏目录'
  if($ScanOnly){exit 2}
  $Game=(Read-Host '粘贴路径，回车退出').Trim('" ')
  if(!$Game){return};continue
 }
 $Game=[IO.Path]::GetFullPath($Game).TrimEnd('\')
 $rows=@(1..4|ForEach-Object {Get-Entry $_})
 do{
  Write-Host '==== Isaac CN Repair 1.0.0 | 以撒中文修复 ====' -ForegroundColor Cyan
  Write-Host $Game
  if(Test-Running){Write-Host '游戏运行中，仅检测' -ForegroundColor Yellow}
  foreach($x in $rows){
   $tick=if($x.Selected){'√'}elseif($x.Can){' '}else{'-'}
   Write-Host "[$($x.N)] [$tick] $($x.Label)  $($x.Status)" -ForegroundColor $x.Color
  }
  if($ScanOnly){return}
  Write-Host '[1-4] 切换选择  [5] 修复所选  [6] 重查  [7] 历史恢复  [8] 换目录  [9] 帮助  [0] 退出'
  $k=Read-Host '输入数字'
  if($null -eq $k -or $k -eq '0'){return}
  if($k -match '^[1-4]$'){$x=$rows[[int]$k-1];if($x.Can){$x.Selected=!$x.Selected}}
  elseif($k -eq '9'){Get-Content -LiteralPath "$PSScriptRoot\使用说明.txt" -Encoding UTF8}
  elseif($k -eq '8'){$Game=(Read-Host '游戏目录').Trim('" ')}
  elseif($k -eq '7'){try{Show-History}catch{Write-Host $_ -ForegroundColor Red}}
  elseif($k -eq '5'){
   $chosen=@($rows|Where-Object Selected)
   if(!$chosen.Count){Write-Host '请先选择需要修复的项目'}
   elseif((Read-Host "将备份并修改 $($chosen.Label -join '、')，输入 Y 确认") -eq 'y'){
    foreach($x in $chosen){try{Set-Entry $x}catch{Write-Host $_ -ForegroundColor Red}}
   }
  }
 }while($k -notin '5','6','7','8')
}

