// Test-only UIA client. Callbacks run outside the PowerShell runspace.
using System;
using System.Collections.Generic;
using System.Windows.Automation;

public sealed class FoundationEvents : IDisposable
{
    private readonly AutomationElement window;
    private readonly int process;
    private readonly List<string> received = new List<string>();

    public FoundationEvents(AutomationElement window)
    {
        this.window = window;
        process = window.Current.ProcessId;
        var cache = new CacheRequest();
        cache.Add(AutomationElement.ProcessIdProperty);
        cache.Add(AutomationElement.AutomationIdProperty);
        using (cache.Activate())
        {
            Automation.AddAutomationPropertyChangedEventHandler(window, TreeScope.Subtree, Changed,
                AutomationElement.NameProperty, AutomationElement.IsEnabledProperty,
                TogglePattern.ToggleStateProperty, SelectionItemPattern.IsSelectedProperty);
            Automation.AddAutomationEventHandler(SelectionItemPattern.ElementSelectedEvent,
                window, TreeScope.Subtree, Selected);
            Automation.AddStructureChangedEventHandler(window, TreeScope.Subtree, Structure);
            Automation.AddAutomationFocusChangedEventHandler(Focus);
        }
    }

    private void Record(object sender, string kind)
    {
        // UIA's focus subscription is global. Read only the cached process ID
        // before filtering, and never query a possibly removed live element.
        var node = ((AutomationElement)sender).Cached;
        if (node.ProcessId != process) return;
        var id = node.AutomationId;
        if (id == null || !id.StartsWith("rk/foundation/", StringComparison.Ordinal)) return;
        lock (received) received.Add(kind + " " + id);
    }

    private void Changed(object sender, AutomationPropertyChangedEventArgs args)
    {
        Record(sender, Automation.PropertyName(args.Property));
    }

    private void Selected(object sender, AutomationEventArgs args) { Record(sender, "Selected"); }
    private void Structure(object sender, StructureChangedEventArgs args) { Record(sender, "Structure"); }
    private void Focus(object sender, AutomationFocusChangedEventArgs args) { Record(sender, "Focus"); }

    public string[] Snapshot()
    {
        lock (received) return received.ToArray();
    }

    public void Dispose()
    {
        Automation.RemoveAutomationFocusChangedEventHandler(Focus);
        Automation.RemoveStructureChangedEventHandler(window, Structure);
        Automation.RemoveAutomationEventHandler(SelectionItemPattern.ElementSelectedEvent, window, Selected);
        Automation.RemoveAutomationPropertyChangedEventHandler(window, Changed);
    }
}
