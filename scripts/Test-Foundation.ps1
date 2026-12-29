# Windows integration smoke test. All UIA queries and posted messages target the
# window launched here. The desktop pointer and system keyboard are left alone.
[CmdletBinding()]
param(
    [ValidateSet('debug','release')][string]$Profile = 'debug',
    [string]$ExpectedAdapter,
    [switch]$Foreground,
    [switch]$Native,
    [switch]$Flyouts,
    [switch]$Minimized,
    [switch]$Motion,
    [switch]$Accessibility,
    [switch]$Menus,
    [switch]$Branches,
    [switch]$Splits,
    [switch]$Options,
    [switch]$PopupProof
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
if ($Accessibility) {
    if (-not ('FoundationEvents' -as [type])) {
        Add-Type -AssemblyName WindowsBase
        $refs = [AppDomain]::CurrentDomain.GetAssemblies() |
            Where-Object { $_.GetName().Name -in 'UIAutomationClient','UIAutomationTypes','WindowsBase' } |
            ForEach-Object { $_.Location }
        if ($PSVersionTable.PSEdition -eq 'Core') { $refs += @('System.Collections','System.Threading') }
        Add-Type -Path (Join-Path $PSScriptRoot 'FoundationEvents.cs') -ReferencedAssemblies $refs
    }
}
if (-not ('RibbonKitTestWindow' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class RibbonKitTestWindow {
    [StructLayout(LayoutKind.Sequential)] public struct Point { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)] private struct GuiThreadInfo {
        public uint Size, Flags;
        public IntPtr Active, Focus, Capture, MenuOwner, MoveSize, Caret;
        public int Left, Top, Right, Bottom;
    }
    [DllImport("user32.dll")] private static extern uint GetWindowThreadProcessId(IntPtr hwnd, IntPtr processId);
    [DllImport("user32.dll")] private static extern bool GetGUIThreadInfo(uint threadId, ref GuiThreadInfo info);
    public static bool HasCapture(IntPtr hwnd) {
        var info = new GuiThreadInfo { Size = (uint)Marshal.SizeOf(typeof(GuiThreadInfo)) };
        var thread = GetWindowThreadProcessId(hwnd, IntPtr.Zero);
        if (thread == 0 || !GetGUIThreadInfo(thread, ref info)) throw new InvalidOperationException("Cannot read showcase capture state");
        return info.Capture == hwnd;
    }
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hwnd, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool ScreenToClient(IntPtr hwnd, ref Point p);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hwnd);
}
'@
}

function Find-FoundationNode([string]$Id) {
    $property = [Windows.Automation.AutomationElement]::AutomationIdProperty
    $value = "foundation.$Id"
    if ($Id -like 'rk/*' -or $Id -like 'proof.*') {
        $value = $Id
    } elseif ($Id -in 'Foundations','Scrolling') {
        $property = [Windows.Automation.AutomationElement]::NameProperty
        $value = $Id
    } elseif ($Id -like 'panel.*') {
        $value = "rk/foundation/panel/tab.$($Id.Substring(6))"
    } elseif ($Id -like 'tab.*') {
        $value = "rk/foundation/tab/$Id"
    } elseif ($Id -match '^(bold|paste|font|view|clipboard|editing)\.') {
        $value = "rk/foundation/placement/$Id"
    } elseif ($Id -in 'strip', 'root', 'minimize' -or $Id -match '^(scroll|group-opener|flyout)/') {
        $value = "rk/foundation/$Id"
    } elseif ($Id -like 'group.*') {
        $value = "rk/foundation/group/$Id"
    }
    $query = [Windows.Automation.PropertyCondition]::new($property, $value)
    $node = $window.FindFirst([Windows.Automation.TreeScope]::Descendants, $query)
    if (!$node) { throw "Missing UI Automation element $value" }
    return $node
}

function Wait-FoundationState([string]$Description, [scriptblock]$Condition) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 75
        if ($app.HasExited) { throw "Showcase exited while waiting for $Description" }
        try {
            if (& $Condition) { return }
        } catch {
            # A new page or tab can replace the accessible subtree between queries.
            $detail = $_.Exception.Message
        }
    } while ($timer.Elapsed.TotalSeconds -lt 5)
    $resultId = if ($PopupProof) { 'proof.result' } else { 'result' }
    $observed = try { (Find-FoundationNode $resultId).Current.Name } catch { $_.Exception.Message }
    throw "Timed out waiting for $Description. $detail Last showcase result was $observed"
}

function Invoke-FoundationControl([string]$Id) {
    $node = Find-FoundationNode $Id
    $pattern = $null
    if ($node.TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) {
        $pattern.Invoke()
    } elseif ($node.TryGetCurrentPattern([Windows.Automation.TogglePattern]::Pattern, [ref]$pattern)) {
        $pattern.Toggle()
    } elseif ($node.TryGetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern, [ref]$pattern)) {
        $pattern.Select()
    } else {
        throw "No activation pattern on $Id"
    }
    Start-Sleep -Milliseconds 200
}

function Send-ShowcaseMessage([int]$Message, [int]$W, [int]$L) {
    if ($app.HasExited -or ![RibbonKitTestWindow]::PostMessage($hwnd, $Message, $W, $L)) {
        throw "Could not post message $Message to the showcase"
    }
}

function Send-ShowcaseKey([int]$VirtualKey) {
    Send-ShowcaseMessage 0x100 $VirtualKey 1
    Start-Sleep -Milliseconds 80
    Send-ShowcaseMessage 0x101 $VirtualKey (-1073741823)
    Start-Sleep -Milliseconds 200
}

function Get-FoundationPoint([string]$Id, [double]$HorizontalFraction = 0.5) {
    $bounds = (Find-FoundationNode $Id).Current.BoundingRectangle
    $point = [RibbonKitTestWindow+Point]::new()
    $point.X = [int]($bounds.Left + $bounds.Width * $HorizontalFraction)
    $point.Y = [int]($bounds.Top + $bounds.Height / 2)
    if (![RibbonKitTestWindow]::ScreenToClient($hwnd, [ref]$point)) { throw 'Cannot locate button' }
    return $point.X + ($point.Y -shl 16)
}

function Send-FoundationClick([string]$Id, [double]$HorizontalFraction = 0.5) {
    $xy = Get-FoundationPoint $Id $HorizontalFraction
    Send-ShowcaseMessage 0x200 0 $xy # move
    Start-Sleep -Milliseconds 150
    Send-ShowcaseMessage 0x201 1 $xy # left down
    Start-Sleep -Milliseconds 80
    Send-ShowcaseMessage 0x202 0 $xy # left up
    Start-Sleep -Milliseconds 200
}

