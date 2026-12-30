# Window-size test for the WinUI prototype, off-screen (no mouse, no focus).
#   Short windows: each page has a working vertical scroll bar, and its last
#   item can be scrolled into view.
#   Narrow windows: nothing reaches past the window's right edge.
# Usage: fit.ps1 -Exe <discoverium-winui.exe> -Data <a COPY of apps.json>
param([Parameter(Mandatory)][string]$Exe, [Parameter(Mandatory)][string]$Data)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type -Namespace W -Name U -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
[DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
'@
$A = [System.Windows.Automation.AutomationElement]
$T = [System.Windows.Automation.TreeScope]
$CT = [System.Windows.Automation.ControlType]
$results = New-Object System.Collections.Generic.List[string]
function Check($name, $ok, $detail = "") { $results.Add(("{0}  {1}{2}" -f ($(if ($ok) { "PASS" } else { "FAIL" }), $name, $(if ($detail) { " ($detail)" } else { "" })))) }
function Prop($p, $v) { New-Object System.Windows.Automation.PropertyCondition($p, $v) }
function Wait-For($root, $cond) { for ($i = 0; $i -lt 30; $i++) { $e = $root.FindFirst($T::Descendants, $cond); if ($e) { return $e }; Start-Sleep -Milliseconds 200 }; $null }
function Go($win, $name) {
    $e = Wait-For $win (Prop $A::NameProperty $name)
    $p = $null
    if ($e.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern, [ref]$p)) { $p.Select() }
    Start-Sleep -Milliseconds 900
}
function Resize($win, $w, $h) {
    # Sizes are in DIPs, like the tests' window sizes.
    $hwnd = [IntPtr]$win.Current.NativeWindowHandle
    $s = [W.U]::GetDpiForWindow($hwnd) / 96.0
    [void][W.U]::SetWindowPos($hwnd, [IntPtr]::Zero, -32000, -32000, [int]($w * $s), [int]($h * $s), 0x0014) # NOZORDER | NOACTIVATE
    Start-Sleep -Milliseconds 900
}
# The page's own scroll viewer: the largest scrollable pane that isn't the side menu or the list.
function Page-Scroller($win) {
    $panes = $win.FindAll($T::Descendants, (Prop $A::ControlTypeProperty $CT::Pane))
    $sp = $null
    $panes | Where-Object { $_.TryGetCurrentPattern([System.Windows.Automation.ScrollPattern]::Pattern, [ref]$sp) -and $_.Current.ClassName -eq "ScrollViewer" } |
        Sort-Object { - ($_.Current.BoundingRectangle.Width * $_.Current.BoundingRectangle.Height) } | Select-Object -First 1
}

$env:DISCOVERIUM_DATA = $Data
$proc = Start-Process $Exe -ArgumentList "--offscreen" -PassThru
try {
    $win = $null
    for ($i = 0; $i -lt 50 -and -not $win; $i++) { Start-Sleep -Milliseconds 200; $win = $A::RootElement.FindFirst($T::Children, (Prop $A::ProcessIdProperty $proc.Id)) }
    if (-not $win) { throw "the window didn't open" }

    # Short: 1280 x 400.
    Resize $win 1280 400
    foreach ($page in @(@{ Nav = "Updates"; Last = "Keep running in the tray when the window is closed" }, @{ Nav = "Apps"; Last = "OBS Studio" })) {
        Go $win $page.Nav
        $sv = Page-Scroller $win
        $p = $sv.GetCurrentPattern([System.Windows.Automation.ScrollPattern]::Pattern)
        Check "$($page.Nav) at 1280x400 scrolls up and down" $p.Current.VerticallyScrollable ("visible {0:N0}%" -f $p.Current.VerticalViewSize)
        $p.SetScrollPercent([System.Windows.Automation.ScrollPattern]::NoScroll, 100)
        Start-Sleep -Milliseconds 600
        $view = $sv.Current.BoundingRectangle
        $last = Wait-For $win (Prop $A::NameProperty $page.Last)
        if ($last -and $page.Nav -eq "Apps") {
            # The list scrolls on its own too: bring its last row into view.
            $sip = $null
            if ($last.TryGetCurrentPattern([System.Windows.Automation.ScrollItemPattern]::Pattern, [ref]$sip)) { $sip.ScrollIntoView(); Start-Sleep -Milliseconds 400 }
        }
        $r = if ($last) { $last.Current.BoundingRectangle } else { $null }
        Check "$($page.Nav) at 1280x400: '$($page.Last)' can be scrolled into view" ($r -and $r.Bottom -le $view.Bottom + 1 -and $r.Top -ge $view.Top - 1) $(if ($r) { "item {0:N0}-{1:N0}, view {2:N0}-{3:N0}" -f $r.Top, $r.Bottom, $view.Top, $view.Bottom } else { "not found" })
    }

    # Narrow: 360 x 640. Nothing past the right edge.
    Resize $win 360 640
    # Apps is still the page shown from the step before.
    foreach ($nav in "Apps", "Updates", "Appearance") {
        if ($nav -ne "Apps") {
            # The ☰ menu holds the pages now: open it, pick, it closes.
            $menu = Wait-For $win (Prop $A::AutomationIdProperty "TogglePaneButton")
            $menu.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
            Start-Sleep -Milliseconds 500
            Go $win $nav
        }
        $edge = $win.Current.BoundingRectangle.Right
        $sv = Page-Scroller $win
        $inside = $sv.FindAll($T::Descendants, [System.Windows.Automation.Condition]::TrueCondition) |
            Where-Object { -not $_.Current.BoundingRectangle.IsEmpty -and $_.Current.BoundingRectangle.Width -gt 0 }
        $over = @($inside | Where-Object { $_.Current.BoundingRectangle.Right -gt $edge + 1 })
        $p = $sv.GetCurrentPattern([System.Windows.Automation.ScrollPattern]::Pattern)
        Check "$nav at 360x640: nothing past the right edge" ($over.Count -eq 0 -and -not $p.Current.HorizontallyScrollable) ("{0} elements checked{1}" -f $inside.Count, $(if ($over.Count) { "; over: " + (($over | Select-Object -First 3 | ForEach-Object { "'" + $_.Current.Name + "'" }) -join ", ") } else { "" }))
    }
}
finally {
    if (-not $proc.HasExited) { Stop-Process -Id $proc.Id }
}
$results
if ($results | Where-Object { $_ -like "FAIL*" }) { exit 1 }
