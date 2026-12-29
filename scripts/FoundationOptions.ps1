# Run through Test-Foundation.ps1 -Options. Only the launched window is queried.
$root = 'rk/foundation/placement'
$guides = "$root/guides.check"
$mixed = "$root/mixed"
$lines = "$root/lines"
$toggle = [Windows.Automation.TogglePattern]::Pattern
$selection = [Windows.Automation.SelectionPattern]::Pattern
$item = [Windows.Automation.SelectionItemPattern]::Pattern

function Assert-OptionToggle([string]$Id, [string]$Value) {
    Wait-FoundationState "$Id toggle $Value" {
        (Find-FoundationNode $Id).GetCurrentPattern($toggle).Current.ToggleState.ToString() -eq $Value
    }
}

function Assert-OptionSelection([string]$Choice) {
    Wait-FoundationState "only $Choice selected" {
        $pattern = (Find-FoundationNode $lines).GetCurrentPattern($selection)
        $selected = $pattern.Current.GetSelection()
        $selected.Count -eq 1 -and $selected[0].Current.AutomationId -eq "$lines/item/$Choice" -and
            (Find-FoundationNode "$lines/item/$Choice").GetCurrentPattern($item).Current.IsSelected
    }
    Write-Output "Selection verified on $Choice"
}

Invoke-FoundationControl Foundations
Invoke-FoundationControl reduce-motion
Invoke-FoundationControl controls
Assert-OptionToggle $guides Off
(Find-FoundationNode $guides).GetCurrentPattern($toggle).Toggle()
Assert-OptionToggle "$root/split.guides" On
Assert-OptionToggle "$root/guides.shared" On
Send-FoundationClick "$root/split.guides"
Assert-OptionToggle $guides Off
Write-Output 'Checkbox and split share one toggle'
Assert-OptionToggle $mixed Indeterminate
foreach ($value in 'Off','On','Indeterminate') {
    (Find-FoundationNode $mixed).GetCurrentPattern($toggle).Toggle()
    Assert-OptionToggle $mixed $value
}
Write-Output 'Three-state cycle verified'
Assert-OptionSelection single
if ((Find-FoundationNode "$lines/item/medium").Current.IsEnabled) { throw 'Disabled spacing is enabled' }
$old = (Find-FoundationNode "$lines/item/double").GetCurrentPattern($item)
$old.Select()
Assert-OptionSelection double
$old.Select()
Assert-OptionSelection double
Send-FoundationClick "$lines/item/single"
Assert-OptionSelection single
(Find-FoundationNode "$lines/item/single").SetFocus()
Start-Sleep -Milliseconds 150
Send-ShowcaseKey 40
Assert-OptionSelection double
Send-ShowcaseKey 40
Assert-OptionSelection single
Write-Output 'Radio selection, repeated Select, pointer, arrow skip and wrap verified'
Invoke-FoundationControl controls
Invoke-FoundationControl controls
Assert-OptionSelection single
try { $old.Select() } catch [Windows.Automation.ElementNotAvailableException] {}
Start-Sleep -Milliseconds 250
Assert-OptionSelection single
Write-Output 'Retired radio provider cannot select in replacement'
foreach ($i in 1..3) { Invoke-FoundationControl width }
Invoke-FoundationControl minimize
Send-FoundationClick tab.controls
Send-FoundationClick group-opener/group.options
Assert-OptionToggle $mixed Indeterminate
(Find-FoundationNode $mixed).GetCurrentPattern($toggle).Toggle()
Assert-OptionToggle $mixed Off
(Find-FoundationNode "$lines/item/double").GetCurrentPattern($item).Select()
Assert-OptionSelection double
$null = Find-FoundationNode flyout/group.options
$null = Find-FoundationNode panel.controls
Wait-FoundationState 'only the two binary commands clicked' { (Find-FoundationNode result).Current.Name -like '2 execution*clicks 2' }
Write-Output 'Mixed toggle and radio kept both parents open without command clicks'
