param([string]$Runner = "$PSScriptRoot/../windows/pc/Medir-PC.ps1")
$ErrorActionPreference='Stop'
$tokens=$null; $errors=$null
[void][System.Management.Automation.Language.Parser]::ParseFile((Resolve-Path $Runner).Path,[ref]$tokens,[ref]$errors)
if ($errors.Count) {throw ($errors | Out-String)}
$text=Get-Content -LiteralPath $Runner -Raw
$cs=[regex]::Match($text,"(?s)Add-Type @'\r?\n(.*?)\r?\n'@").Groups[1].Value
if(-not $cs) {throw 'C# bridge not found'}
Add-Type -TypeDefinition $cs
# Do not invoke any Win32 API on the preparation machine.
& $Runner -SelfTest
if($LASTEXITCODE -ne 0) {throw 'SelfTest failed'}
Write-Output 'Parser PASS; C# bridge COMPILED (Win32 NOT invoked); self-tests PASS.'
