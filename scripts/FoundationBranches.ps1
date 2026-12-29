# Run with Test-Foundation.ps1 -Branches. All input targets this Showcase only.
function Assert-BranchNode([string]$Id, [bool]$Present = $true) {
    $query = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::AutomationIdProperty, $Id)
    Wait-FoundationState "$Id present=$Present" {
        $window.FindAll([Windows.Automation.TreeScope]::Descendants, $query).Count -eq [int]$Present
    }
}

function Assert-BranchFocus([string]$Id) {
    Wait-FoundationState "visible $Id with focus when foreground" {
        $node = Find-FoundationNode $Id
        if ($node.Current.BoundingRectangle.Height -le 0) {
            throw "Missing visible bounds $($node.Current.BoundingRectangle)"
        }
        if ([RibbonKitTestWindow]::GetForegroundWindow() -eq $hwnd -and !$node.Current.HasKeyboardFocus) {
            $focused = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::HasKeyboardFocusProperty, $true)
            $actual = $window.FindFirst([Windows.Automation.TreeScope]::Descendants, $focused)
            throw "Foreground focus is on $($actual.Current.AutomationId)"
        }
        return $true
    }
    if ([RibbonKitTestWindow]::GetForegroundWindow() -eq $hwnd) {
        Write-Output "Foreground focus verified on $Id"
    }
}

Invoke-FoundationControl Foundations
Invoke-FoundationControl reduce-motion
Invoke-FoundationControl controls
$p = 'rk/foundation/placement'
$m = 'rk/foundation/menu'
$expand = [Windows.Automation.ExpandCollapsePattern]::Pattern
$invoke = [Windows.Automation.InvokePattern]::Pattern
$arrow = "$p/split.paste/arrow"
$root = "$m/split.paste"
$special = "$p/paste.special"
$format = "$p/paste.format"
$source = "$p/paste.source"
$last = "$p/paste.plain"
Send-FoundationClick $arrow
Assert-BranchNode $root
Assert-BranchFocus $special
Send-ShowcaseKey 39
Assert-BranchNode "$m/paste.special"
Assert-BranchFocus $format
if ((Find-FoundationNode "$p/paste.link").Current.IsEnabled) { throw 'Paste link must be disabled' }
Send-ShowcaseKey 39
Assert-BranchNode "$m/paste.format"
Assert-BranchFocus $source
$first = Find-FoundationNode $source
# AccessKit maps menu descriptions to UIA FullDescription (30159). The older
# managed AutomationElement wrapper only exposes HelpText. Import the Windows
# type library into the ignored build directory for this property check.
$expected = 'Keep the original fonts, colors and paragraph spacing.'
if ($first.Current.HelpText -ne $expected) {
    $interop = Join-Path (Split-Path -Parent $PSScriptRoot) 'target\RibbonKitUIA.dll'
    if (!(Test-Path -LiteralPath $interop)) {
        $tlb = Get-ChildItem "${env:ProgramFiles(x86)}\Microsoft SDKs\Windows" -Filter TlbImp.exe -Recurse |
            Select-Object -First 1
        if (!$tlb) { throw 'FullDescription check requires the .NET Framework SDK type library importer' }
        & $tlb.FullName "$env:windir\System32\UIAutomationCore.dll" /silent /namespace:RibbonKitUIA "/out:$interop"
        if ($LASTEXITCODE -ne 0) { throw 'UI Automation type import failed' }
    }
    Add-Type -Path $interop
    if (!('BranchDescription' -as [type])) {
        $refs = @($interop)
        if ($PSVersionTable.PSEdition -eq 'Core') { $refs += Join-Path $PSHOME 'ref\mscorlib.dll' }
        Add-Type -ReferencedAssemblies $refs -TypeDefinition @'
using RibbonKitUIA;
public static class BranchDescription {
    public static string Read(System.IntPtr hwnd, string id) {
        IUIAutomation client = new CUIAutomationClass();
        var condition = client.CreatePropertyCondition(30011, id);
        var row = client.ElementFromHandle(hwnd).FindFirst(TreeScope.TreeScope_Descendants, condition);
        return (string)row.GetCurrentPropertyValue(30159);
    }
}
'@
    }
    $description = [BranchDescription]::Read($hwnd, $source)
    if ($description -ne $expected) { throw "Unexpected FullDescription '$description'" }
    Write-Output "Verified UIA FullDescription on $source"
}
$bounds = (Find-FoundationNode "$m/paste.format").Current.BoundingRectangle
foreach ($id in $source, "$p/paste.palette", $last) {
    $row = (Find-FoundationNode $id).Current.BoundingRectangle
    if ($row.IsEmpty -or !$bounds.Contains($row)) { throw "$id outside $bounds at $row" }
}
$stale = $first.GetCurrentPattern($invoke)
Send-ShowcaseKey 35 # End
Assert-BranchFocus $last
Send-ShowcaseKey 37
Assert-BranchNode "$m/paste.format" $false
Assert-BranchFocus $format
Send-ShowcaseKey 27
Assert-BranchNode "$m/paste.special" $false
Assert-BranchFocus $special
(Find-FoundationNode $special).GetCurrentPattern($expand).Expand()
Assert-BranchNode "$m/paste.special"
(Find-FoundationNode $format).GetCurrentPattern($expand).Expand()
Assert-BranchNode "$m/paste.format"
try { $stale.Invoke() } catch [Windows.Automation.ElementNotAvailableException] {}
Assert-BranchNode "$m/paste.format"
if ((Find-FoundationNode result).Current.Name -notlike '0 executions*clicks 0') { throw 'Stale action delivered' }
(Find-FoundationNode $format).GetCurrentPattern($expand).Collapse()
Assert-BranchNode "$m/paste.format" $false
Send-FoundationClick "$p/paste.picture"
Assert-BranchNode "$m/paste.picture"
Assert-BranchNode "$m/paste.special" $false
Send-ShowcaseKey 27
Assert-BranchNode "$m/paste.picture" $false
Assert-BranchFocus "$p/paste.picture"
Send-ShowcaseKey 27
Assert-BranchNode $root $false
Write-Output 'LTR keyboard return, accessible help, physical row bounds, stale Invoke, ExpandCollapse and sibling replacement passed'

