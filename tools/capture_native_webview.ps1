param(
    [string]$ExePath = (Join-Path (Split-Path $PSScriptRoot -Parent) "target\release\rgbit.exe"),
    [string]$OutDir = (Join-Path (Split-Path $PSScriptRoot -Parent) "shots"),
    [string]$Filter = ""
)

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

Add-Type -AssemblyName System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;

public static class WinCapture {
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }

    [DllImport("user32.dll")]
    public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);

    [DllImport("user32.dll")]
    public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdcBlt, uint nFlags);

    public const uint PW_RENDERFULLCONTENT = 0x00000002;
}
"@

function Test-BitmapBlank($bmp) {
    $w = $bmp.Width
    $h = $bmp.Height
    # Sample inside the workspace area (right of the 214px rail) so an unhydrated shell fails the check
    $pts = @(
        @( [int]($w * 0.30), [int]($h * 0.25) ),
        @( [int]($w * 0.45), [int]($h * 0.35) ),
        @( [int]($w * 0.55), [int]($h * 0.50) ),
        @( [int]($w * 0.70), [int]($h * 0.30) ),
        @( [int]($w * 0.85), [int]($h * 0.45) ),
        @( [int]($w * 0.40), [int]($h * 0.72) ),
        @( [int]($w * 0.78), [int]($h * 0.75) )
    )
    $first = $bmp.GetPixel($pts[0][0], $pts[0][1]).ToArgb()
    foreach ($p in $pts) {
        if ($bmp.GetPixel($p[0], $p[1]).ToArgb() -ne $first) {
            return $false
        }
    }
    return $true
}

function Capture-Case($Name, $ArgsList) {
    if ($Filter -and ($Name -notmatch $Filter)) {
        return
    }
    $proc = Start-Process -FilePath $ExePath -ArgumentList $ArgsList -PassThru
    try {
        $hwnd = [IntPtr]::Zero
        for ($i = 0; $i -lt 50; $i++) {
            Start-Sleep -Milliseconds 150
            $proc.Refresh()
            if ($proc.MainWindowHandle -ne [IntPtr]::Zero) {
                $hwnd = $proc.MainWindowHandle
                break
            }
        }
        if ($hwnd -eq [IntPtr]::Zero) {
            Write-Host "FAIL $Name : no MainWindowHandle"
            return
        }
        # Allow WebView2 runtime + custom protocol + images to settle
        Start-Sleep -Milliseconds 5200
        $out = Join-Path $OutDir "$Name.png"
        for ($attempt = 1; $attempt -le 3; $attempt++) {
            $rect = New-Object WinCapture+RECT
            [WinCapture]::GetWindowRect($hwnd, [ref]$rect) | Out-Null
            $w = [Math]::Max(1, $rect.Right - $rect.Left)
            $h = [Math]::Max(1, $rect.Bottom - $rect.Top)
            $bmp = New-Object System.Drawing.Bitmap($w, $h)
            $g = [System.Drawing.Graphics]::FromImage($bmp)
            $hdc = $g.GetHdc()
            [WinCapture]::PrintWindow($hwnd, $hdc, [WinCapture]::PW_RENDERFULLCONTENT) | Out-Null
            $g.ReleaseHdc($hdc)
            $blank = ($w -lt 200) -or (Test-BitmapBlank $bmp)
            if (-not $blank -or $attempt -eq 3) {
                $bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
                $g.Dispose()
                $bmp.Dispose()
                Write-Host "OK   $Name -> $out (${w}x${h}, attempt $attempt, blank=$blank)"
                break
            }
            $g.Dispose()
            $bmp.Dispose()
            Start-Sleep -Milliseconds 1800
            $proc.Refresh()
            $hwnd = $proc.MainWindowHandle
        }
    } finally {
        if (!$proc.HasExited) {
            $null = $proc.CloseMainWindow()
            if (-not $proc.WaitForExit(2000)) {
                Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue
            }
        }
        Start-Sleep -Milliseconds 1200
    }
}

Capture-Case "lighting_dark"          @("--preview", "--theme=dark",  "--nav=lighting", "--sub=customize")
Capture-Case "lighting_light"         @("--preview", "--theme=light", "--nav=lighting", "--sub=customize")
Capture-Case "lighting_live_dark"     @("--preview", "--theme=dark",  "--nav=lighting", "--sub=live")
Capture-Case "lighting_minimal_dark"  @("--preview", "--theme=dark",  "--nav=lighting", "--brands=off", "--visuals=off")
Capture-Case "devices_connected"      @("--preview", "--theme=dark",  "--nav=devices", "--sub=connected")
Capture-Case "devices_discover_dark"  @("--preview", "--theme=dark",  "--nav=devices", "--sub=discover")
Capture-Case "devices_discover_light" @("--preview", "--theme=light", "--nav=devices", "--sub=discover")
Capture-Case "generic_device_dark"    @("--preview", "--theme=dark",  "--nav=device:preview-2")
Capture-Case "generic_strip_dark"     @("--preview", "--theme=dark",  "--nav=device:preview-7")
Capture-Case "cooling_dark"           @("--preview", "--theme=dark",  "--nav=cooling")
Capture-Case "macros_dark"            @("--preview", "--theme=dark",  "--nav=macros")
Capture-Case "falchion_dark"          @("--preview", "--theme=dark",  "--nav=device:preview-0")
Capture-Case "gladius_dark"           @("--preview", "--theme=dark",  "--nav=device:preview-1")
Capture-Case "headset_dark"           @("--preview", "--theme=dark",  "--nav=device:preview-8")
Capture-Case "settings_dark"          @("--preview", "--theme=dark",  "--nav=settings")
Capture-Case "settings_light"         @("--preview", "--theme=light", "--nav=settings")
Capture-Case "about_dark"             @("--preview", "--theme=dark",  "--nav=about")
Capture-Case "about_light"            @("--preview", "--theme=light", "--nav=about")
