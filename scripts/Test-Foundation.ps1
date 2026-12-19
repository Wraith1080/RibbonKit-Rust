# Windows integration smoke test. All UIA queries and posted messages target the
# window launched here. The desktop pointer and system keyboard are left alone.
[CmdletBinding()]
param(
    [ValidateSet('debug','release')][string]$Profile = 'debug',
    [string]$ExpectedAdapter,
    [switch]$M2Preview
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
if (-not ('RibbonKitTestWindow' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class RibbonKitTestWindow {
    [StructLayout(LayoutKind.Sequential)] public struct Point { public int X, Y; }
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hwnd, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool ScreenToClient(IntPtr hwnd, ref Point p);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
}
'@
}

function Find-FoundationNode([string]$Id) {
    $property = [Windows.Automation.AutomationElement]::AutomationIdProperty
    $value = "foundation.$Id"
    if ($Id -eq 'Foundations') {
        $property = [Windows.Automation.AutomationElement]::NameProperty
        $value = $Id
    } elseif ($M2Preview) {
        if ($Id -like 'tab.*') {
            $value = "rk/foundation/tab/$Id"
        } elseif ($Id -match '^(bold|paste|font|view|clipboard|editing)\.') {
            $value = "rk/foundation/placement/$Id"
        } elseif ($Id -in 'strip', 'root') {
            $value = "rk/foundation/$Id"
        } elseif ($Id -like 'group.*') {
            $value = "rk/foundation/group/$Id"
        }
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
    throw "Timed out waiting for $Description. $detail"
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

function Send-FoundationClick([string]$Id, [double]$HorizontalFraction = 0.5) {
    $bounds = (Find-FoundationNode $Id).Current.BoundingRectangle
    $point = [RibbonKitTestWindow+Point]::new()
    $point.X = [int]($bounds.Left + $bounds.Width * $HorizontalFraction)
    $point.Y = [int]($bounds.Top + $bounds.Height / 2)
    if (![RibbonKitTestWindow]::ScreenToClient($hwnd, [ref]$point)) { throw 'Cannot locate button' }
    $xy = $point.X + ($point.Y -shl 16)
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

function Assert-PreviewSelection([string]$Id) {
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

function Assert-PreviewControls {
    Assert-PreviewSelection tab.home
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
    Write-Output 'Preview names, selection container, Invoke and Toggle patterns verified'
}

function Assert-PreviewViewport {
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

$exe = Join-Path (Split-Path -Parent $PSScriptRoot) "target\$Profile\ribbonkit-showcase.exe"
$info = [Diagnostics.ProcessStartInfo]::new($exe)
if ($M2Preview) { $info.Arguments = '--m2-preview' }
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
    # A HWND may be available before its accessibility provider is connected.
    Wait-FoundationState 'Foundations navigation' {
        $window = [Windows.Automation.AutomationElement]::FromHandle($hwnd)
        $null -ne (Find-FoundationNode Foundations)
    }
    $window = [Windows.Automation.AutomationElement]::FromHandle($hwnd)
    Invoke-FoundationControl Foundations
    $boldName = 'Bold'
    Assert-FoundationState 0 None $false
    if ($M2Preview) { Assert-PreviewControls }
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
    if ($M2Preview) { Assert-PreviewSelection tab.home }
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
    if ($M2Preview) {
        (Find-FoundationNode paste.favorite).SetFocus()
        Start-Sleep -Milliseconds 200
        # The provider can only expose HasKeyboardFocus while its HWND is active.
        Wait-FoundationState 'keyboard focus on Paste while foreground' {
            (Find-FoundationNode paste.favorite).Current.HasKeyboardFocus -or
                [RibbonKitTestWindow]::GetForegroundWindow() -ne $hwnd
        }
        if ((Find-FoundationNode paste.favorite).Current.HasKeyboardFocus) {
            Write-Output 'Foreground UIA keyboard focus verified'
        } else {
            Write-Output 'Background window, checking focus by key delivery only'
        }
        # A later UIA pattern call can focus its own target. Check SetFocus first.
        Send-ShowcaseKey 13
        Assert-FoundationState 7 paste.favorite $true
    }
    Invoke-FoundationControl bold.favorite
    if ($M2Preview) {
        Assert-FoundationState 8 bold.favorite $false
        Invoke-FoundationControl tab.view
        Assert-PreviewSelection tab.view
        Invoke-FoundationControl view.launcher
        Wait-FoundationState 'event-only launcher click with no execution' {
            (Find-FoundationNode result).Current.Name -eq '8 executions, last activation view.launcher, checked False'
        }
        Invoke-FoundationControl tab.home
        Assert-PreviewSelection tab.home
        Assert-FoundationState 8 view.launcher $false
        Assert-PreviewViewport
    } else {
        Assert-FoundationState 7 bold.favorite $false
    }

    [void]$app.CloseMainWindow()
    if (!$app.WaitForExit(5000) -or $app.ExitCode -ne 0) { throw 'Showcase failed to close normally' }
    $lines = $output.Result -split '\r?\n'
    $lines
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