function Assert-FoundationState([int]$Count, [string]$Last, [bool]$Checked, [bool]$Enabled = $true) {
    $noun = if ($Count -eq 1) { 'execution' } else { 'executions' }
    $expected = "$Count $noun, last activation $Last, checked $Checked"
    $expected += ", clicks $($Count + $extraClicks)"
    Wait-FoundationState $expected {
        if ((Find-FoundationNode result).Current.Name -ne $expected) { return $false }
        foreach ($id in 'bold.primary', 'bold.favorite') {
            $node = Find-FoundationNode $id
            $toggle = $node.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern)
            $state = if ($Checked) { 'On' } else { 'Off' }
            if ($toggle.Current.ToggleState.ToString() -ne $state -or
                $node.Current.Name -ne $boldName -or
                $node.Current.IsEnabled -ne $Enabled -or
                $node.Current.IsKeyboardFocusable -ne $Enabled) { return $false }
        }
        return $true
    }
    Write-Output "$expected, label $boldName, enabled $Enabled"
}

function Assert-RibbonSelection([string]$Id) {
    Wait-FoundationState "single selection $Id" {
        $list = Find-FoundationNode strip
        $selection = (Find-FoundationNode $Id).GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern)
        $pattern = $list.GetCurrentPattern([Windows.Automation.SelectionPattern]::Pattern)
        $items = $pattern.Current.GetSelection()
        $selection.Current.IsSelected -and
            $selection.Current.SelectionContainer.Current.AutomationId -eq $list.Current.AutomationId -and
            $pattern.Current.IsSelectionRequired -and !$pattern.Current.CanSelectMultiple -and
            $items.Count -eq 1 -and $items[0].Current.AutomationId -eq "rk/foundation/tab/$Id"
    }
}

