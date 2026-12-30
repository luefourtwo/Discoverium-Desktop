# Click test for the WinUI prototype, off-screen (UI Automation; no mouse, no focus).
# Each action is done once; the test checks it took effect the first time.
# Usage: clicks.ps1 -Exe <discoverium-winui.exe> -Data <a COPY of apps.json>
param([string]$Exe, [string]$Data)
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$A = [System.Windows.Automation.AutomationElement]
$T = [System.Windows.Automation.TreeScope]
$C = [System.Windows.Automation.Condition]
$results = @()
function Check($name, $ok) { $script:results += "{0}  {1}" -f ($(if ($ok) { "PASS" } else { "FAIL" }), $name) }
function Saved($key) { (Get-Content $Data -Raw | ConvertFrom-Json).ui.$key }
function Find($root, $name) {
    $cond = New-Object System.Windows.Automation.PropertyCondition($A::NameProperty, $name)
    for ($i = 0; $i -lt 30; $i++) { $e = $root.FindFirst($T::Descendants, $cond); if ($e) { return $e }; Start-Sleep -Milliseconds 200 }
    $null
}
function Invoke($e) { $e.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke() }
function Select-Nav($root, $name) {
    $e = Find $root $name
    $p = $null
    if ($e.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern, [ref]$p)) { $p.Select() } else { Invoke $e }
}

$env:DISCOVERIUM_DATA = $Data
$proc = Start-Process $Exe -ArgumentList "--offscreen" -PassThru
try {
    $win = $null
    for ($i = 0; $i -lt 50 -and -not $win; $i++) {
        Start-Sleep -Milliseconds 200
        $cond = New-Object System.Windows.Automation.PropertyCondition($A::ProcessIdProperty, $proc.Id)
        $win = $A::RootElement.FindFirst($T::Children, $cond)
    }
    Check "window opens off-screen" ($null -ne $win -and $win.Current.BoundingRectangle.X -lt -10000)

    # Apps: one chip press filters at once.
    $chip = Find $win "Up to date  0"
    $chip.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle()
    Start-Sleep -Milliseconds 400
    $rows = (Find $win "Hello-World")
    Check "Show chip filters on the first press" ($null -eq $rows -or $rows.Current.IsOffscreen)
    (Find $win "All  3").GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle()
    Start-Sleep -Milliseconds 400
    Check "All brings the rows back" ($null -ne (Find $win "Hello-World"))

    # Settings › Updates: one toggle, saved once.
    Select-Nav $win "Updates"
    Start-Sleep -Milliseconds 600
    $tp = $null
    $all = $win.FindAll($T::Descendants, $C::TrueCondition) | Where-Object { $_.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$tp) -and $_.Current.ControlType.ProgrammaticName -ne "ControlType.ListItem" }
    $script:results += "  toggles on Updates: " + (($all | ForEach-Object { "'" + $_.Current.Name + "'" }) -join ", ")
    $toggles = @($all | Where-Object { $_.Current.Name -like "*opens*" })
    if ($toggles.Count -eq 0) { $toggles = @($all)[3] }
    $before = [bool](Saved "checkOnStart")
    ($toggles | Select-Object -Last 1).GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle()
    Start-Sleep -Milliseconds 800
    Check "switch saves on the first toggle ($before -> $(Saved 'checkOnStart'))" ([bool](Saved "checkOnStart") -ne $before)
    # A second change right after (the page used to rebuild in between).
    ($toggles | Select-Object -Last 1).GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle()
    Start-Sleep -Milliseconds 800
    Check "a second toggle right after also counts" ([bool](Saved "checkOnStart") -eq $before)

    # Settings › Appearance: pick Redmond in one go.
    Select-Nav $win "Appearance"
    Start-Sleep -Milliseconds 600
    $combo = $win.FindAll($T::Descendants, (New-Object System.Windows.Automation.PropertyCondition($A::ControlTypeProperty, [System.Windows.Automation.ControlType]::ComboBox))) | Where-Object { $_.Current.Name -eq "Style" } | Select-Object -First 1
    $combo.GetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern).Expand()
    Start-Sleep -Milliseconds 400
    $item = Find $A::RootElement "Redmond"
    $item.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Select()
    Start-Sleep -Milliseconds 1200
    Check "style picked once is saved ($(Saved 'style'))" ((Saved "style") -eq "redmond")
    Check "the page is still there after the style reload" ($null -ne (Find $win "Accent"))
}
finally {
    if (-not $proc.HasExited) { Stop-Process -Id $proc.Id }
}
$results



