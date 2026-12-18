# Windows integration smoke test. All UIA queries and posted messages target the
# window launched here. The desktop pointer and system keyboard are left alone.
[CmdletBinding()]
param(
    [ValidateSet('debug','release')][string]$Profile = 'debug',
    [string]$ExpectedAdapter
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
}
'@
}

function Find-FoundationNode([string]$Id) {
    $property = [Windows.Automation.AutomationElement]::AutomationIdProperty
    $value = "foundation.$Id"
    if ($Id -eq 'Foundations') {
        $property = [Windows.Automation.AutomationElement]::NameProperty
        $value = $Id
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

function Send-FoundationClick([string]$Id) {
    $bounds = (Find-FoundationNode $Id).Current.BoundingRectangle
    $point = [RibbonKitTestWindow+Point]::new()
    $point.X = [int]($bounds.Left + $bounds.Width / 2)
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

$exe = Join-Path (Split-Path -Parent $PSScriptRoot) "target\$Profile\ribbonkit-showcase.exe"
$info = [Diagnostics.ProcessStartInfo]::new($exe)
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
    $window = [Windows.Automation.AutomationElement]::FromHandle($hwnd)
    Wait-FoundationState 'Foundations navigation' { $null -ne (Find-FoundationNode Foundations) }
    Invoke-FoundationControl Foundations
    $boldName = 'Bold'
    Assert-FoundationState 0 None $false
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
    Invoke-FoundationControl bold.favorite
    Assert-FoundationState 7 bold.favorite $false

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
