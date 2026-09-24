import Foundation

@objc(CollectorModule)
class CollectorModule: NSObject {
  private var collector: Process?
  private var stdout = Data()
  private let queue = DispatchQueue(label: "monitor.collector")

  @objc static func requiresMainQueueSetup() -> Bool { false }

  @objc func sample(
    _ resolve: @escaping RCTPromiseResolveBlock,
    reject: @escaping RCTPromiseRejectBlock
  ) {
    queue.async {
      let binary = self.collectorBinary()
      guard FileManager.default.isExecutableFile(atPath: binary) else {
        reject("collector_missing", "Rust collector is not built at \(binary)", nil)
        return
      }
      let process = Process()
      process.executableURL = URL(fileURLWithPath: binary)
      process.arguments = ["--snapshot"]
      let pipe = Pipe()
      process.standardOutput = pipe
      process.standardError = Pipe()
      do {
        try process.run()
        process.waitUntilExit()
        let data = pipe.fileHandleForReading.readDataToEndOfFile()
        guard process.terminationStatus == 0,
              let json = String(data: data, encoding: .utf8) else {
          reject("collector_failed", "Collector exited \(process.terminationStatus)", nil)
          return
        }
        resolve(json)
      } catch {
        reject("collector_failed", error.localizedDescription, error)
      }
    }
  }

  private func collectorBinary() -> String {
    if let override = ProcessInfo.processInfo.environment["MONITOR_COLLECTOR"] {
      return override
    }
    if let bundled = Bundle.main.path(forResource: "monitor-gpui", ofType: nil) {
      return bundled
    }
    let source = URL(fileURLWithPath: #filePath)
      .deletingLastPathComponent()
      .deletingLastPathComponent()
      .deletingLastPathComponent()
      .deletingLastPathComponent()
      .appendingPathComponent("target/debug/monitor-gpui")
    return source.path
  }
}
