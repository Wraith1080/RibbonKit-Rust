# Called by Test-Foundation.ps1 -PopupProof for this process's HWND only.
function Assert-ProofNode([string]$Id, [bool]$Present = $true) {
    $query = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::AutomationIdProperty, $Id)
    Wait-FoundationState "$Id present=$Present" {
        $found = $window.FindAll([Windows.Automation.TreeScope]::Descendants, $query)
        $found.Count -eq [int]$Present
    }
}

function Assert-ProofFocus([string]$Id) {
    if ([RibbonKitTestWindow]::GetForegroundWindow() -ne $hwnd) {
        Write-Output "No OS foreground focus for $Id"
        return
    }
    Wait-FoundationState "focus on $Id" { (Find-FoundationNode $Id).Current.HasKeyboardFocus }
    Write-Output "Foreground UIA keyboard focus verified on $Id"
}

function Assert-ProofCounts([int]$Commands, [int]$Outside) {
    Wait-FoundationState "counts $Commands/$Outside" {
        (Find-FoundationNode proof.result).Current.Name -like "Commands $Commands * Outside $Outside *"
    }
}

function Assert-ProofPattern([string]$Id, [string]$Expected) {
    Assert-ProofNode $Id
    $node = Find-FoundationNode $Id
    $names = @($node.GetSupportedPatterns() | ForEach-Object { $_.ProgrammaticName.Split('.')[0] -replace 'Identifiers$', '' })
    Write-Output "$Id  $($node.Current.Name)  $($node.Current.BoundingRectangle)  $names"
    $actual = @($names | Where-Object { $_ -in 'InvokePattern','TogglePattern','ExpandCollapsePattern' })
    if ($actual.Count -ne 1 -or $actual[0] -ne $Expected) { throw "Expected only $Expected on $Id. Found $actual" }
    if ($Expected -eq 'ExpandCollapsePattern') {
        $primary = Find-FoundationNode ($Id -replace '/arrow$', '')
        $a = $primary.Current.BoundingRectangle
        $b = $node.Current.BoundingRectangle
        if ($a.Width -le 0 -or $b.Width -le 0 -or $a.Right -gt $b.Left + 1 -or $primary.Current.Name -eq $node.Current.Name) {
            throw "Expected distinct split targets on $Id"
        }
    }
}

function Open-ProofGroup([string]$Mount) {
    Send-FoundationClick "rk/$Mount/tab/home"
    Assert-ProofNode "rk/$Mount/group-opener/tools"
    Send-FoundationClick "rk/$Mount/group-opener/tools"
    Assert-ProofNode "rk/$Mount/flyout/tools"
}

$left = 'rk/left/placement/guides'
$right = 'rk/right/placement/apply'
Open-ProofGroup left
Assert-ProofPattern $left TogglePattern
Assert-ProofPattern "$left/arrow" ExpandCollapsePattern
Invoke-FoundationControl $left
Assert-ProofCounts 1 0
Send-FoundationClick "$left/arrow"
Assert-ProofNode "$left/more"
Send-FoundationClick "$left/more"
Assert-ProofNode "$left/run"
Send-FoundationClick "$left/run"
Assert-ProofCounts 2 0
Assert-ProofFocus "$left/run"
Start-Sleep -Milliseconds 1600
$gone = "$left/run"
foreach ($id in "$left/more", "$left/arrow", 'rk/left/group-opener/tools', 'rk/left/tab/home') {
    Send-ShowcaseKey 27
    Assert-ProofFocus $id
    Assert-ProofNode $id
    Assert-ProofNode $gone $false
    $gone = $id
}
Assert-ProofNode 'rk/left/panel/home' $false
Open-ProofGroup left
$patternId = [Windows.Automation.ExpandCollapsePattern]::Pattern
(Find-FoundationNode "$left/arrow").GetCurrentPattern($patternId).Expand()
Assert-ProofNode "$left/more"
(Find-FoundationNode "$left/arrow").GetCurrentPattern($patternId).Collapse()
Assert-ProofNode "$left/more" $false
Send-FoundationClick "$left/arrow"
Send-FoundationClick "$left/more"
Assert-ProofNode "$left/run"
# Release the old mouse press after Escape retires the leaf.
$xy = Get-FoundationPoint "$left/run"
Send-ShowcaseMessage 0x200 0 $xy
Start-Sleep -Milliseconds 100
Send-ShowcaseMessage 0x201 1 $xy
Start-Sleep -Milliseconds 100
Send-ShowcaseKey 27
Send-ShowcaseMessage 0x202 0 $xy
Assert-ProofNode "$left/run" $false
Assert-ProofNode "$left/more"
Assert-ProofCounts 2 0
Send-FoundationClick "$left/more"
Assert-ProofNode "$left/run"
Send-FoundationClick "$left/more"
Assert-ProofNode "$left/run" $false
Assert-ProofNode "$left/more"
Send-FoundationClick 'rk/left/placement/grid'
Assert-ProofNode "$left/more" $false
Assert-ProofNode 'rk/left/flyout/tools'
Assert-ProofCounts 3 0
Send-FoundationClick "$left/arrow"
Send-FoundationClick "$left/more"
Assert-ProofNode "$left/run"
Send-FoundationClick proof.outside
Assert-ProofCounts 3 1
Assert-ProofNode 'rk/left/panel/home' $false
Assert-ProofFocus proof.outside
Open-ProofGroup right
Assert-ProofPattern $right InvokePattern
Assert-ProofPattern "$right/arrow" ExpandCollapsePattern
Invoke-FoundationControl $right
Assert-ProofCounts 4 1
Assert-ProofNode 'rk/right/panel/home' $false
Open-ProofGroup right
Send-FoundationClick "$right/arrow"
Send-FoundationClick "$right/more"
Send-FoundationClick "$right/run"
Assert-ProofCounts 5 1
Assert-ProofNode 'rk/right/panel/home' $false