function Assert-RibbonControls {
    Assert-RibbonSelection tab.home
    foreach ($entry in @{'root'='Document commands'; 'group.font'='Font'; 'paste.favorite'='Paste'; 'font.launcher'='More font options'}.GetEnumerator()) {
        $node = Find-FoundationNode $entry.Key
        if ($node.Current.Name -ne $entry.Value) { throw "Wrong name for $($entry.Key)" }
    }
    $pattern = $null
    if ((Find-FoundationNode bold.primary).TryGetCurrentPattern([Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) {
        throw 'Toggle exposes a second activation pattern'
    }
    foreach ($id in 'font.launcher','paste.favorite') {
        $null = (Find-FoundationNode $id).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern)
    }
    Write-Output 'Ribbon names, selection container, Invoke and Toggle patterns verified'
}

function Assert-RibbonViewport {
    $full = (Find-FoundationNode editing.select).Current.BoundingRectangle
    $group = (Find-FoundationNode group.favorites).Current.BoundingRectangle
    Invoke-FoundationControl narrow
    Wait-FoundationState 'clipped RTL touch group and hidden Select all' {
        $bounds = (Find-FoundationNode group.favorites).Current.BoundingRectangle
        $root = (Find-FoundationNode root).Current.BoundingRectangle
        $hidden = (Find-FoundationNode editing.select).Current.BoundingRectangle
        $bounds.Width -gt 0 -and $bounds.Width -lt $group.Width -and
            $bounds.Left -gt $root.Left -and $hidden.Width -le 0
    }
    (Find-FoundationNode editing.select).SetFocus()
    Wait-FoundationState 'focus reveals the entire Select all target within the body' {
        $bounds = (Find-FoundationNode editing.select).Current.BoundingRectangle
        $root = (Find-FoundationNode root).Current.BoundingRectangle
        $bounds.Width -gt 0 -and [Math]::Abs($bounds.Width - $full.Width) -le 1 -and
            $bounds.Left -gt $root.Left -and $bounds.Right -lt $root.Right -and
            (Find-FoundationNode bold.primary).Current.BoundingRectangle.Width -le 0
    }
    Send-FoundationClick editing.select
    Assert-FoundationState 9 editing.select $false
    Invoke-FoundationControl tab.view
    Invoke-FoundationControl tab.home
    Wait-FoundationState 'tab switch restores the leading group' {
        (Find-FoundationNode bold.primary).Current.BoundingRectangle.Width -gt 0 -and
            (Find-FoundationNode editing.select).Current.BoundingRectangle.Width -le 0
    }
    # Click outside the centered 8-unit arrow but inside its 44-unit Touch target.
    Send-FoundationClick font.launcher 0.2
    Assert-FoundationState 10 font.launcher $false
    Write-Output 'RTL clipping, focus reveal, pointer hit, scroll reset and launcher padding verified'
}

function Assert-RibbonInput {
    # The preceding viewport check leaves RTL and Touch enabled.
    Invoke-FoundationControl narrow
    (Find-FoundationNode tab.home).SetFocus()
    Start-Sleep -Milliseconds 150
    Send-ShowcaseKey 37 # Left in RTL selects View
    Assert-RibbonSelection tab.view
    Send-ShowcaseKey 36 # Home
    Assert-RibbonSelection tab.home
    Send-ShowcaseKey 40 # Down into Bold
    Send-ShowcaseKey 40 # Down to launcher
    Send-ShowcaseKey 13
    Assert-FoundationState 11 font.launcher $false
    Send-ShowcaseKey 27 # Escape back to strip
    Send-ShowcaseKey 35 # End
    Assert-RibbonSelection tab.view
    Send-ShowcaseKey 37 # Wrap to Home
    Assert-RibbonSelection tab.home
    Invoke-FoundationControl direction
    Invoke-FoundationControl density
    (Find-FoundationNode tab.home).SetFocus()
    Start-Sleep -Milliseconds 150
    Send-ShowcaseKey 39
    Assert-RibbonSelection tab.view
    Send-ShowcaseKey 37
    Send-ShowcaseKey 40
    Send-ShowcaseKey 39 # Large Bold to Small Bold
    Send-ShowcaseKey 39 # Paste
    Send-ShowcaseKey 39 # Format painter
    Send-ShowcaseKey 39 # Middle row, Copy
    Send-ShowcaseKey 13
    Assert-FoundationState 12 clipboard.copy $false
    Send-ShowcaseKey 40 # Paste in Clipboard
    Send-ShowcaseMessage 0x100 32 1
    Send-ShowcaseMessage 0x100 32 0x40000001 # held
    Send-ShowcaseMessage 0x101 32 (-1073741823)
    Assert-FoundationState 13 clipboard.paste $false
    Send-ShowcaseMessage 0x100 32 1
    Send-ShowcaseKey 27 # cancel Space
    Send-ShowcaseMessage 0x101 32 (-1073741823)
    Assert-FoundationState 13 clipboard.paste $false

    $bold = Get-FoundationPoint bold.primary
    $paste = Get-FoundationPoint paste.favorite
    $outside = -65538 # (-2,-2) in client coordinates
    foreach ($mode in 'neighbor','outside','mismatch','cancel','return') {
        Send-ShowcaseMessage 0x200 0 $bold
        Send-ShowcaseMessage 0x201 1 $bold
        Start-Sleep -Milliseconds 100
        switch ($mode) {
            'neighbor' { Send-ShowcaseMessage 0x202 0 $paste }
            'outside' { Send-ShowcaseMessage 0x202 0 $outside }
            'mismatch' { Send-ShowcaseMessage 0x205 0 $bold }
            'cancel' {
                Wait-FoundationState 'capture on primary down' {
                    [RibbonKitTestWindow]::HasCapture($hwnd)
                }
                Send-ShowcaseMessage 0x1F 0 0 # WM_CANCELMODE
                Wait-FoundationState 'native release before reentry' {
                    ![RibbonKitTestWindow]::HasCapture($hwnd)
                }
                Write-Output 'Native capture acquired and released before buttonless reentry'
                Send-ShowcaseMessage 0x200 0 $paste # reenter without a button
            }
            'return' {
                Send-ShowcaseMessage 0x200 1 $outside
                Send-ShowcaseMessage 0x200 1 $bold
            }
        }
        Send-ShowcaseMessage 0x202 0 $bold
        if ($mode -eq 'return') { Assert-FoundationState 14 bold.primary $true }
        else { Assert-FoundationState 13 clipboard.paste $false }
    }
    Write-Output 'Header navigation, columns, launcher, Escape, held Space and drag cancellation verified'
}

function Assert-ScrollPosition([int]$Strip, [int]$Body) {
    Wait-FoundationState "settled scroll position $Strip/$Body" {
        Invoke-FoundationControl inspect
        $report = (Find-FoundationNode fit).Current.Name
        $report -match "Pan $Strip/$Body\s+\u00b7"
    }
}

function Assert-RibbonScrollers {
    # Both rows overflow in Indonesian Touch RTL. Logical end is on the left.
    foreach ($row in 'strip', 'body') {
        $button = Find-FoundationNode "scroll/$row/end"
        $expected = if ($row -eq 'strip') { 'Gulir tab maju' } else { 'Gulir pita maju' }
        if ($button.Current.Name -cne $expected -or $button.Current.IsKeyboardFocusable -or
            $button.Current.ControlType -ne [Windows.Automation.ControlType]::Button) {
            throw "Wrong $row scroll button semantics"
        }
        $null = $button.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern)
    }
    Assert-ScrollPosition 0 0
    Invoke-FoundationControl 'scroll/strip/end'
    Assert-ScrollPosition 72 0
    Send-FoundationClick 'scroll/body/end'
    Assert-ScrollPosition 72 72
    foreach ($row in 'strip', 'body') {
        $start = (Find-FoundationNode "scroll/$row/start").Current.BoundingRectangle
        $end = (Find-FoundationNode "scroll/$row/end").Current.BoundingRectangle
        if ($start.Left -le $end.Right) { throw "Incorrect RTL $row buttons" }
        $items = if ($row -eq 'strip') { 'tab.home','tab.view','tab.insert' }
                 else { 'bold.primary','bold.favorite','paste.favorite','clipboard.copy' }
        foreach ($id in $items) {
            $rect = (Find-FoundationNode $id).Current.BoundingRectangle
            if ($rect.Width -gt 0 -and ($rect.Left -lt $end.Right - 1 -or $rect.Right -gt $start.Left + 1)) {
                throw "$id extends into an overlay"
            }
        }
    }
    Invoke-FoundationControl 'scroll/body/start'
    Assert-ScrollPosition 72 0
    Invoke-FoundationControl 'scroll/strip/start'
    Assert-ScrollPosition 0 0
    Invoke-FoundationControl reduce-motion
    Invoke-FoundationControl 'scroll/body/end'
    Assert-ScrollPosition 0 72
    Invoke-FoundationControl 'scroll/body/start'
    Assert-ScrollPosition 0 0
    Invoke-FoundationControl reduce-motion
    $homeTab = Find-FoundationNode tab.home
    $homeTab.SetFocus()
    Start-Sleep -Milliseconds 150
    $focused = $homeTab.Current.HasKeyboardFocus
    foreach ($id in 'tab.help','editing.select','tab.home','bold.primary') {
        $node = Find-FoundationNode $id
        $node.GetCurrentPattern([Windows.Automation.ScrollItemPattern]::Pattern).ScrollIntoView()
        Wait-FoundationState "ScrollIntoView $id" { $node.Current.BoundingRectangle.Width -gt 0 }
        if ($focused -and !$homeTab.Current.HasKeyboardFocus) { throw "$id stole focus on reveal" }
    }
    Assert-RibbonSelection tab.home
    Assert-FoundationState 17 clipboard.copy $true
    Write-Output 'Both RTL scrollers, independent steps, clipped targets and ScrollItem reveal verified'
}

