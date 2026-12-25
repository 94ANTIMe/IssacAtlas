. .\Isaac-CN-Repair\repair.ps1 -LibraryOnly
$real=@(Find-Games)[0]
$Game="$env:TEMP\模拟 以撒 $([guid]::NewGuid())"
$vault="$Game\history"
function Assert-Case($b){if(!$b){throw "失败 $($MyInvocation.ScriptLineNumber)"}}
function Assert-Rejected($block){$err=$false;try{& $block}catch{$err=$true;Write-Host $_};Assert-Case $err}
function Test-Running {$false}
foreach($sub in 'resources\packed','mods\cn_rep+_3568677664','mods\external item descriptions_836319872\descriptions\rep','data\external item descriptions'){[IO.Directory]::CreateDirectory("$Game\$sub")|Out-Null}
[IO.File]::WriteAllText("$Game\isaac-ng.exe",'sample')
$x=Get-Entry 1
[IO.File]::WriteAllText($x.Path,'original')
Assert-Case (!(Get-Entry 1).Can)
Copy-Item -LiteralPath ($x.Source.Replace($Game,$real)) -Destination $x.Source
$x=Get-Entry 1
Assert-Case ($x.Can -and !$x.Selected)
Set-Entry $x
Assert-Case (!(Get-Entry 1).Can)
$h=(Get-ChildItem $vault)[0].FullName
Set-Entry (Get-Entry 1) $h
Assert-Case ([IO.File]::ReadAllText($x.Path) -eq 'original')
Assert-Rejected {Set-Entry (Get-Entry 1) $h}
[IO.File]::WriteAllText("$Game\mods\external item descriptions_836319872\descriptions\rep\zh_cn.lua",'fixture')
$p=(Get-Entry 2).Path
$s=[IO.File]::ReadAllText($p.Replace($Game,$real)).Replace('"zh_cn"','"auto"')
[IO.File]::WriteAllText($p,$s)
[IO.File]::WriteAllText((Get-Entry 3).Path,'{"Language":"ja_jp"}')
[IO.File]::WriteAllText((Get-Entry 4).Path,'{')
Assert-Case (!(Get-Entry 3).Selected -and !(Get-Entry 4).Can)
Set-Entry (Get-Entry 2)
Assert-Case ((Read-Lang $p).Lang -eq 'zh_cn')
$h=(Get-ChildItem $vault|Sort-Object Name -Descending|Select-Object -First 1).FullName
[IO.File]::WriteAllText($p,([IO.File]::ReadAllText($p).Insert(1,'"MySize":44,')))
Set-Entry (Get-Entry 2) $h
Assert-Case ([IO.File]::ReadAllText($p) -ceq $s.Insert(1,'"MySize":44,'))
$vault=$p
Assert-Rejected {Set-Entry (Get-Entry 2)}
function Test-Running {$true}
Assert-Rejected {Set-Entry (Get-Entry 2)}
Assert-Case ((Read-Lang $p).Lang -eq 'auto')
Write-Host 'PASS'
