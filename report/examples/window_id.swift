import Foundation
import CoreGraphics
import AppKit
let args = CommandLine.arguments
if args.contains("--request") {
    let allowed = CGRequestScreenCaptureAccess()
    print("Screen recording permission granted: \(allowed)")
    exit(allowed ? 0 : 2)
}
func intArgument(_ key: String) -> Int? {
    guard let index = args.firstIndex(of: key), index + 1 < args.count else { return nil }
    return Int(args[index + 1])
}
let targetPID = intArgument("--pid")
let targetID = intArgument("--id")
let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
for window in windows {
    let owner = window[kCGWindowOwnerName as String] as? String ?? ""
    guard owner.lowercased().contains("ghostty"),
          let id = window[kCGWindowNumber as String] as? Int,
          let pid = window[kCGWindowOwnerPID as String] as? Int,
          window[kCGWindowLayer as String] as? Int == 0 else { continue }
    let matches = targetPID != nil ? pid == targetPID : id == targetID
    guard matches else { continue }
    if args.contains("--close") {
        guard let app = NSRunningApplication(processIdentifier: pid_t(pid)), app.terminate() else {
            fputs("Could not close the capture's Ghostty instance.\n", stderr)
            exit(2)
        }
        exit(0)
    }
    let data = try JSONSerialization.data(withJSONObject: [
        "id": id, "pid": pid,
        "name": window[kCGWindowName as String] ?? "",
        "bounds": window[kCGWindowBounds as String] ?? [:],
    ], options: [.sortedKeys])
    print(String(data: data, encoding: .utf8)!)
    exit(0)
}
fputs("Capture window not found; screen recording permission: \(CGPreflightScreenCaptureAccess()).\n", stderr)
exit(1)
