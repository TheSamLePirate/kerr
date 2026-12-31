# Runs on the Windows test machine, as SYSTEM, at each boot (Google startup script). ASCII only: Windows PowerShell reads
# a file without BOM as ANSI. Reads its steps from the instance metadata, reports through a serial port: no open port, no
# secret, no credential. Format of the plan: plan.txt. Format of the reports: releve.py.
$ErrorActionPreference = 'Continue'
$R = 'C:\essai'
$meta = 'http://metadata.google.internal/computeMetadata/v1/instance/attributes/'
$fichierSerie = $null
# Rehearsal only: two lines, address of the plan and file that stands for the serial port.
$repetition = Test-Path "$R\repetition"
if ($repetition) { $meta, $fichierSerie = Get-Content "$R\repetition" }
$sansBom = New-Object Text.UTF8Encoding $false
$avecBom = New-Object Text.UTF8Encoding $true
foreach ($d in 'ordres', 'sorties', 'fait', 'envoi', 'envoye', 't') { New-Item -ItemType Directory -Force "$R\$d" | Out-Null }
$boot = [DateTime]::UtcNow.ToString('HHmmss')
$seq = 0
$port = $null
if (-not $fichierSerie) {
    foreach ($n in 'COM3', 'COM1') {
        try {
            $p = New-Object IO.Ports.SerialPort $n, 115200, 'None', 8, 'One'
            $p.WriteTimeout = 20000
            $p.Open()
            $p.Write("`nport $n`n")
            $port = $p
            Write-Host "KERR reports on $n"
            break
        } catch { Write-Host "KERR $n refused: $_" }
    }
}

function Emettre([string]$type, [string]$reste) {
    $script:seq++
    $corps = "$type $reste"
    $l = "KERR1 $boot $($script:seq) $($corps.Length) $corps`n"
    try {
        if ($fichierSerie) { [IO.File]::AppendAllText($fichierSerie, $l) } else { $port.Write($l) }
    } catch { Write-Host "KERR lost line $($script:seq): $_" }
}
function B64([string]$t) { [Convert]::ToBase64String($sansBom.GetBytes($t)) }
function Lire-Attribut([string]$nom) {
    $w = New-Object Net.WebClient
    $w.Encoding = $sansBom
    $w.Headers.Add('Metadata-Flavor', 'Google')
    try { $w.DownloadString($meta + $nom) } catch { $null } finally { $w.Dispose() }
}
function Lire-Octets([string]$f, [long]$de, [int]$max) {
    try { $s = New-Object IO.FileStream $f, 'Open', 'Read', 'ReadWrite,Delete' } catch { return , (New-Object byte[] 0) }
    try {
        $n = [int][Math]::Min($max, [Math]::Max(0, $s.Length - $de))
        $o = New-Object byte[] $n
        [void]$s.Seek($de, 'Begin')
        $lus = if ($n) { $s.Read($o, 0, $n) } else { 0 }
        if ($lus -lt $n) { $o = [byte[]]($o[0..($lus - 1)]) }
        return , $o
    } finally { $s.Dispose() }
}

function Lire-Plan([string]$texte) {
    $liste = @(); $e = $null
    foreach ($l in $texte -split "`r?`n") {
        if ($l -match '^### (\S+) (systeme|session) (\d+)((?: (?:calme|redemarre))*) \| (.+)$') {
            $e = @{ id = $Matches[1]; ou = $Matches[2]; delai = [int]$Matches[3]; options = $Matches[4]; titre = $Matches[5]; corps = New-Object Text.StringBuilder }
            $liste += $e
        } elseif ($e) { [void]$e.corps.AppendLine($l) }
    }
    , $liste
}

function Attendre-Session {
    $joueur = "$(Get-Content "$R\joueur.txt" -ErrorAction SilentlyContinue)".Trim()
    $limite = (Get-Date).AddSeconds($(if ($repetition) { 5 } else { 240 }))
    while ($joueur -and (Get-Date) -lt $limite) {
        $e = Get-Process explorer -IncludeUserName -ErrorAction SilentlyContinue | Where-Object { $_.UserName -like "*\$joueur" }
        if ($e) { if (-not $repetition) { Start-Sleep 3 }; return $joueur }
        Emettre 'V' ([DateTime]::UtcNow.ToString('s') + ' attend-session')
        Start-Sleep 3
    }
    $null
}

