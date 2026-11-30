Add-Type @"
using System;
using System.Runtime.InteropServices;
public class Win32 {
    [DllImport("user32.dll")]
    public static extern IntPtr FindWindow(string lpClassName, string lpWindowName);
    [DllImport("user32.dll")]
    public static extern bool SetForegroundWindow(IntPtr hWnd);
    [DllImport("user32.dll")]
    public static extern bool PostMessage(IntPtr hWnd, uint Msg, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);
    [DllImport("kernel32.dll")]
    public static extern uint GetCurrentThreadId();
    [DllImport("user32.dll")]
    public static extern bool AttachThreadInput(uint idAttach, uint idAttachTo, bool fAttach);
    [DllImport("user32.dll")]
    public static extern IntPtr GetFocus();
}
"@

# Wait for game window to appear
$windowTitle = "VICTORY"  # or partial title
$hWnd = [Win32]::FindWindow($null, $windowTitle)

if (-not $hWnd -or $hWnd -eq [IntPtr]::Zero) {
    # Try finding by process name
    $proc = Get-Process -Name "victory" -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($proc) {
        $hWnd = $proc.MainWindowHandle
    }
}

if ($hWnd -and $hWnd -ne [IntPtr]::Zero) {
    Write-Host "Found game window: $hWnd"
    Start-Sleep -Seconds 10
    Write-Host "Sending Enter key..."
    
    # Bring to foreground
    [Win32]::SetForegroundWindow($hWnd) | Out-Null
    Start-Sleep -Milliseconds 100
    
    # Send Enter key (WM_KEYDOWN + WM_KEYUP)
    const $WM_KEYDOWN = 0x0100
    const $WM_KEYUP = 0x0101
    const $VK_RETURN = 0x0D
    
    [Win32]::PostMessage($hWnd, $WM_KEYDOWN, [IntPtr]$VK_RETURN, [IntPtr]::Zero)
    Start-Sleep -Milliseconds 50
    [Win32]::PostMessage($hWnd, $WM_KEYUP, [IntPtr]$VK_RETURN, [IntPtr]::Zero)
    
    Write-Host "Done"
} else {
    Write-Host "Game window not found"
}