function Assert-InlineRibbon {
    # The fixed sequence ends in Indonesian, Compact LTR, with Home selected.
    Invoke-FoundationControl adaptive
    Invoke-FoundationControl inline-only
    Assert-RibbonSelection tab.home
    Assert-FoundationState 14 bold.primary $true
    if ((Find-FoundationNode editing.advanced).Current.IsEnabled -or
        (Find-FoundationNode editing.advanced).Current.Name -ne 'Cari lanjutan') {
        throw 'Missing disabled fallback label'
    }
    $copyId = [Windows.Automation.PropertyCondition]::new(
        [Windows.Automation.AutomationElement]::AutomationIdProperty, 'rk/foundation/placement/clipboard.copy')
    $copy = Find-FoundationNode clipboard.copy
    $runtime = $copy.GetRuntimeId() -join '.'
    foreach ($stage in 'Full', 'Step', 'Minimum', 'Overflow', 'Auto') {
        Invoke-FoundationControl width
        Invoke-FoundationControl inspect
        $fit = (Find-FoundationNode fit).Current.Name
        Write-Output "Inline $stage $fit"
        if ($fit -notmatch '^(\d+)/(\d+) px.*(F[FIS][FIS]F)') { throw "Missing inline fit at $stage" }
        $viewport = [int]$Matches[1]
        $extent = [int]$Matches[2]
        $tiers = $Matches[3]
        if ($stage -eq 'Full' -and $tiers -ne 'FFFF') { throw "Full width did not fit at $viewport" }
        if ($stage -eq 'Step' -and $tiers -ne 'FFIF') { throw 'Clipboard did not take the first step' }
        if ($stage -in 'Minimum','Overflow' -and $tiers[2] -ne 'S') { throw 'Expected Smallest Clipboard' }
        if (($stage -eq 'Overflow') -ne ($extent -gt $viewport + 1)) { throw 'Incorrect residual extent' }
        if ($window.FindAll([Windows.Automation.TreeScope]::Descendants, $copyId).Count -ne 1 -or
            ((Find-FoundationNode clipboard.copy).GetRuntimeId() -join '.') -ne $runtime -or
            $copy.Current.Name -ne 'Salin') { throw 'Copy provider changed across an inline transition' }
        $paint = (Find-FoundationNode clipboard.paint).Current.BoundingRectangle
        $cut = (Find-FoundationNode clipboard.cut).Current.BoundingRectangle
        if ($stage -eq 'Full' -and $cut.Left -le $paint.Left) { throw 'Expected separate Large columns' }
        if ($stage -in 'Step','Minimum' -and ($cut.Top -le $paint.Top -or $paint.Height -le 0)) {
            throw "Expected a live Clipboard stack at $stage"
        }
        if ($stage -eq 'Minimum') {
            Send-FoundationClick clipboard.paint
            Assert-FoundationState 15 clipboard.paint $true
            Send-ShowcaseKey 40 # Down in the newly stacked column
            Send-ShowcaseKey 13
            Assert-FoundationState 16 clipboard.cut $true
            Invoke-FoundationControl clipboard.copy
            Assert-FoundationState 17 clipboard.copy $true
        }
    }
    Invoke-FoundationControl direction
    Invoke-FoundationControl density
    $full = (Find-FoundationNode editing.select).Current.BoundingRectangle
    Invoke-FoundationControl narrow
    Assert-RibbonScrollers
    Wait-FoundationState 'RTL clipping before focus' {
        (Find-FoundationNode clipboard.copy).Current.BoundingRectangle.Width -le 0
    }
    (Find-FoundationNode clipboard.copy).SetFocus()
    Wait-FoundationState 'adaptive RTL focus reveals entire Touch target' {
        $target = (Find-FoundationNode clipboard.copy).Current.BoundingRectangle
        $root = (Find-FoundationNode root).Current.BoundingRectangle
        $target.Width -gt 0 -and [Math]::Abs($target.Width - $target.Height) -le 1 -and
            $target.Left -gt $root.Left -and $target.Right -lt $root.Right
    }
    Send-ShowcaseKey 13
    Assert-FoundationState 18 clipboard.copy $true
    (Find-FoundationNode editing.select).SetFocus()
    Wait-FoundationState 'adaptive RTL reveal reaches Editing and clips Bold' {
        $bounds = (Find-FoundationNode editing.select).Current.BoundingRectangle
        $full.Width -gt 0 -and [Math]::Abs($bounds.Width - $full.Width) -le 1 -and
            (Find-FoundationNode bold.primary).Current.BoundingRectangle.Width -le 0
    }
    foreach ($setting in 'narrow','density','direction','adaptive') { Invoke-FoundationControl $setting }
    Assert-FoundationState 18 clipboard.copy $true
    Assert-RibbonSelection tab.home
    Write-Output 'Inline widths, provider identity, pointer, keyboard, RTL reveal and fixed restoration verified'
}

function Assert-GroupSurface([string]$Group, [string]$Child, [bool]$Open, [switch]$Rtl) {
    $id = "group.$Group"
    $childId = [Windows.Automation.PropertyCondition]::new(
        [Windows.Automation.AutomationElement]::AutomationIdProperty, "rk/foundation/placement/$Child")
    $groupId = [Windows.Automation.PropertyCondition]::new(
        [Windows.Automation.AutomationElement]::AutomationIdProperty, "rk/foundation/flyout/$id")
    $scope = [Windows.Automation.TreeScope]::Descendants
    Wait-FoundationState "$Group open=$Open RTL=$Rtl, one owner per occurrence" {
        $button = Find-FoundationNode "group-opener/$id"
        $toggle = $button.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern)
        $expand = $button.GetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern)
        if (($toggle.Current.ToggleState.ToString() -eq 'On') -ne $Open -or
            ($expand.Current.ExpandCollapseState.ToString() -eq 'Expanded') -ne $Open -or
            !$button.Current.Name -or $button.Current.Name -ne (Find-FoundationNode $id).Current.Name -or
            $window.FindAll($scope, $childId).Count -ne [int]$Open -or
            $window.FindAll($scope, $groupId).Count -ne [int]$Open) {
            throw "$($button.Current.Name) toggle=$($toggle.Current.ToggleState) expansion=$($expand.Current.ExpandCollapseState) panels=$($window.FindAll($scope, $groupId).Count) children=$($window.FindAll($scope, $childId).Count) foreground=$([RibbonKitTestWindow]::GetForegroundWindow() -eq $hwnd)"
        }
        if (!$Open) { return $true }
        $panel = Find-FoundationNode "flyout/$id"
        $anchor = $button.Current.BoundingRectangle
        $bounds = $panel.Current.BoundingRectangle
        $delta = if ($Rtl) { $bounds.Right - $anchor.Right } else { $bounds.Left - $anchor.Left }
        $childBounds = (Find-FoundationNode $Child).Current.BoundingRectangle
        if ([Math]::Abs($delta) -gt 1 -or [Math]::Abs($bounds.Top - $anchor.Bottom) -gt 1 -or !$bounds.Contains($childBounds)) {
            throw "Anchor $anchor, panel $bounds, item $childBounds"
        }
        $panel.Current.Name -eq $button.Current.Name -and $panel.FindAll($scope, $childId).Count -eq 1 -and
            $button.Current.IsEnabled
    }
}

