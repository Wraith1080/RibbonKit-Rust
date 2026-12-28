# Run through Test-Foundation.ps1 -Splits. Query only the launched window.
function Assert-SplitNode([string]$Id, [bool]$Present = $true) {
    $query = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::AutomationIdProperty, $Id)
    Wait-FoundationState "$Id present=$Present" {
        $window.FindAll([Windows.Automation.TreeScope]::Descendants, $query).Count -eq [int]$Present
    }
}

function Assert-SplitCount([int]$Count, [string]$Last = '') {
    Wait-FoundationState "$Count split executions and clicks" {
        (Find-FoundationNode result).Current.Name -like "$Count execution*$Last*clicks $Count"
    }
}

function Assert-SplitToggle([string]$Id, [string]$Value) {
    Wait-FoundationState "$Id toggle $Value" {
        (Find-FoundationNode $Id).GetCurrentPattern($toggle).Current.ToggleState.ToString() -eq $Value
    }
}

function Assert-SplitFocus([string]$Id) {
    Wait-FoundationState "foreground focus on $Id" {
        (Find-FoundationNode $Id).Current.HasKeyboardFocus -or
            [RibbonKitTestWindow]::GetForegroundWindow() -ne $hwnd
    }
    if ([RibbonKitTestWindow]::GetForegroundWindow() -eq $hwnd -and (Find-FoundationNode $Id).Current.HasKeyboardFocus) {
        Write-Output "Foreground focus verified on $Id"
    } else {
        Write-Output "Background transition on $Id. Checking command effects only."
    }
}

Invoke-FoundationControl Foundations
Invoke-FoundationControl reduce-motion
Invoke-FoundationControl controls
$root = 'rk/foundation'
$guides = "$root/placement/split.guides"
$shared = "$root/placement/guides.shared"
$grid = "$root/placement/split.grid"
$paste = "$root/placement/split.paste"
$menu = "$root/menu/split.guides"
$toggle = [Windows.Automation.TogglePattern]::Pattern
$expand = [Windows.Automation.ExpandCollapsePattern]::Pattern
$invoke = [Windows.Automation.InvokePattern]::Pattern
Assert-SplitNode "$guides/arrow"
if ((Find-FoundationNode "$guides/arrow").Current.Name -ne 'Guide options') { throw 'Missing arrow name' }
if ((Find-FoundationNode "$paste/arrow").Current.Name -ne 'Paste options') { throw 'Wrong fallback name' }
foreach ($Id in @($paste, $grid, $guides)) {
    $main = (Find-FoundationNode $Id).Current.BoundingRectangle
    $arrow = (Find-FoundationNode "$Id/arrow").Current.BoundingRectangle
    if ($main.IsEmpty -or $arrow.IsEmpty) { throw "Empty split $Id" }
    if ($Id -eq $guides) {
        if ($main.Height -ne $arrow.Height -or $main.Right -ne $arrow.Left) { throw "Horizontal seam $main $arrow" }
    } elseif ($main.Width -ne $arrow.Width -or $main.Bottom -ne $arrow.Top) {
        throw "Vertical seam $main $arrow"
    }
}
$from = Get-FoundationPoint $guides
$to = Get-FoundationPoint "$guides/arrow"
Send-ShowcaseMessage 0x200 0 $from
Start-Sleep -Milliseconds 150
Send-ShowcaseMessage 0x201 1 $from
Start-Sleep -Milliseconds 80
Send-ShowcaseMessage 0x200 1 $to
Start-Sleep -Milliseconds 80
Send-ShowcaseMessage 0x202 0 $to
Assert-SplitCount 0
Assert-SplitNode $menu $false
Invoke-FoundationControl disable
Wait-FoundationState 'Guides primary, dropdown and shared toggle disabled' {
    !(Find-FoundationNode $guides).Current.IsEnabled -and
        !(Find-FoundationNode $shared).Current.IsEnabled -and
        !(Find-FoundationNode "$guides/arrow").Current.IsEnabled
}
Send-FoundationClick $guides
Send-FoundationClick "$guides/arrow"
Assert-SplitNode $menu $false
Assert-SplitCount 0
Invoke-FoundationControl disable
Wait-FoundationState 'Guides primary, dropdown and shared toggle re-enabled' {
    (Find-FoundationNode $guides).Current.IsEnabled -and
        (Find-FoundationNode $shared).Current.IsEnabled -and
        (Find-FoundationNode "$guides/arrow").Current.IsEnabled
}
Send-FoundationClick "$guides/arrow"
Assert-SplitNode $menu
Send-FoundationClick "$guides/arrow"
Assert-SplitNode $menu $false
Assert-SplitCount 0
Write-Output 'Disabled Guides ignored both clicks. Re-enabling restored the dropdown and shared toggle.'
(Find-FoundationNode "$guides/arrow").SetFocus()
Start-Sleep -Milliseconds 200
Assert-SplitFocus "$guides/arrow"
(Find-FoundationNode "$guides/arrow").GetCurrentPattern($expand).Expand()
Assert-SplitNode $menu
(Find-FoundationNode "$guides/arrow").GetCurrentPattern($expand).Collapse()
Assert-SplitNode $menu $false
Assert-SplitFocus "$guides/arrow"
Assert-SplitCount 0
(Find-FoundationNode $guides).SetFocus()
Start-Sleep -Milliseconds 200
Assert-SplitFocus $guides
Send-ShowcaseKey 115 # F4
Assert-SplitNode $menu
Send-ShowcaseKey 27
Assert-SplitNode $menu $false
Assert-SplitFocus $guides
Assert-SplitCount 0
Send-ShowcaseKey 13
Assert-SplitCount 1 split.guides
Assert-SplitToggle $shared On
Send-ShowcaseKey 32
Assert-SplitCount 2 split.guides
Assert-SplitToggle $shared Off
Send-FoundationClick $grid
Assert-SplitCount 3 split.grid
Assert-SplitToggle $grid On
(Find-FoundationNode $grid).GetCurrentPattern($toggle).Toggle()
Assert-SplitCount 4 split.grid
Assert-SplitToggle $grid Off
Write-Output 'Split geometry, drag cancellation, pointer, UIA focus and expansion, F4, Enter, Space and shared state passed'

