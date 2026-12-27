# Run through Test-Foundation.ps1 -Menus against its own showcase window.
function Assert-MenuNode([string]$Id, [bool]$Present = $true) {
    $query = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::AutomationIdProperty, $Id)
    Wait-FoundationState "$Id present=$Present" {
        $window.FindAll([Windows.Automation.TreeScope]::Descendants, $query).Count -eq [int]$Present
    }
}

function Assert-MenuFocus([string]$Id) {
    Wait-FoundationState "$Id visible and focused" {
        $node = Find-FoundationNode $Id
        $node.Current.BoundingRectangle.Height -gt 0 -and
            ([RibbonKitTestWindow]::GetForegroundWindow() -ne $hwnd -or $node.Current.HasKeyboardFocus)
    }
    if ([RibbonKitTestWindow]::GetForegroundWindow() -eq $hwnd) {
        Write-Output "Foreground focus verified on $Id"
    }
}

Invoke-FoundationControl Foundations
Invoke-FoundationControl reduce-motion
Invoke-FoundationControl controls
$select = 'rk/foundation/placement/select'
$list = 'rk/foundation/placement/sections'
$menu = 'rk/foundation/menu/select'
$expand = [Windows.Automation.ExpandCollapsePattern]::Pattern
Assert-MenuNode $select
if ((Find-FoundationNode $select).Current.Name -ne 'Select') { throw 'Wrong menu button name' }
$xy = Get-FoundationPoint $select
Send-ShowcaseMessage 0x200 0 $xy
Send-ShowcaseMessage 0x201 1 $xy
Assert-MenuNode $menu
Assert-MenuFocus "$select.all"
if ((Find-FoundationNode $select).GetCurrentPattern($expand).Current.ExpandCollapseState.ToString() -ne 'Expanded') {
    throw 'Dropdown did not expand on down'
}
Send-ShowcaseMessage 0x202 0 (Get-FoundationPoint "$select.all")
Assert-MenuNode "$select.hidden" $false
if ((Find-FoundationNode "$select.objects").Current.IsEnabled) { throw 'Disabled item enabled' }
if ((Find-FoundationNode result).Current.Name -notlike '0 executions*clicks 0') { throw 'Opening delivered an action' }
Send-FoundationClick "$select.objects"
Assert-MenuNode $menu
$oldItem = Find-FoundationNode "$select.all"
if ($oldItem.Current.Name -ne 'Select all' -or $oldItem.Current.ControlType -ne [Windows.Automation.ControlType]::MenuItem) {
    throw "Wrong menu item $($oldItem.Current.Name) $($oldItem.Current.ControlType.ProgrammaticName)"
}
$stale = $oldItem.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern)
Send-FoundationClick $select
Assert-MenuNode $menu $false
(Find-FoundationNode $select).GetCurrentPattern($expand).Expand()
Assert-MenuNode $menu
try { $stale.Invoke() } catch [Windows.Automation.ElementNotAvailableException] {}
Assert-MenuNode $menu
(Find-FoundationNode $select).GetCurrentPattern($expand).Collapse()
Assert-MenuNode $menu $false
Assert-MenuFocus $select
if ((Find-FoundationNode $select).GetCurrentPattern($expand).Current.ExpandCollapseState.ToString() -ne 'Collapsed') {
    throw 'Dropdown did not collapse'
}
Write-Output 'Pointer down, release guard, repeated press, named rows, disabled and hidden state, stale Invoke and ExpandCollapse passed'
(Find-FoundationNode $list).SetFocus()
Start-Sleep -Milliseconds 200
Send-ShowcaseKey 38
Assert-MenuFocus "$select.40"
if ((Find-FoundationNode "$select.1").Current.BoundingRectangle.Height -gt 0) { throw 'First row still visible after Up' }
Send-ShowcaseKey 36
Assert-MenuFocus "$select.1"
if ((Find-FoundationNode "$select.40").Current.BoundingRectangle.Height -gt 0) { throw 'Last row still visible after Home' }
Send-ShowcaseKey 35
Assert-MenuFocus "$select.40"
Send-ShowcaseKey 27
Assert-MenuFocus $list
Assert-MenuNode "$select.40" $false
Send-FoundationClick $select
Invoke-FoundationControl "$select.similar"
Wait-FoundationState 'one command' { (Find-FoundationNode result).Current.Name -like '1 execution, last activation select.similar*clicks 1' }
Assert-MenuNode $menu $false
Write-Output 'Up, Home, End, Escape and one action passed'
foreach ($i in 1..3) { Invoke-FoundationControl width }
$group = 'rk/foundation/group-opener/group.selection'
Assert-MenuNode $group
Send-FoundationClick $group
Send-FoundationClick $select
Assert-MenuNode $menu
Send-ShowcaseKey 27
Assert-MenuFocus $select
Assert-MenuNode $menu $false
Send-ShowcaseKey 27
Assert-MenuFocus $group
Invoke-FoundationControl minimize
Send-FoundationClick tab.controls
Send-FoundationClick $group
Send-FoundationClick $select
Assert-MenuNode $menu
Send-FoundationClick "$select.all"
Wait-FoundationState 'two commands' { (Find-FoundationNode result).Current.Name -like '2 executions, last activation select.all*clicks 2' }
Assert-MenuNode $menu $false
Assert-MenuNode 'rk/foundation/flyout/group.selection' $false
Assert-MenuNode 'rk/foundation/panel/tab.controls' $false
Write-Output 'Collapsed group and temporary chain passed'
