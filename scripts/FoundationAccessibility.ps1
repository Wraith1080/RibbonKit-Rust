# Invoked by Test-Foundation.ps1 -Accessibility for its own showcase process.
function Assert-Children([string]$ParentId, [string[]]$Expected) {
    $children = (Find-FoundationNode $ParentId).FindAll(
        [Windows.Automation.TreeScope]::Children, [Windows.Automation.Condition]::TrueCondition)
    $ids = @($children | ForEach-Object { $_.Current.AutomationId })
    $expectedIds = @($Expected | ForEach-Object { "rk/foundation/$_" })
    if (($ids -join '|') -cne ($expectedIds -join '|')) {
        throw "Unexpected children of $ParentId ($ids)"
    }
}

function Assert-HomeTree {
    Assert-Children root 'strip','panel/tab.home'
    Assert-Children strip 'tab/tab.home','tab/tab.view'
    Assert-Children panel.home 'group/group.font','group/group.favorites','group/group.clipboard','group/group.editing'
    Assert-Children group.font 'placement/bold.primary','placement/font.launcher'
    Assert-Children group.favorites 'placement/bold.favorite','placement/paste.favorite'
    Assert-Children group.clipboard 'placement/clipboard.paint','placement/clipboard.cut','placement/clipboard.copy','placement/clipboard.paste'
    Assert-Children group.editing 'placement/editing.find','placement/editing.replace','placement/editing.select'
    $all = (Find-FoundationNode root).FindAll(
        [Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
    if ($all.Count -ne 19) { throw "Unexpected descendant count $($all.Count)" }
    foreach ($node in $all) {
        $c = $node.Current
        if (!$c.Name.Trim() -or !$c.IsEnabled -or $c.BoundingRectangle.IsEmpty) {
            throw "Missing name, state or bounds on $($c.AutomationId)"
        }
        if ($c.AutomationId -like '*/placement/*') {
            $toggle = $c.AutomationId -like '*/bold.*'
            $pattern = $null
            if (!$c.IsKeyboardFocusable -or
                $c.ControlType -ne [Windows.Automation.ControlType]::Button -or
                $node.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$pattern) -ne $toggle -or
                $node.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$pattern) -eq $toggle) {
                throw "Invalid button patterns on $($c.AutomationId)"
            }
        }
    }
    $index = 0
    foreach ($id in 'tab.home','tab.view') {
        $node = Find-FoundationNode $id
        $index++
        if ($node.GetCurrentPropertyValue([Windows.Automation.AutomationElement]::PositionInSetProperty) -ne $index -or
            $node.GetCurrentPropertyValue([Windows.Automation.AutomationElement]::SizeOfSetProperty) -ne 2) {
            throw "Invalid set position on $id"
        }
    }
}

function Assert-Event([string]$Kind, [string]$Id) {
    $expected = "$Kind rk/foundation/$Id"
    Wait-FoundationState "UIA event $expected" { $events.Snapshot() -ccontains $expected }
}

function Assert-Blocked([scriptblock]$Action, [type]$ExceptionType) {
    try { & $Action }
    catch {
        if ($_.Exception.GetBaseException() -is $ExceptionType) { return }
        throw
    }
    throw "Expected $ExceptionType"
}

function Assert-Language([string]$Locale, [string]$Tab, [string]$Bold) {
    foreach ($id in 'root','strip','tab.home','panel.home','group.font','bold.primary','bold.favorite','font.launcher') {
        $node = Find-FoundationNode $id
        $culture = $node.GetCurrentPropertyValue([Windows.Automation.AutomationElement]::CultureProperty)
        if ($culture.Name -ne $Locale) { throw "Wrong culture on $id ($culture)" }
        if ($id -in 'tab.home','panel.home' -and $node.Current.Name -cne $Tab) { throw "Wrong $id label" }
        if ($id -like 'bold.*' -and $node.Current.Name -cne $Bold) { throw "Wrong $id name" }
    }
}