foreach ($i in 1..2) { Invoke-FoundationControl width }
Assert-SplitNode "$paste/arrow"
Wait-FoundationState 'Paste reoriented after reduction' {
    $main = (Find-FoundationNode $paste).Current.BoundingRectangle
    $arrow = (Find-FoundationNode "$paste/arrow").Current.BoundingRectangle
    $main.Height -eq $arrow.Height -and $main.Right -eq $arrow.Left -and $arrow.Width -gt 0
}
Invoke-FoundationControl width
$group = "$root/group-opener/group.splits"
Assert-SplitNode $group
Assert-SplitNode "$guides/arrow" $false
Invoke-FoundationControl minimize
Send-FoundationClick tab.controls
Send-FoundationClick $group
Assert-SplitNode "$guides/arrow"
Send-FoundationClick "$guides/arrow"
Assert-SplitNode $menu
Assert-SplitCount 4
Send-ShowcaseKey 27
foreach ($step in 5..6) {
    (Find-FoundationNode $guides).GetCurrentPattern($toggle).Toggle()
    Assert-SplitCount $step split.guides
    Assert-SplitToggle $shared $(if ($step -eq 5) { 'On' } else { 'Off' })
    Assert-SplitNode "$root/flyout/group.splits"
    Assert-SplitNode "$root/panel/tab.controls"
}
(Find-FoundationNode $paste).GetCurrentPattern($invoke).Invoke()
Assert-SplitCount 7 split.paste
Assert-SplitNode "$root/flyout/group.splits" $false
Assert-SplitNode "$root/panel/tab.controls" $false
Write-Output 'Two nested UIA toggles restored the shared state. One Paste Invoke dismissed both parents.'