function Assert-Flyouts([int]$Base, [bool]$Checked) {
    Invoke-FoundationControl adaptive
    foreach ($step in 1..3) { Invoke-FoundationControl width }
    Assert-GroupSurface font bold.primary $false
    Assert-GroupSurface clipboard clipboard.copy $false
    $font = 'group-opener/group.font'
    $clipboard = 'group-opener/group.clipboard'
    Send-FoundationClick $font
    Assert-GroupSurface font bold.primary $true
    Send-FoundationClick bold.primary
    Assert-FoundationState ($Base+1) bold.primary (!$Checked)
    Invoke-FoundationControl bold.primary
    Assert-FoundationState ($Base+2) bold.primary $Checked
    Assert-GroupSurface font bold.primary $true
    Send-ShowcaseKey 27
    Assert-GroupSurface font bold.primary $false
    Send-ShowcaseKey 38 # Escape returned to opener, Up enters at the launcher
    Assert-GroupSurface font font.launcher $true
    Send-FoundationClick $font
    Assert-GroupSurface font bold.primary $false
    $button = Find-FoundationNode $clipboard
    $expand = $button.GetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern)
    $expand.Expand()
    Assert-GroupSurface clipboard clipboard.copy $true
    $expand.Collapse()
    Assert-GroupSurface clipboard clipboard.copy $false
    $button.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern).Toggle()
    Assert-GroupSurface clipboard clipboard.launcher $true
    $stale = (Find-FoundationNode clipboard.copy).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern)
    Invoke-FoundationControl clipboard.launcher
    $extraClicks++
    Assert-GroupSurface clipboard clipboard.launcher $false
    try { $stale.Invoke() } catch { Write-Output 'Retired Copy provider rejected' }
    Wait-FoundationState 'event-only launcher and no stale activation' {
        (Find-FoundationNode result).Current.Name -eq "$($Base+2) executions, last activation clipboard.launcher, checked $Checked, clicks $($Base+2+$extraClicks)"
    }
    (Find-FoundationNode $clipboard).SetFocus()
    Start-Sleep -Milliseconds 150
    Send-ShowcaseKey 32 # Space opens the focused opener
    Assert-GroupSurface clipboard clipboard.copy $true
    try { $stale.Invoke() } catch { Write-Output 'Previous opening provider rejected after reopening' }
    (Find-FoundationNode clipboard.copy).GetCurrentPattern([Windows.Automation.ScrollItemPattern]::Pattern).ScrollIntoView()
    Assert-GroupSurface clipboard clipboard.copy $true
    Send-FoundationClick clipboard.copy
    Assert-GroupSurface clipboard clipboard.copy $false
    Send-FoundationClick $clipboard
    Assert-GroupSurface clipboard clipboard.copy $true
    Send-FoundationClick direction
    Assert-GroupSurface clipboard clipboard.copy $false
    if ((Find-FoundationNode $font).Current.BoundingRectangle.Left -lt (Find-FoundationNode $clipboard).Current.BoundingRectangle.Left) {
        throw 'First outside click did not switch to RTL'
    }
    Send-FoundationClick $clipboard
    Assert-GroupSurface clipboard clipboard.copy $true -Rtl
    Write-Output 'RTL opener and panel bounds verified'
    # Host settings use GPUI's pointer fallback for UIA Click. This is an
    # outside press too. Reopen on the newly measured Touch target.
    Send-FoundationClick density
    Assert-GroupSurface clipboard clipboard.copy $false
    Send-FoundationClick $clipboard
    Assert-GroupSurface clipboard clipboard.copy $true -Rtl
    if ((Find-FoundationNode clipboard.paint).Current.BoundingRectangle.Left -le (Find-FoundationNode clipboard.copy).Current.BoundingRectangle.Left) {
        throw 'Touch flyout did not mirror the command columns'
    }
    Send-ShowcaseKey 27
    Assert-GroupSurface clipboard clipboard.copy $false
    Invoke-FoundationControl lock-clipboard
    if ((Find-FoundationNode $clipboard).Current.IsEnabled) { throw 'Disabled group still enabled' }
    Invoke-FoundationControl lock-clipboard
    Invoke-FoundationControl density
    Invoke-FoundationControl direction
    Invoke-FoundationControl adaptive
    Assert-FoundationState ($Base+3) clipboard.copy $Checked
    Write-Output 'Collapsed groups, focus return, Toggle, ExpandCollapse, outside press and four clicks verified'
}