function Demarrer($e) {
    $id = $e.id
    $o = Lire-Attribut 'outils'
    if ($o) { [IO.File]::WriteAllText("$R\outils.ps1", $o, $avecBom) }
    [IO.File]::WriteAllText("$R\ordres\$id.ps1", ". $R\outils.ps1`r`n" + $e.corps.ToString(), $avecBom)
    [IO.File]::WriteAllText("$R\ordres\$id.cmd", "@echo off`r`npowershell -NoProfile -ExecutionPolicy Bypass -File $R\ordres\$id.ps1 > $R\sorties\$id.txt 2>&1`r`necho %errorlevel% > $R\fait\$id.code`r`n")
    New-Item -ItemType File -Force "$R\fait\$id.debut" | Out-Null
    Emettre 'D' "$id $([DateTime]::UtcNow.ToString('s')) $(B64 $e.titre)"
    Write-Host "KERR step $id"
    $joueur = $null
    if ($e.ou -eq 'session') {
        $joueur = Attendre-Session
        if (-not $joueur) { Emettre 'T' "$id 0 $(B64 "! pas de session ouverte, essai lance par le systeme`n")" }
    }
    $e.depart = Get-Date
    $e.lu = 0
    if ($joueur) {
        # A window of its own, minimised: the console must not cover the application. Priority 4: normal, tasks default to 7.
        $a = New-ScheduledTaskAction -Execute 'cmd.exe' -Argument "/c start /min cmd /c $R\ordres\$id.cmd"
        $q = New-ScheduledTaskPrincipal -UserId $joueur -LogonType Interactive -RunLevel Highest
        Register-ScheduledTask -TaskName "kerr-$id" -Action $a -Principal $q -Settings (New-ScheduledTaskSettingsSet -Priority 4) -Force | Out-Null
        Start-ScheduledTask -TaskName "kerr-$id"
    } else {
        $e.processus = Start-Process cmd.exe -ArgumentList "/c $R\ordres\$id.cmd" -WindowStyle Hidden -PassThru
    }
    $e
}

function Arreter($e) {
    Get-CimInstance Win32_Process -Filter "name='cmd.exe' or name='powershell.exe'" |
        Where-Object { $_.CommandLine -like "*\ordres\$($e.id).*" } | ForEach-Object { taskkill /PID $_.ProcessId /T /F } | Out-Null
}

function Pomper($e) {
    $f = "$R\sorties\$($e.id).txt"
    $o = Lire-Octets $f $e.lu 2400
    if ($o.Length) {
        Emettre 'T' "$($e.id) $($e.lu) $([Convert]::ToBase64String($o))"
        $e.lu += $o.Length
    }
    $o.Length
}

# Files left in envoi\ leave one block at a time, so that a step is never kept waiting by them.
$fichier = $null
function Envoyer-Bloc {
    if (-not $script:fichier) {
        $f = Get-ChildItem "$R\envoi" -File | Where-Object { $_.Extension -ne '.tmp' } | Sort-Object LastWriteTime | Select-Object -First 1
        if (-not $f) { return $false }
        $script:fichier = @{ nom = $f.Name; chemin = $f.FullName; taille = $f.Length; de = 0 }
        Emettre 'G' "$($f.Name) $($f.Length) $((Get-FileHash $f.FullName -Algorithm SHA256).Hash.ToLower())"
    }
    $x = $script:fichier
    $o = Lire-Octets $x.chemin $x.de 3000
    if ($o.Length) { Emettre 'F' "$($x.nom) $($x.de) $([Convert]::ToBase64String($o))" }
    $x.de += $o.Length
    if (-not $o.Length -or $x.de -ge $x.taille) {
        Move-Item $x.chemin "$R\envoye\$($x.nom)" -Force
        $script:fichier = $null
    }
    $true
}

Emettre 'B' "$([DateTime]::UtcNow.ToString('s')) $(B64 "$([Environment]::OSVersion.VersionString), $([Environment]::ProcessorCount) coeurs, $env:USERNAME")"
$cours = $null; $etapes = @(); $relire = Get-Date; $vie = Get-Date; $arret = ''
while ($true) {
    $actif = $false
    if ((Get-Date) -ge $relire) {
        $t = Lire-Attribut 'plan'
        if ($t) { $etapes = Lire-Plan $t }
        $arret = "$(Lire-Attribut 'arret')".Trim()
        $relire = (Get-Date).AddSeconds(3)
    }
    if ($cours) {
        $id = $cours.id
        if (Pomper $cours) { $actif = $true }
        $code = $null
        if (Test-Path "$R\fait\$id.code") { $code = "$(Get-Content "$R\fait\$id.code")".Trim() }
        elseif (((Get-Date) - $cours.depart).TotalSeconds -gt $cours.delai) { Arreter $cours; $code = 'delai' }
        elseif ($arret -eq $id) { Arreter $cours; $code = 'arrete' }
        if ($code) {
            Start-Sleep -Milliseconds 200
            while (Pomper $cours) { }
            Emettre 'R' "$id $code $([int]((Get-Date) - $cours.depart).TotalSeconds)"
            New-Item -ItemType File -Force "$R\fait\$id.rendu" | Out-Null
            if ($cours.options -match 'redemarre' -and $code -eq '0' -and -not $repetition) {
                Restart-Computer -Force
                Start-Sleep 300
            }
            $cours = $null
        }
    } else {
        foreach ($e in $etapes) {
            if (Test-Path "$R\fait\$($e.id).rendu") { continue }
            if (Test-Path "$R\fait\$($e.id).debut") {
                Emettre 'R' "$($e.id) interrompu 0"
                New-Item -ItemType File -Force "$R\fait\$($e.id).rendu" | Out-Null
                continue
            }
            $cours = Demarrer $e
            $actif = $true
            break
        }
    }
    if (-not $cours -or $cours.options -notmatch 'calme') {
        for ($i = 0; $i -lt 6; $i++) { if (Envoyer-Bloc) { $actif = $true } else { break } }
    }
    if ((Get-Date) -ge $vie) {
        Emettre 'V' "$([DateTime]::UtcNow.ToString('s')) $(if ($cours) { $cours.id } else { 'libre' })"
        $vie = (Get-Date).AddSeconds(15)
    }
    if ($repetition -and -not $cours -and -not $actif -and $etapes.Count) { Emettre 'V' 'fin'; break }
    if (-not $actif) { Start-Sleep -Milliseconds 300 }
}
