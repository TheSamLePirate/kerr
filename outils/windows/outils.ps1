# Gestes des étapes de plan.txt, sur la machine Windows d'essai. Récrit et chargé par agent.ps1 avant chaque étape.
$ErrorActionPreference = 'Continue'
$ProgressPreference = 'SilentlyContinue'
try { [Console]::OutputEncoding = New-Object Text.UTF8Encoding $false } catch { }
[Net.ServicePointManager]::SecurityProtocol = 'Tls12'
$R = 'C:\essai'
$repetition = Test-Path "$R\repetition"
$kerr = "$R\paquet\kerr.exe"
$inv = [Globalization.CultureInfo]::InvariantCulture
$sansBom = New-Object Text.UTF8Encoding $false
New-Item -ItemType Directory -Force "$R\t" | Out-Null
Set-Location "$R\t"
[Environment]::CurrentDirectory = "$R\t"

# Version essayée. Chaque fichier téléchargé est comparé à son empreinte.
# Au prochain paquet : `paquet-windows.yml` découpe l'archive en .zip.001, .zip.002… Les télécharger toutes et ouvrir la première.
$revision = 'a3c63643fa3af6defda1ec1707079c96276d2f28'
$sources = [ordered]@{
    'paquet.zip'     = 'https://github.com/TheSamLePirate/kerr/releases/download/essai-windows/kerr-windows-essai.zip', '11459d8d8973b0a2ce70acb1d7c6e46b08e88363df4fd32d1bcf2d4a99bbd05a'
    'depot.zip'      = "https://github.com/TheSamLePirate/kerr/archive/$revision.zip", ''
    # Pilote et empreinte : install_gpu_driver.ps1 de Google (GoogleCloudPlatform/compute-gpu-installation).
    'pilote.exe'     = 'https://storage.googleapis.com/compute-gpu-installation-eu/windows/596.86_grid_win10_win11_server2022_server_2025_dch_64bit_international.exe', '4b926d9e8f6ba1f391da436a1724e1d104081d6ea6a9604c77738caa201a9627'
    'presentmon.exe' = 'https://github.com/GameTechDev/PresentMon/releases/download/v2.6.1/PresentMon-2.6.1-x64.exe', '809c339627136cb618b1c702a330045614d90bed42a9a4c74f0d817d8142845a'
    'ecran.zip'      = 'https://github.com/VirtualDrivers/Virtual-Display-Driver/releases/download/24.12.24/Signed-Driver-v24.12.24-x64.zip', 'f93e7ce3d640c83c419b1b72d2c83b2d8e34d83e8b7ba11f3328a40d2da82fa4'
    'nefcon.zip'     = 'https://github.com/nefarius/nefcon/releases/download/v1.21.1/nefcon_v1.21.1.zip', '28292f4b1417484db6ad23c47ffc18ea99d3de3bdb3bbbe60c8ed11703a3780a'
    'vcredist.exe'   = 'https://aka.ms/vs/17/release/vc_redist.x64.exe', ''
}

function Dire($t) { Write-Output "$((Get-Date).ToUniversalTime().ToString('HH:mm:ss')) $t" }

# --- Préparation

function Telecharger {
    New-Item -ItemType Directory -Force "$R\dl" | Out-Null
    $cours = foreach ($n in $sources.Keys) {
        if ($repetition -and $n -eq 'pilote.exe') { continue }
        $p = Start-Process curl.exe -ArgumentList "-fsSL --retry 5 --retry-all-errors -o $R\dl\$n $($sources[$n][0])" -NoNewWindow -PassThru
        [void]$p.Handle
        @{ nom = $n; p = $p }
    }
    $cours
}
# Attend un fichier et le contrôle.
function Recevoir($cours, $nom) {
    $c = $cours | Where-Object { $_.nom -eq $nom }
    $c.p.WaitForExit()
    $f = "$R\dl\$nom"; $attendue = $sources[$nom][1]
    $somme = if (Test-Path $f) { (Get-FileHash $f -Algorithm SHA256).Hash.ToLower() }
    $bon = $c.p.ExitCode -eq 0 -and $somme -and (-not $attendue -or $attendue -eq $somme)
    if ($nom -eq 'vcredist.exe' -and $bon) { $bon = (Get-AuthenticodeSignature $f).Status -eq 'Valid' }
    $marque = if ($bon) { '✓' } else { '✗' }
    Dire "$marque $nom $((Get-Item $f -ErrorAction SilentlyContinue).Length) octets, sha256 $somme"
    if (-not $bon -and $nom -notin 'presentmon.exe', 'ecran.zip', 'nefcon.zip') { exit 1 }
}