function Assert-Minimized([int]$Base, [bool]$Checked, [int]$extraClicks) {
    Invoke-FoundationControl adaptive
    foreach ($step in 1..3) { Invoke-FoundationControl width }
    $scope = [Windows.Automation.TreeScope]::Descendants
    $panel = [Windows.Automation.PropertyCondition]::new(
        [Windows.Automation.AutomationElement]::AutomationIdProperty, 'rk/foundation/panel/tab.home')
    $full = (Find-FoundationNode root).Current.BoundingRectangle.Height
    $restore = if ($boldName -eq 'Bold') { 'Restore ribbon' } else { 'Pulihkan pita' }
    $minimize = if ($boldName -eq 'Bold') { 'Minimize ribbon' } else { 'Minimalkan pita' }
    function Send-HeaderDoubleClick {
        # GPUI counts primary downs using Windows' spatial and time thresholds.
        $xy = Get-FoundationPoint tab.home
        Send-ShowcaseMessage 0x200 0 $xy
        Start-Sleep -Milliseconds 80
        foreach ($click in 1..2) {
            Send-ShowcaseMessage 0x201 1 $xy
            Start-Sleep -Milliseconds 50
            Send-ShowcaseMessage 0x202 0 $xy
            Start-Sleep -Milliseconds 80
        }
    }
    function Assert-Dock([bool]$Mini, [bool]$Open) {
        Wait-FoundationState "minimized=$Mini temporary=$Open" {
            $button = Find-FoundationNode minimize
            $toggle = $button.GetCurrentPattern([Windows.Automation.TogglePattern]::Pattern)
            $name = if ($Mini) { $restore } else { $minimize }
            $dock = (Find-FoundationNode root).Current.BoundingRectangle
            if ($button.Current.Name -ne $name -or !$button.Current.IsEnabled -or
                ($toggle.Current.ToggleState.ToString() -eq 'On') -ne $Mini -or
                ($dock.Height -lt $full) -ne $Mini -or
                $window.FindAll($scope, $panel).Count -ne [int](!$Mini -or $Open)) {
                throw "$($button.Current.Name) state=$($toggle.Current.ToggleState) dock=$dock full=$full panels=$($window.FindAll($scope, $panel).Count)"
            }
            if (!$Mini) { return $true }
            $expand = (Find-FoundationNode tab.home).GetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern)
            if (($expand.Current.ExpandCollapseState.ToString() -eq 'Expanded') -ne $Open) { return $false }
            !$Open -or [Math]::Abs((Find-FoundationNode panel.home).Current.BoundingRectangle.Top - $dock.Bottom) -le 1
        }
        Assert-RibbonSelection tab.home
    }
    Assert-Dock $false $false
    Invoke-FoundationControl minimize
    Assert-Dock $true $false
    Invoke-FoundationControl tab.view
    Assert-RibbonSelection tab.view
    Invoke-FoundationControl tab.home
    Assert-Dock $true $false
    Send-FoundationClick tab.home
    Assert-Dock $true $true
    $stale = (Find-FoundationNode editing.find).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern)
    Send-FoundationClick group-opener/group.font
    Assert-GroupSurface font bold.primary $true
    Send-FoundationClick bold.primary
    Assert-FoundationState ($Base+1) bold.primary (!$Checked)
    Invoke-FoundationControl bold.primary
    Assert-FoundationState ($Base+2) bold.primary $Checked
    Send-ShowcaseKey 27
    Assert-GroupSurface font bold.primary $false
    Assert-Dock $true $true
    Send-ShowcaseKey 27
    Assert-Dock $true $false
    Send-ShowcaseKey 40 # Down on the returned header, then Enter on the opener
    Assert-Dock $true $true
    try { $stale.Invoke() } catch { Write-Output 'Previous temporary provider rejected after reopening' }
    Send-ShowcaseKey 13
    Assert-GroupSurface font bold.primary $true
    Send-FoundationClick group-opener/group.clipboard
    Assert-GroupSurface clipboard clipboard.launcher $true
    Invoke-FoundationControl clipboard.launcher
    $extraClicks++
    Assert-Dock $true $false
    Wait-FoundationState 'launcher dismissed both surfaces without execution' {
        (Find-FoundationNode result).Current.Name -eq "$($Base+2) executions, last activation clipboard.launcher, checked $Checked, clicks $($Base+2+$extraClicks)"
    }
    (Find-FoundationNode tab.home).GetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern).Expand()
    Assert-Dock $true $true
    (Find-FoundationNode tab.home).GetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern).Collapse()
    Assert-Dock $true $false
    Send-ShowcaseKey 32
    Send-FoundationClick group-opener/group.clipboard
    Assert-GroupSurface clipboard clipboard.copy $true
    Send-FoundationClick clipboard.copy
    Assert-Dock $true $false
    Send-FoundationClick tab.home
    Send-FoundationClick group-opener/group.font
    Send-FoundationClick direction
    Assert-Dock $true $false
    if ((Find-FoundationNode minimize).Current.BoundingRectangle.Left -ge (Find-FoundationNode tab.home).Current.BoundingRectangle.Left) {
        throw 'First outside click did not mirror the minimized strip'
    }
    Send-FoundationClick direction
    Send-FoundationClick minimize
    Assert-Dock $false $false
    Send-HeaderDoubleClick
    Assert-Dock $true $false
    Invoke-FoundationControl width # Overflow
    (Find-FoundationNode tab.home).GetCurrentPattern([Windows.Automation.ExpandCollapsePattern]::Pattern).Expand()
    Assert-Dock $true $true
    Send-FoundationClick 'scroll/body/end'
    Wait-FoundationState 'temporary body can scroll back' {
        (Find-FoundationNode 'scroll/body/start').Current.IsEnabled
    }
    Assert-Dock $true $true
    Invoke-FoundationControl 'scroll/body/start'
    Send-ShowcaseKey 27
    Assert-Dock $true $false
    Send-HeaderDoubleClick
    Assert-Dock $false $false
    Invoke-FoundationControl adaptive
    Assert-FoundationState ($Base+3) clipboard.copy $Checked
    Write-Output 'Minimize Toggle, double-click, SelectionItem, ExpandCollapse, scrolling, nested dismissal and four clicks verified'
}

