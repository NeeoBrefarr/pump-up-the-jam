#requires -Version 5.1
# Run from an interactive Windows desktop after cargo build --release.
$ErrorActionPreference = 'Stop'
if (-not ('JamSmoke' -as [type])) {
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class JamSmoke {
    delegate bool Callback(IntPtr h, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(Callback cb, IntPtr data);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder name, int size);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern IntPtr GetDlgItem(IntPtr h, int id);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Rect rect);
    struct Rect { public int left, top, right, bottom; }
    [DllImport("user32.dll", CharSet=CharSet.Unicode, SetLastError=true)]
    static extern IntPtr SendMessageTimeout(IntPtr h, uint msg, IntPtr w, IntPtr l, uint flags, uint ms, out IntPtr result);
    static bool Owned(IntPtr h, uint pid) {
        uint owner;
        return GetWindowThreadProcessId(h, out owner)!=0 && owner==pid;
    }
    public static IntPtr Window(uint pid, string cls, bool visible) {
        IntPtr found = IntPtr.Zero;
        EnumWindows(delegate(IntPtr h, IntPtr data) {
            if (!Owned(h,pid) || IsWindowVisible(h)!=visible) return true;
            var name = new StringBuilder(256);
            GetClassName(h,name,name.Capacity);
            if (name.ToString()!=cls) return true;
            found=h; return false;
        },IntPtr.Zero);
        return found;
    }
    public static string Size(IntPtr h, uint pid) {
        Rect r;
        if (!Owned(h,pid) || !GetWindowRect(h,out r) || r.right<=r.left || r.bottom<=r.top)
            throw new Exception("Invalid window bounds");
        return (r.right-r.left)+"x"+(r.bottom-r.top);
    }
    public static void Send(IntPtr h, uint pid, int control, uint msg, int value, string text) {
        if (control!=0) h=GetDlgItem(h,control);
        if (!Owned(h,pid)) throw new Exception("Missing or foreign HWND: "+control);
        IntPtr result, ptr=msg==12 ? Marshal.StringToHGlobalUni(text) : IntPtr.Zero;
        try {
            if (SendMessageTimeout(h,msg,(IntPtr)value,ptr,2,5000,out result)==IntPtr.Zero)
                throw new Exception("SendMessage failed or timed out: "+msg+" control "+control);
            if (msg==12 && result==IntPtr.Zero) throw new Exception("WM_SETTEXT rejected");
        } finally { Marshal.FreeHGlobal(ptr); }
    }
}
'@
}

function Wait-Window($proc, $className, $visible) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        if ($proc.HasExited) { throw "$className process exited unexpectedly: $($proc.ExitCode)" }
        $handle = [JamSmoke]::Window($proc.Id, $className, $visible)
        if ($handle -ne [IntPtr]::Zero) { return $handle }
        Start-Sleep -Milliseconds 100
    } while ($timer.Elapsed.TotalSeconds -lt 10)
    throw "Timeout: $className visible=$visible"
}

function Show-Sample($stage, $proc, $handle) {
    $proc.Refresh()
    '{0:o} {1} pid={2} workingSetMiB={3:F2} privateMiB={4:F2} window={5}' -f (Get-Date), $stage, $proc.Id, ($proc.WorkingSet64/1MB), ($proc.PrivateMemorySize64/1MB), ([JamSmoke]::Size($handle,$proc.Id))
}

function Get-Players {
    $filter = "ParentProcessId=$($main.Id) AND Name='cunk-jam-daemon.exe'"
    Get-CimInstance Win32_Process -Filter $filter | Where-Object { $_.ExecutablePath -eq $exe }
}

