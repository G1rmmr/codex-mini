import AppKit
import ApplicationServices
import Foundation

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data((message + "\n").utf8))
    exit(1)
}

guard CommandLine.arguments.count >= 3, let pid = Int32(CommandLine.arguments[2]) else {
    fail("Expected operation and installed app PID")
}
let action = CommandLine.arguments[1]
let app = AXUIElementCreateApplication(pid)
if action == "close" {
    guard AXIsProcessTrusted() else { fail("Runner has not granted Accessibility to the UI test process") }
    var windows: CFTypeRef?
    guard AXUIElementCopyAttributeValue(app, kAXWindowsAttribute as CFString, &windows) == .success,
          let window = (windows as? [AXUIElement])?.first else { fail("No accessible application window") }
    var button: CFTypeRef?
    guard AXUIElementCopyAttributeValue(window, kAXCloseButtonAttribute as CFString, &button) == .success,
          let button = button, CFGetTypeID(button) == AXUIElementGetTypeID(),
          AXUIElementPerformAction(button as! AXUIElement, kAXPressAction as CFString) == .success
    else { fail("Unable to press the native close button") }
} else {
    let rows = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
    for row in rows where (row[kCGWindowOwnerPID as String] as? Int32) == pid && (row[kCGWindowLayer as String] as? Int) == 0 {
        if let id = row[kCGWindowNumber as String] as? Int { print(id) }
    }
}