# Sample actual UIA coordinates while the frame clock runs. A separate
# process keeps polling overhead out of the interaction and timing probes.
function Assert-FoundationMotion {
    $extraClicks = 0
    $boldName = 'Bold'
    Invoke-FoundationControl Foundations
    Invoke-FoundationControl adaptive
    # Auto keeps the same strip bounds across tab changes.
    $selection = [Windows.Automation.SelectionItemPattern]::Pattern
    $expansion = [Windows.Automation.ExpandCollapsePattern]::Pattern
    function Get-LauncherTops([scriptblock]$Enter) {
        $tops = [Collections.Generic.List[double]]::new()
        & $Enter
        $timer = [Diagnostics.Stopwatch]::StartNew()
        do {
            try {
                $box = (Find-FoundationNode font.launcher).Current.BoundingRectangle
                if ($box.Height -gt 0) { $tops.Add($box.Top) }
            } catch { } # old tab has already retired
            Start-Sleep -Milliseconds 5
        } while ($timer.ElapsedMilliseconds -lt 320)
        if (!$tops.Count) { throw 'No launcher samples' }
        $tops.ToArray()
    }
    function Assert-Travel([string]$Name, [double[]]$Tops, [bool]$Animated) {
        $distance = $Tops[-1] - ($Tops | Measure-Object -Minimum).Minimum
        Write-Output "$Name travel = $distance device pixels, samples = $($Tops.Count)"
        if (($distance -gt 1) -ne $Animated) { throw "Unexpected $Name motion, tops $Tops" }
        for ($i = 1; $i -lt $Tops.Count; $i++) {
            if ($Tops[$i] -lt $Tops[$i-1] - 1) { throw "Reversed $Name bounds, tops $Tops" }
        }
    }
    Invoke-FoundationControl tab.view
    $homeTab = (Find-FoundationNode tab.home).GetCurrentPattern($selection)
    $body = Get-LauncherTops { $homeTab.Select() }
    Assert-Travel 'Tab entry' $body $true
    Assert-RibbonSelection tab.home
    # Interrupt View before its marker reaches the destination.
    (Find-FoundationNode tab.view).GetCurrentPattern($selection).Select()
    Start-Sleep -Milliseconds 45
    $homeTab.Select()
    Assert-RibbonSelection tab.home
    Invoke-FoundationControl minimize
    $popup = (Find-FoundationNode tab.home).GetCurrentPattern($expansion)
    $dock = (Find-FoundationNode root).Current.BoundingRectangle
    $tops = Get-LauncherTops { $popup.Expand() }
    Assert-Travel 'Temporary body' $tops $true
    $stale = (Find-FoundationNode font.launcher).GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern)
    $popup.Collapse()
    $timer = [Diagnostics.Stopwatch]::StartNew()
    while ($popup.Current.ExpandCollapseState.ToString() -ne 'Collapsed') {
        if ($timer.ElapsedMilliseconds -gt 1000) { throw 'Collapse did not retire input' }
        Start-Sleep -Milliseconds 5
    }
    $id = [Windows.Automation.PropertyCondition]::new(
        [Windows.Automation.AutomationElement]::AutomationIdProperty, 'rk/foundation/panel/tab.home')
    if ($window.FindFirst([Windows.Automation.TreeScope]::Descendants, $id)) { throw 'Live panel during close' }
    Start-Sleep -Milliseconds 40
    if ($timer.ElapsedMilliseconds -ge 180) { throw 'Missed the reversal window' }
    $reversed = Get-LauncherTops { $popup.Expand() }
    Assert-Travel 'Reopened body' $reversed $true
    if ($reversed[-1] -ne $tops[-1] -or (Find-FoundationNode root).Current.BoundingRectangle -ne $dock) {
        throw 'Interrupted popup changed the dock or final command bounds'
    }
    try { $stale.Invoke() } catch { Write-Output 'Closing launcher provider rejected' }
    Assert-FoundationState 0 None $false
    Send-ShowcaseKey 27
    Invoke-FoundationControl reduce-motion
    $instant = Get-LauncherTops { $popup.Expand() }
    Assert-Travel 'Reduced temporary body' $instant $false
    if ($instant[-1] -ne $tops[-1]) { throw 'Reduced and animated popup endpoints differ' }
    Invoke-FoundationControl minimize
    Invoke-FoundationControl tab.view
    $instant = Get-LauncherTops { $homeTab.Select() }
    Assert-Travel 'Reduced tab entry' $instant $false
    if ($instant[-1] -ne $body[-1]) { throw 'Reduced and animated entry endpoints differ' }
    # Width Full is recalculated from each tab. The strip moves with its
    # parent, so both tracks must snap even with motion enabled.
    Invoke-FoundationControl reduce-motion
    Invoke-FoundationControl width
    Invoke-FoundationControl tab.view
    $reflow = Get-LauncherTops { $homeTab.Select() }
    Assert-Travel 'Reflow on tab change' $reflow $false
    Assert-FoundationState 0 None $false
}

function Test-FoundationInput {
    Invoke-FoundationControl Foundations
    $extraClicks = 0
    $boldName = 'Bold'
    Assert-FoundationState 0 None $false
    Assert-RibbonControls
    Send-FoundationClick bold.primary
    Assert-FoundationState 1 bold.primary $true
    (Find-FoundationNode bold.primary).SetFocus()
    Start-Sleep -Milliseconds 200
    Send-ShowcaseKey 13 # Enter
    Assert-FoundationState 2 bold.primary $false
    Send-ShowcaseKey 32 # Space
    Assert-FoundationState 3 bold.primary $true
    Invoke-FoundationControl bold.favorite
    Assert-FoundationState 4 bold.favorite $false
    Invoke-FoundationControl language
    $boldName = 'Tebal'
    Assert-FoundationState 4 bold.favorite $false

    Invoke-FoundationControl disable
    Assert-FoundationState 4 bold.favorite $false $false
    Send-FoundationClick bold.primary
    Assert-FoundationState 4 bold.favorite $false $false
    Invoke-FoundationControl check
    Assert-FoundationState 4 bold.favorite $true $false
    # Tab from View skips disabled primary Bold and lands on the launcher.
    (Find-FoundationNode tab.view).SetFocus()
    Start-Sleep -Milliseconds 200
    Assert-RibbonSelection tab.home
    Send-ShowcaseKey 9
    Send-ShowcaseKey 13
    Assert-FoundationState 5 font.launcher $true $false
    Invoke-FoundationControl disable
    Invoke-FoundationControl paste.favorite
    Assert-FoundationState 6 paste.favorite $true
    Invoke-FoundationControl visibility
    Wait-FoundationState 'View selection' {
        (Find-FoundationNode tab.view).GetCurrentPattern([Windows.Automation.SelectionItemPattern]::Pattern).Current.IsSelected
    }
    Invoke-FoundationControl visibility
    Invoke-FoundationControl tab.home
    Assert-FoundationState 6 paste.favorite $true
    foreach ($id in 'direction', 'density', 'title', 'accent') { Invoke-FoundationControl $id }
    Assert-FoundationState 6 paste.favorite $true
    (Find-FoundationNode paste.favorite).SetFocus()
    Start-Sleep -Milliseconds 200
    # Sample the HWND separately. AccessKit can still report a focused
    # descendant while the window is transitioning to the background.
    try {
        Wait-FoundationState 'keyboard focus on Paste while foreground' {
            (Find-FoundationNode paste.favorite).Current.HasKeyboardFocus -or
                [RibbonKitTestWindow]::GetForegroundWindow() -ne $hwnd
        }
    } catch {
        $focused = [Windows.Automation.PropertyCondition]::new(
            [Windows.Automation.AutomationElement]::HasKeyboardFocusProperty, $true)
        $node = $window.FindFirst([Windows.Automation.TreeScope]::Descendants, $focused)
        $id = if ($node) { $node.Current.AutomationId } else { '<none>' }
        throw "$($_.Exception.Message) Focused showcase descendant: $id"
    }
    if ([RibbonKitTestWindow]::GetForegroundWindow() -eq $hwnd -and
        (Find-FoundationNode paste.favorite).Current.HasKeyboardFocus) {
        Write-Output 'Foreground UIA keyboard focus verified'
    } else {
        Write-Output 'Background or transitioning window, checking focus by key delivery only'
    }
    # A later UIA pattern call can focus its own target. Check SetFocus first.
    Send-ShowcaseKey 13
    Assert-FoundationState 7 paste.favorite $true
    Invoke-FoundationControl bold.favorite
    Assert-FoundationState 8 bold.favorite $false
    Invoke-FoundationControl tab.view
    Assert-RibbonSelection tab.view
    Invoke-FoundationControl view.launcher
    $extraClicks++
    Wait-FoundationState 'event-only launcher click with no execution' {
        (Find-FoundationNode result).Current.Name -eq '8 executions, last activation view.launcher, checked False, clicks 9'
    }
    Invoke-FoundationControl tab.home
    Assert-RibbonSelection tab.home
    Assert-FoundationState 8 view.launcher $false
    Assert-RibbonViewport
    Assert-RibbonInput
    Invoke-FoundationControl Scrolling
    Wait-FoundationState 'ribbon removed on page exit' {
        $rootId = [Windows.Automation.PropertyCondition]::new(
            [Windows.Automation.AutomationElement]::AutomationIdProperty, 'rk/foundation/root')
        $null -eq $window.FindFirst([Windows.Automation.TreeScope]::Descendants, $rootId)
    }
    Invoke-FoundationControl Foundations
    Assert-FoundationState 14 bold.primary $true
    Assert-RibbonSelection tab.home
    Write-Output 'Page switch retained the ribbon session and activation log'
    Assert-InlineRibbon
    Assert-Flyouts 18 $true
    Assert-Minimized 21 $true 2
}

