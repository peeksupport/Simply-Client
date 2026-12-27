$repo = 'https://github.com/peeksupport/Simply-Client.git'
function Run { git @args; if ($LASTEXITCODE -ne 0) { Write-Host "ERROR en: git $args" -ForegroundColor Red; exit 1 } }
if (-not (Get-Command git -ErrorAction SilentlyContinue)) { Write-Host 'Instala Git: https://git-scm.com/download/win'; exit 1 }
if (-not (Test-Path .git)) { Run init }
if ((git remote) -contains 'origin') { Run remote set-url origin $repo } else { Run remote add origin $repo }
if (-not (git config user.name)) { Run config user.name 'peeksupport' }
if (-not (git config user.email)) { Run config user.email 'peeksupport@users.noreply.github.com' }

$heads = git ls-remote origin refs/heads/main
if ($LASTEXITCODE -ne 0) { Write-Host 'No se pudo conectar con GitHub.' -ForegroundColor Red; exit 1 }
if ($heads) { Run fetch origin main; Run reset -q --mixed FETCH_HEAD }

# Siguiente version: nunca repite una ya publicada
$conf = Join-Path $PWD 'src-tauri\tauri.conf.json'
$text = [IO.File]::ReadAllText($conf)
$version = [version]([regex]::Match($text, '"version":\s*"([\d.]+)"').Groups[1].Value)
$tags = git ls-remote --tags origin | ForEach-Object { if ($_ -match 'refs/tags/v(\d+\.\d+\.\d+)$') { [version]$Matches[1] } }
$last = $tags | Sort-Object | Select-Object -Last 1
if ($last -and $last -ge $version) { $version = [version]::new($last.Major, $last.Minor, $last.Build + 1) }
$text = [regex]::Replace($text, '"version":\s*"[\d.]+"', "`"version`": `"$version`"")
[IO.File]::WriteAllText($conf, $text)

Run add --ignore-removal .
git diff --cached --quiet
if ($LASTEXITCODE -eq 0) { Run commit --allow-empty -m "v$version" } else { Run commit -m "v$version" }
Run push origin HEAD:main
Write-Host "Subido v$version. GitHub compila y publica el release en unos minutos:" -ForegroundColor Green
Write-Host 'https://github.com/peeksupport/Simply-Client/actions'