function Invoke-Playback($button, $movie) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    [JamSmoke]::Send($config,$main.Id,$button,0xF5,0,$null) # BM_CLICK
    do {
        if ($main.HasExited) { throw 'Daemon exited during playback' }
        $rows = @(Get-Players)
        if ($rows.Count -gt 1) { throw 'Multiple players launched' }
        if ($rows.Count -eq 1) { break }
        Start-Sleep -Milliseconds 100
    } while ($timer.Elapsed.TotalSeconds -lt 10)
    if (!$rows.Count) { throw "No child for $movie" }
    $row = $rows[0]
    $player = Get-Process -Id $row.ProcessId
    $null = $player.Handle
    if ($player.Path -ne $exe) { throw 'Unexpected player path' }
    "Child command: $($row.CommandLine)"
    $argsOnly = $row.CommandLine -replace '^\s*(?:"[^"]+"|\S+)\s*',''
    if ($argsOnly -notmatch "\b$movie\b") { throw "Expected $movie in player arguments" }
    $video = Wait-Window $player JamVideo $true
    $visibleTimer = [Diagnostics.Stopwatch]::StartNew()
    $null = Wait-Window $player JamSubtitle $true
    Show-Sample $movie $player $video
    Show-Sample 'daemon during playback' $main $config
    if ($button -eq 112) {
        if ($player.WaitForExit(1500)) { throw 'Easter egg exited before WM_CLOSE' }
        $close = [Diagnostics.Stopwatch]::StartNew()
        [JamSmoke]::Send($video,$player.Id,0,0x10,0,$null)
        if (!$player.WaitForExit(5000)) { throw 'WM_CLOSE did not stop player' }
        "WM_CLOSE to exit: $($close.ElapsedMilliseconds) ms"
    } elseif (!$player.WaitForExit(30000)) { throw 'Origin did not exit automatically' }
    $seconds = ($player.ExitTime - $player.StartTime).TotalSeconds
    '{0} lifetime={1:F3}s clickToExit={2:F3}s exitCode={3}' -f $movie,$seconds,$timer.Elapsed.TotalSeconds,$player.ExitCode
    if ($player.ExitCode -ne 0) { throw "$movie failed" }
    $visibleSeconds = $visibleTimer.Elapsed.TotalSeconds
    "Window detection to process exit: $visibleSeconds seconds"
    if ($button -eq 111 -and ($visibleSeconds -lt 19 -or $visibleSeconds -gt 25)) { throw 'Expected about 20 seconds after window appeared' }
    if ($button -eq 112 -and $seconds -ge 19) { throw 'Easter egg did not exit early' }
}

$root = Split-Path -Parent $PSScriptRoot
$temp = Join-Path ([IO.Path]::GetTempPath()) ('jam-smoke-' + [guid]::NewGuid().ToString('N'))
$exe = Join-Path $temp 'cunk-jam-daemon.exe'
$main = $null
$null = New-Item -ItemType Directory -Path $temp
try {
    $movies = New-Item -ItemType Directory -Path (Join-Path $temp 'movies')
    Copy-Item -LiteralPath (Join-Path $root 'target\release\cunk-jam-daemon.exe') -Destination $exe
    foreach ($file in 'origin.mp4','germany.mp4') {
        Copy-Item -LiteralPath (Join-Path $root "movies\$file") -Destination $movies.FullName
    }
    $main = Start-Process -FilePath $exe -WorkingDirectory $temp -PassThru
    $config = Wait-Window $main JamConfig $true
    Show-Sample 'startup' $main $config
    $values = '60','60','20','20','0'
    for ($i=0; $i -lt $values.Count; $i++) {
        [JamSmoke]::Send($config,$main.Id,(101+$i),12,0,$values[$i]) # WM_SETTEXT
    }
    Invoke-Playback 111 origin
    $null = $main.WaitForExit(500)
    Invoke-Playback 112 germany
    [JamSmoke]::Send($config,$main.Id,110,0xF5,0,$null)
    $hidden = Wait-Window $main JamConfig $false
    if ($hidden -ne $config -or $main.WaitForExit(1500) -or [JamSmoke]::IsWindowVisible($config)) {
        throw 'Save did not leave the daemon hidden and running'
    }
    Show-Sample 'tray (hidden and running)' $main $config
    [JamSmoke]::Send($config,$main.Id,0,0x111,202,$null) # WM_COMMAND
    if (!$main.WaitForExit(5000) -or $main.ExitCode -ne 0) { throw 'Tray exit failed' }
    if (@(Get-Players).Count) { throw 'Player still running after exit' }
    'PASS'
} finally {
    try {
        if ($null -ne $main) {
            if (!$main.HasExited) { $main.Kill(); $null = $main.WaitForExit(5000) }
            foreach ($row in Get-Players) {
                $p = Get-Process -Id $row.ProcessId -ErrorAction SilentlyContinue
                if ($p -and !$p.HasExited) {
                    $null = $p.Handle
                    if ($p.Path -eq $exe) { $p.Kill(); $null = $p.WaitForExit(5000) }
                }
            }
        }
    } finally {
        Remove-Item -LiteralPath $temp -Recurse -Force
    }
}