$exe = Join-Path (Split-Path -Parent $PSScriptRoot) "target\$Profile\ribbonkit-showcase.exe"
Write-Output "$Profile SHA-256 $((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash)"
$info = [Diagnostics.ProcessStartInfo]::new($exe)
if ($Native) { $info.Arguments = '--native' }
if ($PopupProof) {
    $info.Arguments = '--popup-proof'
    $info.EnvironmentVariables['RIBBONKIT_TRACE_IDLE'] = '1'
}
$info.UseShellExecute = $false
$info.RedirectStandardOutput = $true
$info.CreateNoWindow = $true
$app = [Diagnostics.Process]::Start($info)
$output = $app.StandardOutput.ReadToEndAsync()
$oldDpi = [RibbonKitTestWindow]::SetThreadDpiAwarenessContext(-4)
try {
    Wait-FoundationState 'showcase window' {
        $app.Refresh()
        $app.MainWindowHandle -ne 0
    }
    $hwnd = $app.MainWindowHandle
    if ($Foreground) {
        # One request for this process's window only. Windows may deny it.
        # The assertions below still check the actual foreground HWND.
        if ([RibbonKitTestWindow]::GetForegroundWindow() -ne $hwnd) {
            [void][RibbonKitTestWindow]::SetForegroundWindow($hwnd)
            Start-Sleep -Milliseconds 250
        }
        Write-Output "Showcase initially foreground: $([RibbonKitTestWindow]::GetForegroundWindow() -eq $hwnd)"
    }
    if ($Accessibility) {
        # Enter the running showcase through the keyboard before
        # making our first UIA call. No activation via an automation pattern.
        Start-Sleep -Milliseconds 800
        foreach ($step in 1..5) { Send-ShowcaseKey 9 }
        Send-ShowcaseKey 13
        Start-Sleep -Milliseconds 700
    }
    Wait-FoundationState 'showcase automation provider' {
        $window = [Windows.Automation.AutomationElement]::FromHandle($hwnd)
        if ($PopupProof) { $null -ne (Find-FoundationNode proof.outside) }
        elseif ($Accessibility) { $null -ne (Find-FoundationNode root) }
        else { $null -ne (Find-FoundationNode Foundations) }
    }
    $window = [Windows.Automation.AutomationElement]::FromHandle($hwnd)
    if ($PopupProof) { & (Join-Path $PSScriptRoot 'PopupProof.ps1') }
    elseif ($Accessibility) { & (Join-Path $PSScriptRoot 'FoundationAccessibility.ps1') }
    elseif ($Options) { & (Join-Path $PSScriptRoot 'FoundationOptions.ps1') }
    elseif ($Splits) { & (Join-Path $PSScriptRoot 'FoundationSplits.ps1') }
    elseif ($Menus) { & (Join-Path $PSScriptRoot 'FoundationMenus.ps1') }
    elseif ($Branches) { & (Join-Path $PSScriptRoot 'FoundationBranches.ps1') }
    elseif ($Motion) { Assert-FoundationMotion }
    elseif ($Minimized) {
        Invoke-FoundationControl Foundations
        $boldName = 'Bold'
        Assert-Minimized 0 $false 0
    }
    elseif ($Flyouts) {
        Invoke-FoundationControl Foundations
        $extraClicks = 0
        $boldName = 'Bold'
        Assert-Flyouts 0 $false
    }
    else { Test-FoundationInput }

    [void]$app.CloseMainWindow()
    if (!$app.WaitForExit(5000) -or $app.ExitCode -ne 0) { throw 'Showcase failed to close normally' }
    $lines = $output.Result -split '\r?\n'
    $lines
    if ($PopupProof) {
        $trace = @($lines | Where-Object { $_ -like 'proof_ms=*' })
        $focus = ($trace | ForEach-Object { ($_ -split ' ')[1].Substring(6) }) -join ' '
        if ($focus -notmatch 'run( run)* more( more)* arrow( arrow)* group( group)* tab') {
            throw "GPUI focus did not return through the openers. Observed $focus"
        }
        if ($trace -match 'motion=(?!\[0, 0\])') { throw 'Unexpected animation request in reduced motion' }
        $idle = $false
        for ($i = 1; $i -lt $trace.Count; $i++) {
            if ($trace[$i-1] -match '^proof_ms=(\d+) focus=run ') {
                $start = [int]$Matches[1]
                if ($trace[$i] -match '^proof_ms=(\d+) focus=more ' -and [int]$Matches[1] - $start -ge 1200) {
                    $idle = $true
                }
            }
        }
        if (!$idle) { throw 'No settled four-card interval observed' }
        Write-Output 'GPUI focus chain, settled renders and motion checks passed'
    }
    if ($ExpectedAdapter -and ($lines -notcontains "gpu_device=$ExpectedAdapter" -or
        $lines -notcontains 'gpu_software=false')) { throw "Expected hardware adapter $ExpectedAdapter" }
} finally {
    [void][RibbonKitTestWindow]::SetThreadDpiAwarenessContext($oldDpi)
    if (!$app.HasExited) {
        [void]$app.CloseMainWindow()
        if (!$app.WaitForExit(3000)) { $app.Kill() }
    }
    $app.Dispose()
}