# Ouverture de session automatique : une fenêtre a besoin d'un bureau. Le mot de passe naît ici, n'est ni affiché ni
# rapporté, et disparaît avec la machine. Aucun port n'est ouvert.
function Ouvrir-Session-Au-Demarrage {
    if ($repetition) { return }
    $o = New-Object byte[] 24
    [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($o)
    $mdp = [Convert]::ToBase64String($o) + 'aZ7!'
    New-LocalUser 'essai' -Password (ConvertTo-SecureString $mdp -AsPlainText -Force) -PasswordNeverExpires -AccountNeverExpires | Out-Null
    Add-LocalGroupMember -SID 'S-1-5-32-544' -Member 'essai'
    $w = 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon'
    Set-ItemProperty $w AutoAdminLogon '1'
    Set-ItemProperty $w DefaultUserName 'essai'
    Set-ItemProperty $w DefaultDomainName $env:COMPUTERNAME
    Set-ItemProperty $w DefaultPassword $mdp
    Remove-ItemProperty $w AutoLogonCount -ErrorAction SilentlyContinue
    # Rien ne doit s'ouvrir par-dessus l'application.
    $reg = @(
        @('HKLM:\SOFTWARE\Policies\Microsoft\Windows\OOBE', 'DisablePrivacyExperience', 1),
        @('HKLM:\SOFTWARE\Microsoft\ServerManager', 'DoNotOpenServerManagerAtLogon', 1),
        @('HKLM:\SOFTWARE\Policies\Microsoft\Windows\Personalization', 'NoLockScreen', 1),
        @('HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System', 'EnableFirstLogonAnimation', 0)
    )
    foreach ($x in $reg) {
        if (-not (Test-Path $x[0])) { New-Item -Force $x[0] | Out-Null }
        Set-ItemProperty $x[0] $x[1] $x[2] -Type DWord
    }
    New-Item -Force 'HKLM:\SYSTEM\CurrentControlSet\Control\Network\NewNetworkWindowOff' | Out-Null
    Set-Content "$R\joueur.txt" 'essai'
}

function Preparer {
    Dire "Windows $((Get-CimInstance Win32_OperatingSystem).Caption) $([Environment]::OSVersion.Version), $((Get-CimInstance Win32_Processor | Select-Object -First 1).Name)"
    Dire "VCRUNTIME140.dll présent avant toute installation : $(Test-Path C:\Windows\System32\vcruntime140.dll)"
    if (-not $repetition) {
        Set-MpPreference -ExclusionPath $R, 'C:\d' -ErrorAction SilentlyContinue
        foreach ($s in 'wuauserv', 'UsoSvc') { Stop-Service $s -Force -ErrorAction SilentlyContinue; Set-Service $s -StartupType Disabled -ErrorAction SilentlyContinue }
        powercfg /change monitor-timeout-ac 0
    }
    $cours = Telecharger
    Ouvrir-Session-Au-Demarrage
    $pilote = $null
    if (-not $repetition) {
        Recevoir $cours 'pilote.exe'
        $pilote = Start-Process "$R\dl\pilote.exe" -ArgumentList '/s /n' -PassThru
        [void]$pilote.Handle
        Dire 'pilote NVIDIA : installation lancée'
    }
    foreach ($n in $sources.Keys) { if ($n -ne 'pilote.exe') { Recevoir $cours $n } }
    tar.exe -xf "$R\dl\paquet.zip" -C $R
    $lue = "$(Get-Content "$R\revision.txt")".Trim()
    if ($lue -ne $revision) { Dire "✗ paquet de la révision $lue"; exit 1 }
    Poser-Depot
    foreach ($n in 'ecran', 'nefcon') { Expand-Archive "$R\dl\$n.zip" "$R\$n" -Force -ErrorAction SilentlyContinue }
    if ($pilote) {
        $pilote.WaitForExit()
        Dire "pilote NVIDIA : code $($pilote.ExitCode)"
        nvidia-smi.exe
        Dire "VCRUNTIME140.dll présent après le pilote : $(Test-Path C:\Windows\System32\vcruntime140.dll)"
        if (-not (Get-Command nvidia-smi.exe -ErrorAction SilentlyContinue)) { exit 1 }
    }
    Dire 'préparation finie'
}

# L'essai des images a ses chemins gravés à la compilation : le dépôt public se pose au même endroit.
function Poser-Depot {
    $references = "$(Get-Content "$R\chemin.txt")".Trim()
    $depot = $references -replace '\\crates\\rendu\\tests\\references$', ''
    $lecteur = $depot.Substring(0, 2)
    if (-not (Test-Path "$lecteur\")) { New-Item -ItemType Directory -Force C:\d | Out-Null; subst $lecteur C:\d }
    if (Test-Path "$depot\Cargo.toml") { return }
    New-Item -ItemType Directory -Force "$R\depot", (Split-Path $depot) | Out-Null
    tar.exe -xf "$R\dl\depot.zip" -C "$R\depot"
    # Sans rien effacer : pendant la répétition, ce dossier contient aussi les scripts.
    robocopy "$R\depot\kerr-$revision" $depot /E /NFL /NDL /NJH /NJS | Out-Null
    foreach ($f in Get-ChildItem "$R\references") {
        if ((Get-FileHash $f.FullName).Hash -ne (Get-FileHash "$references\$($f.Name)").Hash) { Dire "✗ référence différente : $($f.Name)" }
    }
    Dire "dépôt posé dans $depot"
}

# --- Lancer un programme et suivre ce qu'il dit

# Écrit la sortie au fil de l'eau. `memoire` : relevés toutes les trois secondes. `gestes` : seconde → bloc, une fois.
function Lancer($programme, $arguments, $rapport, [switch]$memoire, $gestes = @{}) {
    if (-not ($arguments -join '')) { $arguments = ' ' }
    $p = Start-Process $programme -ArgumentList $arguments -NoNewWindow -PassThru -WorkingDirectory "$R\t" `
        -RedirectStandardOutput "$rapport.txt" -RedirectStandardError "$rapport.err.txt"
    [void]$p.Handle
    $t0 = Get-Date; $lu = @{}; $script:memoires = @(); $prochain = 0; $faits = @{}; $vus = ''
    $suivre = {
        foreach ($f in "$rapport.txt", "$rapport.err.txt") {
            try { $s = New-Object IO.FileStream (Join-Path "$R\t" $f), 'Open', 'Read', 'ReadWrite,Delete' } catch { continue }
            $de = [long]$lu[$f]; [void]$s.Seek($de, 'Begin')
            $o = New-Object byte[] ([Math]::Max(0, $s.Length - $de))
            $n = $s.Read($o, 0, $o.Length); $s.Dispose()
            # Jusqu'à la dernière ligne finie : un accent coupé en deux serait perdu.
            $fin = if ($p.HasExited) { $n } else { [Array]::LastIndexOf($o, [byte]10) + 1 }
            if ($fin -gt 0) { $lu[$f] = $de + $fin; $t = [Text.Encoding]::UTF8.GetString($o, 0, $fin); $script:vus += $t; Write-Output $t.TrimEnd() }
        }
    }
    $script:vus = ''
    while (-not $p.HasExited) {
        Start-Sleep -Milliseconds 500
        $s = ((Get-Date) - $t0).TotalSeconds
        & $suivre
        foreach ($g in @($gestes.Keys)) { if ($s -ge $g -and -not $faits[$g]) { $faits[$g] = 1; & $gestes[$g] } }
        if ($memoire -and $s -ge $prochain) {
            $prochain = $s + 3; $p.Refresh()
            if (-not $p.HasExited) { $script:memoires += [pscustomobject]@{ s = [int]$s; prive = [int]($p.PrivateMemorySize64 / 1MB); travail = [int]($p.WorkingSet64 / 1MB); gpu = (Memoire-Gpu) } }
        }
    }
    $p.WaitForExit()
    & $suivre
    $script:code = $p.ExitCode
    Dire "$(Split-Path $programme -Leaf) : code $($p.ExitCode) (0x$('{0:X8}' -f $p.ExitCode)), $([int]((Get-Date) - $t0).TotalSeconds) s"
}
function Memoire-Gpu { if (Get-Command nvidia-smi.exe -ErrorAction SilentlyContinue) { [int](nvidia-smi.exe --query-gpu=memory.used '--format=csv,noheader,nounits' | Select-Object -First 1) } else { 0 } }

# Garde une image pour la relève : JPEG réduit, ou fichier tel quel.
function Garder($source, $nom, $large = 1280, $qualite = 82) {
    if (-not (Test-Path $source)) { Dire "✗ absent : $source"; return }
    if ($nom -notlike '*.jpg') { Copy-Item $source "$R\envoi\$nom"; return }
    Add-Type -AssemblyName System.Drawing
    $i = [Drawing.Image]::FromFile((Resolve-Path $source).Path)
    Garder-Image $i $nom $large $qualite
    $i.Dispose()
}
function Garder-Image($i, $nom, $large, $qualite) {
    $l = [Math]::Min($large, $i.Width); $h = [int]($i.Height * $l / $i.Width)
    $b = New-Object Drawing.Bitmap $l, $h, ([Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $g = [Drawing.Graphics]::FromImage($b); $g.InterpolationMode = 'HighQualityBicubic'
    $g.DrawImage($i, 0, 0, $l, $h); $g.Dispose()
    $c = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object MimeType -eq 'image/jpeg'
    $q = New-Object Drawing.Imaging.EncoderParameters 1
    $q.Param[0] = New-Object Drawing.Imaging.EncoderParameter ([Drawing.Imaging.Encoder]::Quality), ([long]$qualite)
    $b.Save("$R\envoi\$nom.tmp", $c, $q); $b.Dispose()
    Move-Item "$R\envoi\$nom.tmp" "$R\envoi\$nom" -Force
}
# Ce que montre vraiment l'écran, fenêtres et bandeau compris.
function Photographier-Ecran($nom, $large = 1280) {
    Add-Type -AssemblyName System.Drawing
    Charger-Ecrans
    $e = [Ecrans]::Principal()
    try {
        $b = New-Object Drawing.Bitmap $e[0], $e[1]
        $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $g.Dispose()
        Garder-Image $b $nom $large 82; $b.Dispose()
    } catch { Dire "✗ écran non photographié : $_" }
}
function Compresser($source, $nom) {
    if (-not (Test-Path $source)) { return }
    $o = [IO.File]::ReadAllBytes((Resolve-Path $source).Path)
    $f = [IO.File]::Create("$R\envoi\$nom.tmp")
    $z = New-Object IO.Compression.GZipStream $f, ([IO.Compression.CompressionLevel]::Optimal)
    $z.Write($o, 0, $o.Length); $z.Dispose(); $f.Dispose()
    Move-Item "$R\envoi\$nom.tmp" "$R\envoi\$nom" -Force
}

# --- Écran

function Charger-Ecrans {
    if ('Ecrans' -as [type]) { return }
    Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class Ecrans {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Appareil {
    public int cb; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Nom;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Texte; public int Etat;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Id;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Cle; }
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Mode {
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Nom;
    public ushort V1, V2, Taille, Plus; public uint Champs; public int X, Y; public uint Sens, Fixe;
    public short C, D, YR, TT, Co; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Forme;
    public ushort Points; public uint Bits, L, H, Drapeaux, Hz, I1, I2, I3, I4, I5, I6, I7, I8; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool EnumDisplayDevicesW(string n, uint i, ref Appareil a, uint f);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettingsExW(string n, int i, ref Mode m, uint f);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettingsExW(string n, ref Mode m, IntPtr h, uint f, IntPtr p);
  [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "ChangeDisplaySettingsExW")] static extern int Appliquer(string n, IntPtr m, IntPtr h, uint f, IntPtr p);
  [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] static extern int GetSystemMetrics(int i);
  static Mode Neuf() { var m = new Mode(); m.Taille = (ushort)Marshal.SizeOf(typeof(Mode)); return m; }
  public static int[] Principal() { SetProcessDPIAware(); return new[] { GetSystemMetrics(0), GetSystemMetrics(1) }; }
  // Modes à 32 bits : « LxH@Hz ».
  public class Ecran { public string Nom, Carte, Courant; public int Etat; public string[] Modes; }
  public static List<Ecran> Lister() {
    var r = new List<Ecran>();
    for (uint i = 0; ; i++) {
      var a = new Appareil(); a.cb = Marshal.SizeOf(typeof(Appareil));
      if (!EnumDisplayDevicesW(null, i, ref a, 0)) return r;
      var m = Neuf(); string c = EnumDisplaySettingsExW(a.Nom, -1, ref m, 0) ? m.L + "x" + m.H + "@" + m.Hz : "aucun";
      var modes = new List<string>();
      for (int k = 0; ; k++) { var x = Neuf(); if (!EnumDisplaySettingsExW(a.Nom, k, ref x, 0)) break;
        string s = x.L + "x" + x.H + "@" + x.Hz; if (x.Bits == 32 && !modes.Contains(s)) modes.Add(s); }
      r.Add(new Ecran { Nom = a.Nom, Carte = a.Texte, Courant = c, Etat = a.Etat, Modes = modes.ToArray() });
    }
  }
  // 0 : réussi. Devient l'écran principal.
  public static int Choisir(string nom, uint l, uint h, uint hz) {
    var m = Neuf(); m.L = l; m.H = h; m.Hz = hz; m.Bits = 32; m.Champs = 0x20 | 0x40000 | 0x80000 | 0x100000 | 0x400000;
    // Les autres passent à droite : Windows refuse sans le dire deux écrans à l'origine.
    int x = (int)l;
    foreach (var e in Lister()) if (e.Nom != nom && (e.Etat & 1) != 0) {
      var o = Neuf(); if (!EnumDisplaySettingsExW(e.Nom, -1, ref o, 0)) continue;
      o.X = x; o.Y = 0; o.Champs = 0x20; x += (int)o.L;
      ChangeDisplaySettingsExW(e.Nom, ref o, IntPtr.Zero, 0x10000001, IntPtr.Zero);
    }
    int r = ChangeDisplaySettingsExW(nom, ref m, IntPtr.Zero, 0x10000001 | 0x10, IntPtr.Zero);
    return r != 0 ? r : Appliquer(null, IntPtr.Zero, IntPtr.Zero, 0, IntPtr.Zero);
  }
}
'@
}
function Dire-Ecrans {
    Charger-Ecrans
    foreach ($e in [Ecrans]::Lister()) {
        Dire "$($e.Nom) | $($e.Carte) | état 0x$('{0:X}' -f $e.Etat) | $($e.Courant) | $($e.Modes.Count) modes : $(@($e.Modes | Select-Object -Last 6) -join ', ')"
    }
}
# La fenêtre fait 1 920 × 1 080 à l'intérieur : l'écran doit être plus grand que son cadre. Vrai si c'est fait.
function Regler-Ecran($modes = @('2560x1440@60', '2560x1600@60', '1920x1200@60', '3840x2160@60', '1920x1080@60')) {
    Charger-Ecrans
    foreach ($voulu in $modes) {
        foreach ($e in [Ecrans]::Lister() | Sort-Object { $_.Carte -notmatch 'NVIDIA' }) {
            if ($e.Modes -contains $voulu) {
                $n = $voulu -split '[x@]'
                $r = [Ecrans]::Choisir($e.Nom, $n[0], $n[1], $n[2])
                Start-Sleep 2
                Dire "écran $($e.Nom) ($($e.Carte)) en $voulu : code $r, principal $([Ecrans]::Principal() -join ' × ')"
                if ($r -eq 0 -and [Ecrans]::Principal()[0] -ge 1920) { return }
            }
        }
    }
    Dire 'aucun mode assez grand'
}
# Secours : écran virtuel libre et signé (VirtualDrivers), si le pilote NVIDIA n'en offre pas.
function Ajouter-Ecran($hertz = 60) {
    New-Item -ItemType Directory -Force C:\VirtualDisplayDriver | Out-Null
    $x = [IO.File]::ReadAllText("$R\ecran\vdd_settings.xml") -replace "<g_refresh_rate>(?!(60|$hertz)<)\d+</g_refresh_rate>", ''
    [IO.File]::WriteAllText('C:\VirtualDisplayDriver\vdd_settings.xml', $x, $sansBom)
    $s = (Get-AuthenticodeSignature "$R\ecran\mttvdd.cat").SignerCertificate
    $m = New-Object Security.Cryptography.X509Certificates.X509Store 'TrustedPublisher', 'LocalMachine'
    $m.Open('ReadWrite'); $m.Add($s); $m.Close()
    & "$R\nefcon\x64\nefconc.exe" install "$R\ecran\MttVDD.inf" 'Root\MttVDD'
    Dire "écran de secours : code $LASTEXITCODE, signé par $($s.Subject)"
    Start-Sleep 5
    Dire-Ecrans
}

# --- Essais

function Sonder {
    if (Get-Command nvidia-smi.exe -ErrorAction SilentlyContinue) {
        nvidia-smi.exe
        nvidia-smi.exe -q | Select-String 'Product Name|Driver Version|Driver Model|License Status|Virtualization Mode|Display (Mode|Active|Attached)|Max Clocks|Graphics  |Memory  |Performance State|Current Power Limit' | ForEach-Object { $_.Line.Trim() }
    }
    Lancer "$R\kerr-sonde.exe" @('') 'sonde'
    # Le programme refuse de démarrer sans la bibliothèque d'exécution de Visual C++ : défaut du paquet, prouvé ici.
    if ($code -eq -1073741515) {
        Dire '✗ DÉFAUT : bibliothèque manquante (0xC0000135), le paquet ne démarre pas sur un Windows neuf'
        $p = Start-Process "$R\dl\vcredist.exe" -ArgumentList '/install /quiet /norestart' -PassThru -Wait
        Dire "Visual C++ installé : code $($p.ExitCode)"
        Lancer "$R\kerr-sonde.exe" @('') 'sonde2'
    }
    if (Test-Path 'HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers') { Dire "HwSchMode : $((Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\GraphicsDrivers').HwSchMode)" }
}
function Diagnostiquer {
    Start-Process dxdiag.exe -ArgumentList "/whql:off /t $R\t\dxdiag.txt" -Wait
    for ($i = 0; $i -lt 60 -and -not (Test-Path "$R\t\dxdiag.txt"); $i++) { Start-Sleep 1 }
    Start-Sleep 1
    Get-Content "$R\t\dxdiag.txt" | Select-String 'Card name|Driver Model|DDI Version|Feature Levels|Driver Version|Current Mode|Display Memory|Dedicated Memory|HDR Support|Monitor (Name|Model|Id)|Output Type|Hardware Scheduling|Graphics Preemption|Compute Preemption|Miracast|DirectX Version|Hybrid' | ForEach-Object { $_.Line.Trim() }
}

function Comparer-Images {
    Poser-Depot
    $depot = "$(Get-Content "$R\chemin.txt")".Trim() -replace '\\crates\\rendu\\tests\\references$', ''
    if ($env:KERR_REFERENCES) { Dire '✗ KERR_REFERENCES interdit'; exit 1 }
    Lancer "$R\essai-scene.exe" @('memes_images_sur_chaque_plateforme', '--exact', '--nocapture', '--test-threads=1') 'images'
    $c = $code
    foreach ($f in Get-ChildItem "$depot\target\ecarts" -Filter *.png -ErrorAction SilentlyContinue) { Garder $f.FullName "ecart-$($f.Name)" }
    foreach ($f in Get-ChildItem "$R\references") {
        if ((Get-FileHash $f.FullName).Hash -ne (Get-FileHash "$depot\crates\rendu\tests\references\$($f.Name)").Hash) { Dire "✗ référence récrite : $($f.Name)" }
    }
    exit $c
}
function Eprouver-Scene {
    Poser-Depot
    Lancer "$R\essai-scene.exe" @('--test-threads=1') 'scene'
    exit $code
}

# Le trajet de outils/reference.sh, geste pour geste. La répétition compare les deux fichiers à l'octet près.
function Parcours-Reference($sortie) {
    $l = New-Object Collections.Generic.List[string]
    $glisser = { param($t, $d, $g) for ($i = 0; $i -lt $d * 60; $i++) { $l.Add(($t + $i / 60).ToString('F4', $inv) + " $g") } }
    $l.Add('titre Mesure de référence de J03, ne pas toucher à la fenêtre')
    $l.Add("0 etape La Terre entière tourne lentement | Mouvement régulier, sans à-coup. Terre nette, nuages blancs, bord bleu.")
    $l.Add('0 date 2026-06-21T11:00:00Z')
    $l.Add('0 aller kerr:terre')
    $l.Add("4 ecran $sortie/debut.png")
    $l.Add('5 mesurer')
    & $glisser 5 20 'orbite 0.004 0'
    $l.Add('25 bilan terre-entière')
    $l.Add("25 etape On descend vers la Terre, puis on la survole | Le sol se précise sans carré ni trou. Les tuiles arrivent en fondu.")
    & $glisser 25 3 'approcher 0.1'
    & $glisser 28 17 'orbite 0.004 0.001'
    $l.Add('45 bilan terre-proche')
    $l.Add("45 etape Voyage vers la Lune, puis approche | Trajet continu, sans écran noir. La Lune grandit et ses cratères se précisent.")
    $l.Add('45 date 2027-01-17T01:00:00Z')
    $l.Add('45 aller kerr:lune')
    & $glisser 50 5 'approcher 0.1'
    $l.Add('55 bilan voyage')
    $l.Add("55 etape Survol de la Lune | Cratères nets, ombres noires et fixes sur le sol. Aucun scintillement.")
    & $glisser 55 25 'orbite 0.003 0.0005'
    $l.Add('80 bilan lune-rasante')
    $l.Add("80 etape On regarde la Terre depuis la Lune | La caméra se tourne vers une petite Terre, puis le regard glisse.")
    $l.Add('80 viser kerr:terre')
    & $glisser 84 14 'regard 0.001 0'
    $l.Add('98 bilan terre-depuis-la-lune')
    $l.Add("98.5 ecran $sortie/fin.png")
    $l.Add('100 quitter')
    ($l -join "`n") + "`n"
}

function Mesurer($nom, $avance, [switch]$presentations) {
    New-Item -ItemType Directory -Force "$R\t\$nom" | Out-Null
    [IO.File]::WriteAllText("$R\t\$nom\parcours.txt", (Parcours-Reference $nom), $sansBom)
    $smi = $null; $pm = $null
    if (Get-Command nvidia-smi.exe -ErrorAction SilentlyContinue) {
        $smi = Start-Process nvidia-smi.exe -ArgumentList '--query-gpu=timestamp,utilization.gpu,clocks.gr,clocks.mem,power.draw,temperature.gpu,memory.used,pstate --format=csv,nounits -l 1' -NoNewWindow -PassThru -RedirectStandardOutput "$R\t\$nom\smi.csv"
    }
    if ($presentations) {
        $pm = Start-Process "$R\dl\presentmon.exe" -ArgumentList "--process_name kerr.exe --output_file $R\t\$nom\presentations.csv --v1_metrics --no_console_stats --stop_existing_session --session_name kerr --terminate_on_proc_exit" -NoNewWindow -PassThru -RedirectStandardOutput "$R\t\$nom\pm.txt" -RedirectStandardError "$R\t\$nom\pm.err.txt"
    }
    $env:RUST_BACKTRACE = '1'
    Lancer $kerr @('terre-lune', 'taille=1920x1080', 'devant=oui', "avance=$avance", "sauvegardes=$nom/parties", "releve=$nom/images.tsv", "parcours=$nom/parcours.txt") "$nom/rapport" -gestes @{ 40 = { Photographier-Ecran "$nom-bureau.jpg" } }
    $c = $code
    if ($smi) { Stop-Process $smi -Force -ErrorAction SilentlyContinue; Resumer-Smi "$R\t\$nom\smi.csv" }
    if ($pm) { [void]$pm.WaitForExit(8000); if (-not $pm.HasExited) { Stop-Process $pm -Force }; Get-Content "$R\t\$nom\pm.txt", "$R\t\$nom\pm.err.txt" | Select-Object -First 12; Resumer-Presentations "$R\t\$nom\presentations.csv" "$nom-presentations.csv.gz" }
    # Mêmes refus que reference.sh : un relevé incomplet ne se lit pas.
    if ($vus -match 'aucune image montrée|fenêtre cachée' -or ([regex]::Matches($vus, 'par seconde')).Count -lt 5) { Dire '✗ relevé à jeter : fenêtre cachée ou phase sans image' }
    if ($vus -notmatch 'image 1920 × 1080') { Dire '✗ la fenêtre ne fait pas 1 920 × 1 080' }
    if (-not $repetition -and $vus -notmatch 'NVIDIA') { Dire "✗ pas la carte NVIDIA" }
    Resumer-Images "$R\t\$nom\images.tsv"
    Compresser "$R\t\$nom\images.tsv" "$nom-images.tsv.gz"
    foreach ($i in 'debut', 'fin') { Garder "$R\t\$nom\$i.png" "$nom-$i.jpg" }
    exit $c
}
function Rang($v, $q) { if ($v.Count) { $v[[Math]::Min($v.Count - 1, [int][Math]::Floor($v.Count * $q))] } else { [double]::NaN } }
# Par phase : temps GPU total de chaque image, que l'application ne donne qu'en médianes par étape.
function Resumer-Images($f) {
    if (-not (Test-Path $f)) { return }
    $phases = [ordered]@{}
    foreach ($l in [IO.File]::ReadAllLines($f) | Select-Object -Skip 1) {
        $c = $l -split "`t"; $n = if ($c[0]) { $c[0] } else { 'hors-phase' }
        if (-not $phases.Contains($n)) { $phases[$n] = @{ g = New-Object Collections.Generic.List[double]; a = New-Object Collections.Generic.List[double]; p = New-Object Collections.Generic.List[double] } }
        $phases[$n].p.Add([double]::Parse($c[3], $inv)); $phases[$n].a.Add([double]::Parse($c[2], $inv))
        if ($c[4]) { $s = 0.0; foreach ($x in $c[4..($c.Count - 1)]) { $s += [double]::Parse($x, $inv) }; $phases[$n].g.Add($s) }
    }
    # Le jeu change seul de rythme : une moyenne le cacherait. Tranches de cinq secondes, depuis « mesurer ».
    $duree = 0.0; $g = @(); $nb = 0; $de = 0.0; $phase = ''
    foreach ($l in [IO.File]::ReadAllLines($f) | Select-Object -Skip 1) {
        $c = $l -split "`t"; $d = [double]::Parse($c[1], $inv); $duree += $d; $de += $d; $nb++
        if (-not $phase) { $phase = $c[0] }
        if ($c[4]) { $s = 0.0; foreach ($y in $c[4..($c.Count - 1)]) { $s += [double]::Parse($y, $inv) }; $g += $s }
        if ($de -ge 5000) {
            $v = @($g | Sort-Object)
            Dire "TRANCHE $(($duree / 1000).ToString('F0', $inv)) s | $phase | $((1000 * $nb / $de).ToString('F1', $inv)) images/s | GPU médiane $((Rang $v 0.5).ToString('F2', $inv)) ms, p95 $((Rang $v 0.95).ToString('F2', $inv))"
            $g = @(); $nb = 0; $de = 0.0; $phase = ''
        }
    }
    foreach ($n in $phases.Keys) {
        $t = foreach ($k in 'g', 'p', 'a') { $v = @($phases[$n][$k] | Sort-Object); '{0} / {1} / {2}' -f (Rang $v 0.5).ToString('F2', $inv), (Rang $v 0.95).ToString('F2', $inv), (Rang $v 1).ToString('F2', $inv) }
        Dire "RÉSUMÉ $n | $($phases[$n].p.Count) images | GPU total ms, médiane / p95 / pire : $($t[0]) | processeur : $($t[1]) | attente : $($t[2])"
    }
}
function Resumer-Smi($f) {
    $l = @(Get-Content $f | Select-Object -Skip 1 | Where-Object { $_ })
    if (-not $l) { return }
    for ($i = 0; $i -lt $l.Count; $i += 10) { Dire "SMI $($l[$i])" }
}
function Resumer-Presentations($f, $garde = 'presentations.csv.gz') {
    if (-not (Test-Path $f)) { Dire '✗ aucun relevé de présentation'; return }
    $l = @(Import-Csv $f)
    $l | Group-Object Application, PresentMode | ForEach-Object { Dire "PRÉSENTATION $($_.Name) : $($_.Count) images" }
    foreach ($c in 'msBetweenPresents', 'msBetweenDisplayChange', 'msUntilDisplayed', 'MsBetweenPresents', 'MsBetweenDisplayChange', 'MsUntilDisplayed') {
        $v = @($l | Where-Object { $_.Application -eq 'kerr.exe' } | ForEach-Object { $_.$c } | Where-Object { $_ -and $_ -ne 'NA' } | ForEach-Object { [double]::Parse($_, $inv) } | Sort-Object)
        if ($v.Count -and $l[0].PSObject.Properties.Name -ccontains $c) { Dire "PRÉSENTATION $c : médiane $((Rang $v 0.5).ToString('F2', $inv)) ms, p95 $((Rang $v 0.95).ToString('F2', $inv)), p99 $((Rang $v 0.99).ToString('F2', $inv)), pire $((Rang $v 1).ToString('F2', $inv))" }
    }
    Dire "PRÉSENTATION abandonnées : $(@($l | Where-Object { $_.Dropped -eq '1' }).Count) sur $($l.Count)"
    Compresser $f $garde
}

# Par où passe l'image : retournement direct ou composition du bureau. Une capture courte, scène déjà posée.
function Relever-Presentation {
    New-Item -ItemType Directory -Force "$R\t\chemin" | Out-Null
    [IO.File]::WriteAllText("$R\t\chemin\parcours.txt", @'
titre Chemin de l'image jusqu'à l'écran
0 etape La Terre tourne pendant un relevé de Windows | Mouvement régulier, sans à-coup.
0 date 2026-06-21T11:00:00Z
0 aller kerr:terre
32 quitter
'@.Replace("`r", ''), $sansBom)
    $taille = if ($repetition) { 'taille=640x360', 'finesse=basse' } else { 'taille=1920x1080', 'finesse=haute' }
    Lancer $kerr (@('terre-lune', 'devant=oui', 'avance=2', 'sauvegardes=chemin/parties', 'releve=chemin/images.tsv', 'parcours=chemin/parcours.txt') + $taille) 'chemin/rapport' -gestes @{ 18 = {
            & "$R\dl\presentmon.exe" --timed 8 --terminate_after_timed --output_file "$R\t\chemin\presentations.csv" --v1_metrics --no_console_stats --stop_existing_session 2>&1 | Select-Object -First 15 | ForEach-Object { "$_" }
            Dire "PresentMon : code $LASTEXITCODE"
        } }
    Get-ChildItem "$R\t\chemin" | ForEach-Object { Dire "$($_.Name) $($_.Length)" }
    Resumer-Presentations "$R\t\chemin\presentations.csv" 'chemin-presentations.csv.gz'
}

function Endurer($tours) {
    New-Item -ItemType Directory -Force "$R\t\endurance" | Out-Null
    [IO.File]::WriteAllText("$R\t\endurance\parcours.txt", @"
titre Autonomie sous Windows, sur une vraie carte graphique
duree $(32 + $tours * 4)
0 etape Changement de date, 12 août 2026 | Une tache sombre sur la Terre : l'ombre de l'éclipse.
0.5 date 2026-08-12T17:46:00Z
1 etape Voyage vers la Lune | La Lune approche sans écran noir.
1 aller kerr:lune
6 etape Regard vers la Terre, depuis la Lune | La caméra se tourne vers la Terre.
6 viser kerr:terre
9 photo endurance/avant.png
10 sauver
11 etape Retour vers la Terre | La Terre revient en grand.
11 aller kerr:terre
16 etape Réouverture de la sauvegarde | On revient d'un coup à la Terre vue de la Lune.
16 ouvrir
20 photo endurance/retour.png
21 etape Perte du GPU, provoquée | L'image disparaît un instant, la scène se recharge seule et revient.
21 perdre
22 etape Après la perte du GPU | La même vue qu'avant, sans défaut.
24 ecran endurance/apres-perte.png
25 etape Changements de scène répétés | La scène se recharge sans arrêt. C'est normal que l'image saute.
25 endurance $tours
26 quitter
"@.Replace("`r", ''), $sansBom)
    Lancer $kerr @('terre-lune', 'finesse=basse', 'taille=640x360', 'devant=oui', 'sauvegardes=endurance/parties', 'parcours=endurance/parcours.txt') 'endurance/rapport' -memoire
    $c = $code
    foreach ($x in @(' 0 tâches abandonnées', 'aucune tâche orpheline'), @('reprise après perte du GPU : scène revenue', 'reprise après la perte provoquée'), @("endurance : $tours changements", "$tours changements de scène")) {
        Dire "$(if ($vus.Contains($x[0])) { '✓' } else { '✗' }) $($x[1])"
    }
    Dire "$(if ($vus -match 'INSTABLES|trop peu') { '✗' } else { '✓' }) comptes d'objets"
    foreach ($f in 'retour.png', 'parties\partie.kerr') { Dire "$(if ((Get-Item "$R\t\endurance\$f" -ErrorAction SilentlyContinue).Length) { '✓' } else { '✗' }) écrit : $f" }
    # Même règle que autonomie.sh : la seconde moitié ne dépasse pas la première de plus de 5 %.
    $m = @($memoires | Where-Object { $_.s -gt 40 }); $h = [int][Math]::Floor($m.Count / 2)
    if ($h -gt 3) {
        foreach ($k in 'prive', 'travail', 'gpu') {
            $a = ($m[0..($h - 1)].$k | Measure-Object -Maximum -Average); $b = ($m[$h..($m.Count - 1)].$k | Measure-Object -Maximum -Average)
            Dire "MÉMOIRE $k Mio : pic $($a.Maximum) puis $($b.Maximum), moyenne $([int]$a.Average) puis $([int]$b.Average), $($m.Count) relevés"
        }
    }
    Dire "MÉMOIRE relevés s:privé:travail:carte $(($memoires | ForEach-Object { "$($_.s):$($_.prive):$($_.travail):$($_.gpu)" }) -join ' ')"
    foreach ($i in 'avant', 'retour', 'apres-perte') { Garder "$R\t\endurance\$i.png" "endurance-$i.jpg" 640 }
    exit $c
}

function Visiter {
    New-Item -ItemType Directory -Force "$R\t\visite" | Out-Null
    [IO.File]::WriteAllText("$R\t\visite\parcours.txt", @'
titre Visite sous Windows, sur une vraie carte graphique
0 etape La Terre entière, de jour | Terre nette, nuages blancs, bord bleu.
0 date 2026-06-21T11:00:00Z
0 aller kerr:terre
7 ecran visite/terre.png
8 etape Voyage vers la Lune | La Lune approche, cratères nets, ombres noires.
8 date 2027-01-17T01:00:00Z
8 aller kerr:lune
18 ecran visite/lune.png
19 etape La Terre vue de la Lune | Une petite Terre au-dessus du sol lunaire.
19 viser kerr:terre
26 ecran visite/terre-depuis-la-lune.png
28 quitter
'@.Replace("`r", ''), $sansBom)
    Lancer $kerr @('terre-lune', 'taille=1920x1080', 'devant=oui', 'sauvegardes=visite/parties', 'parcours=visite/parcours.txt') 'visite/rapport' -gestes @{ 20 = { Photographier-Ecran 'visite-bureau.jpg' 1600 } }
    foreach ($i in 'terre', 'lune', 'terre-depuis-la-lune') { Garder "$R\t\visite\$i.png" "visite-$i.jpg" 1600 }
    exit $code
}

# Perte réelle : Windows retire la carte et la remet pendant que l'application tourne.
function Retirer-Carte {
    $carte = Get-PnpDevice -Class Display -PresentOnly | Where-Object InstanceId -like 'PCI\VEN_10DE*' | Select-Object -First 1
    New-Item -ItemType Directory -Force "$R\t\retrait" | Out-Null
    [IO.File]::WriteAllText("$R\t\retrait\parcours.txt", @'
titre Carte graphique redémarrée par Windows
0 etape Terre, avant le redémarrage de la carte | La Terre tourne normalement.
0 date 2026-06-21T11:00:00Z
0 aller kerr:terre
40 etape Après le redémarrage de la carte | La Terre est revenue, sans défaut.
44 ecran retrait/apres.png
46 quitter
'@.Replace("`r", ''), $sansBom)
    Lancer $kerr @('terre-lune', 'finesse=basse', 'taille=1280x720', 'devant=oui', 'sauvegardes=retrait/parties', 'parcours=retrait/parcours.txt') 'retrait/rapport' -gestes @{ 20 = { if ($carte) { pnputil.exe /restart-device $carte.InstanceId } else { Dire 'pas de carte NVIDIA : retrait sauté' } } }
    Garder "$R\t\retrait\apres.png" 'retrait-apres.jpg' 960
    Dire-Ecrans
    exit $code
}

# Temps GPU d'images fixes, sans fenêtre ni attente d'écran : comparable au relevé du M1 Max dans le journal.
function Mesurer-Fixe($nom, $arguments) {
    Lancer "$R\kerr-capture.exe" (@('terre-lune', "$nom.png", "contenu=$R\paquet\contenu", 'taille=1920x1080', "mesurer=$(if ($repetition) { 3 } else { 200 })") + $arguments) "fixe-$nom"
    Garder "$R\t\$nom.png" "fixe-$nom.jpg" 960
}

# Le compilateur de shaders de Microsoft, DXC, posé à côté des programmes : wgpu le prend s'il le trouve, sinon FXC, plus
# lent. Ces programmes sont des copies : le paquet essayé reste intact.
function Essayer-Dxc {
    curl.exe -fsSL --retry 5 -o "$R\dl\dxc.zip" https://github.com/microsoft/DirectXShaderCompiler/releases/download/v1.10.2611/dxc_2026_11_26.zip
    if ((Get-FileHash "$R\dl\dxc.zip").Hash -ne 'C3A3A2AE487B80907671EB2B141749A875FE316F50DE228D1BF20EB96374F113') { Dire '✗ dxc.zip altéré'; exit 1 }
    Expand-Archive "$R\dl\dxc.zip" "$R\dxc" -Force
    New-Item -ItemType Directory -Force "$R\avec-dxc" | Out-Null
    Copy-Item "$R\dxc\bin\x64\*.dll", "$R\kerr-capture.exe", "$R\essai-scene.exe" "$R\avec-dxc"
    Get-ChildItem "$R\avec-dxc" | ForEach-Object { Dire "$($_.Name) $($_.VersionInfo.FileVersion)" }
    $a = @('terre-lune', "contenu=$R\paquet\contenu", 'taille=1920x1080', 'mesurer=200')
    Lancer "$R\kerr-capture.exe" (@($a[0], 'fxc.png') + $a[1..3]) 'fxc'
    Lancer "$R\avec-dxc\kerr-capture.exe" (@($a[0], 'dxc.png') + $a[1..3]) 'dxc'
    Poser-Depot
    Lancer "$R\avec-dxc\essai-scene.exe" @('memes_images_sur_chaque_plateforme', '--exact', '--nocapture', '--test-threads=1') 'dxc-images'
}

# DXC refuse le nom accentué « étoile », que wgpu lui donne comme nom de fichier. Ces sept octets changent dans les copies.
function Essayer-Dxc-Sans-Accent {
    $l = [Text.Encoding]::GetEncoding(28591)
    foreach ($f in 'kerr-capture.exe', 'essai-scene.exe') {
        $t = $l.GetString([IO.File]::ReadAllBytes("$R\avec-dxc\$f"))
        $avant = "image`0" + $l.GetString([Text.Encoding]::UTF8.GetBytes([string][char]0xE9 + 'toile')) + "`0"
        Dire "$f : $(([regex]::Matches($t, [regex]::Escape($avant))).Count) nom à changer"
        [IO.File]::WriteAllBytes("$R\avec-dxc\$f", $l.GetBytes($t.Replace($avant, "image`0eetoile`0")))
    }
    Lancer "$R\avec-dxc\kerr-capture.exe" @('terre-lune', 'dxc.png', "contenu=$R\paquet\contenu", 'taille=1920x1080', 'mesurer=200') 'dxc2'
    Lancer "$R\avec-dxc\kerr-capture.exe" @('terre-lune', 'dxc-lune.png', "contenu=$R\paquet\contenu", 'taille=1920x1080', 'mesurer=200', 'ancre=lune', 'cible=lune', 'distance=1900000', 'latitude=-30', 'longitude=-10', 'solidaire=oui', 'date=2027-01-17T01:00:00Z') 'dxc3'
    Lancer "$R\avec-dxc\essai-scene.exe" @('memes_images_sur_chaque_plateforme', '--exact', '--nocapture', '--test-threads=1') 'dxc-images2'
}