$extraClicks = 0
$boldName = 'Bold'
Assert-FoundationState 0 None $false
Assert-RibbonControls
Assert-HomeTree
Assert-Language en-US Home Bold
Write-Output 'Late attachment, single selected panel, ordered tree, names, bounds and patterns verified'
$events = [FoundationEvents]::new($window)
try {
    $paste = Find-FoundationNode paste.favorite
    $paste.SetFocus()
    Start-Sleep -Milliseconds 300
    if ([RibbonKitTestWindow]::GetForegroundWindow() -eq $hwnd) {
        Assert-Event Focus placement/paste.favorite
        if (!$paste.Current.HasKeyboardFocus) { throw 'Paste focus property missing after notification' }
        Write-Output 'Foreground Paste focus event and property verified'
    } else {
        Write-Output 'Background window, foreground focus check skipped'
    }
    Send-ShowcaseKey 13
    Assert-FoundationState 1 paste.favorite $false
    Invoke-FoundationControl bold.favorite
    Assert-FoundationState 2 bold.favorite $true
    Invoke-FoundationControl language
    $boldName = 'Tebal'
    Assert-Language id-ID Beranda Tebal
    foreach ($pair in @{'root'='Perintah dokumen';'strip'='Tab pita';'group.font'='Fon';
        'paste.favorite'='Tempel';'font.launcher'='Opsi fon lainnya'}.GetEnumerator()) {
        if ((Find-FoundationNode $pair.Key).Current.Name -cne $pair.Value) { throw "Wrong name for $($pair.Key)" }
    }
    Invoke-FoundationControl disable
    Assert-FoundationState 2 bold.favorite $true $false
    foreach ($id in 'bold.primary','bold.favorite') {
        foreach ($kind in 'ToggleState','Name','IsEnabled') { Assert-Event $kind "placement/$id" }
        Assert-Blocked { Invoke-FoundationControl $id } ([Windows.Automation.ElementNotEnabledException])
    }
    Assert-Event Name root
    Assert-Event Name panel/tab.home
    Assert-Event Name placement/font.launcher
    Invoke-FoundationControl disable
    Write-Output 'Both toggles, localized names and enabled-state notifications verified'

    $copy = (Find-FoundationNode clipboard.copy).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern)
    Invoke-FoundationControl lock-clipboard
    foreach ($id in 'group.clipboard','clipboard.copy','clipboard.paint') {
        $c = (Find-FoundationNode $id).Current
        if ($c.IsEnabled -or $c.IsKeyboardFocusable) { throw "Disabled group leaked $id" }
    }
    Assert-Blocked { $copy.Invoke() } ([Windows.Automation.ElementNotEnabledException])
    Invoke-FoundationControl lock-clipboard
    Invoke-FoundationControl lock-home
    Assert-RibbonSelection tab.home
    Assert-FoundationState 2 bold.favorite $true $false
    foreach ($id in 'tab.home','panel.home','group.font','font.launcher','paste.favorite') {
        $c = (Find-FoundationNode $id).Current
        if ($c.IsEnabled -or $c.IsKeyboardFocusable) { throw "Disabled tab leaked $id" }
    }
    if (!(Find-FoundationNode tab.view).Current.IsEnabled) { throw 'Sibling tab disabled' }
    Invoke-FoundationControl lock-home
    Assert-HomeTree
    Invoke-FoundationControl tab.view
    Assert-RibbonSelection tab.view
    Assert-Event Selected tab/tab.view
    Assert-Event IsSelected tab/tab.home
    Assert-Event IsSelected tab/tab.view
    Assert-Children root 'strip','panel/tab.view'
    Assert-Children panel.view 'group/group.view'
    Assert-Children group.view 'placement/view.launcher'
    Assert-Blocked { $copy.Invoke() } ([Windows.Automation.ElementNotAvailableException])
    if ([RibbonKitTestWindow]::GetForegroundWindow() -eq $hwnd) {
        Assert-Event Focus tab/tab.view
        if (!(Find-FoundationNode tab.view).Current.HasKeyboardFocus) { throw 'Focus did not follow View' }
        Write-Output 'Foreground View focus event and property verified'
    } else {
        Write-Output 'Background window, View focus check skipped'
    }
    Invoke-FoundationControl view.launcher
    $extraClicks++
    Wait-FoundationState 'exactly one event-only click' {
        (Find-FoundationNode result).Current.Name -eq '2 executions, last activation view.launcher, checked True, clicks 3'
    }
    Invoke-FoundationControl tab.home
    Assert-Event Selected tab/tab.home
    Assert-FoundationState 2 view.launcher $true
    Write-Output 'Disabled ancestors, stale Invoke, selection events and event-only launcher verified'

    Invoke-FoundationControl direction
    Invoke-FoundationControl language
    Assert-Language ar-SA 'الصفحة الرئيسية' 'غامق'
    Assert-HomeTree
    if ((Find-FoundationNode tab.home).Current.BoundingRectangle.Left -le
        (Find-FoundationNode tab.view).Current.BoundingRectangle.Left) { throw 'RTL header positions' }
    Invoke-FoundationControl language
    Assert-Language he-IL 'בית' 'מודגש'
    Invoke-FoundationControl direction
    Assert-Language he-IL 'בית' 'מודגש'
    Invoke-FoundationControl language
    Assert-Language en-US 'Home · الرئيسية (12)' '太字'
    if ((Find-FoundationNode clipboard.paint).Current.Name -cne 'FormatPainterWithAVeryLongUnbrokenLabel' -or
        (Find-FoundationNode font.launcher).Current.Name -cne 'More font options · 字体') { throw 'Lost full or overridden name' }
    Invoke-FoundationControl language
    $boldName = 'Bold'
    Assert-Language en-US Home Bold
    Assert-FoundationState 2 view.launcher $true
    Invoke-FoundationControl narrow
    $clipped = Find-FoundationNode editing.select
    if ($clipped.Current.BoundingRectangle.Width -gt 0) { throw 'Expected clipped Select all' }
    if (!$clipped.Current.IsOffscreen) { Write-Output 'Provider gap: empty bounds without IsOffscreen on clipped Select all' }
    Invoke-FoundationControl editing.select
    Assert-FoundationState 3 editing.select $true
    Invoke-FoundationControl narrow
    # Change tabs as soon as the preceding tree update is observable.
    foreach ($i in 1..3) {
        foreach ($id in 'tab.view','tab.home') {
            (Find-FoundationNode $id).GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Select()
            Assert-RibbonSelection $id
        }
    }
    Invoke-FoundationControl visibility
    Assert-RibbonSelection tab.view
    Assert-Children strip 'tab/tab.view'
    $remaining = Find-FoundationNode tab.view
    if ($remaining.GetCurrentPropertyValue([Windows.Automation.AutomationElement]::PositionInSetProperty) -ne 1 -or
        $remaining.GetCurrentPropertyValue([Windows.Automation.AutomationElement]::SizeOfSetProperty) -ne 1) {
        throw 'Hidden Home still occupies a position in the tab strip'
    }
    Invoke-FoundationControl visibility
    Assert-RibbonSelection tab.view
    Invoke-FoundationControl tab.home
    Assert-HomeTree
    Assert-FoundationState 3 editing.select $true
    Write-Output 'Live language round trip, RTL order, clipped invocation and panel replacement verified'
} finally {
    $events.Dispose()
    $observed = $events.Snapshot()
    $observed | Group-Object { $_.Split(' ')[0] } | ForEach-Object { Write-Output "$($_.Name) events=$($_.Count)" }
    if (!($observed -like 'Structure *')) { Write-Output 'Provider gap: no ribbon StructureChanged event observed' }
}
