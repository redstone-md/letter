// `metal` succeeds when there is a device to draw with and ends with 3 when there
// is none, `window <process>` when
// the process shows a window of a useful size.
import CoreGraphics
import Foundation
import Metal

let arguments = CommandLine.arguments.dropFirst()
switch arguments.first {
case "metal":
    guard let device = MTLCopyAllDevices().first ?? MTLCreateSystemDefaultDevice() else { exit(3) }
    print("Metal: \(device.name)")
case "window":
    let process = arguments.dropFirst().first.flatMap { Int($0) }
    let windows = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    let sizes = windows
        .filter { $0[kCGWindowOwnerPID as String] as? Int == process }
        .compactMap { $0[kCGWindowBounds as String] as? [String: Double] }
        .map { ($0["Width"] ?? 0, $0["Height"] ?? 0) }
    print("Windows: \(sizes)")
    exit(sizes.contains { $0.0 > 300 && $0.1 > 300 } ? 0 : 1)
default:
    exit(2)
}