Invoke-FoundationControl direction
Send-FoundationClick $arrow
Assert-BranchNode $root
Send-ShowcaseKey 37
Assert-BranchNode "$m/paste.special"
Send-ShowcaseKey 37
Assert-BranchNode "$m/paste.format"
Send-ShowcaseKey 39
Assert-BranchNode "$m/paste.format" $false
Assert-BranchFocus $format
Send-ShowcaseKey 13
Assert-BranchNode "$m/paste.format"
Send-ShowcaseKey 35
Assert-BranchFocus $last
Send-ShowcaseKey 13
Wait-FoundationState 'one execution of last fallback row' {
    (Find-FoundationNode result).Current.Name -like '1 execution, last activation paste.plain*clicks 1'
}
Assert-BranchNode $root $false
Assert-BranchNode "$m/paste.special" $false
Assert-BranchNode "$m/paste.format" $false
Write-Output 'RTL branch keys and one execution of the final fallback row passed'

# Verify the same row clip used by branch anchors on a scrollable list. Pan a
# fraction of one row and compare actual device coordinates reported by UIA.
Send-FoundationClick "$p/sections"
Assert-BranchNode "$m/sections"
$id = "$p/select.1"
$before = (Find-FoundationNode $id).Current.BoundingRectangle
$point = Get-FoundationPoint $id
$dy = [int]($before.Height / 3)
$end = $point - ($dy -shl 16)
Send-ShowcaseMessage 0x200 0 $point
Start-Sleep -Milliseconds 130
Send-ShowcaseMessage 0x201 1 $point
Start-Sleep -Milliseconds 100
Send-ShowcaseMessage 0x200 1 $end
Start-Sleep -Milliseconds 120
Send-ShowcaseMessage 0x202 0 $end
Wait-FoundationState 'partially clipped first menu row' {
    $after = (Find-FoundationNode $id).Current.BoundingRectangle
    $after.Top -eq $before.Top -and $after.Height -gt 0 -and
        [Math]::Abs($before.Height - $after.Height - $dy) -le 1
}
$after = (Find-FoundationNode $id).Current.BoundingRectangle
Write-Output "UIA row height changed from $($before.Height) to $($after.Height) pixels at the same top edge"
Send-ShowcaseKey 27
Assert-BranchNode "$m/sections" $false
