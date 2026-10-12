import CryptoKit
import Foundation
import OsmoRelayUploader
import UIKit

/// One file waiting for, or going through, an upload.
struct UploadItem: Identifiable, Equatable {
    enum Status: Equatable {
        case preparing
        case queued
        case sending
        case done(savedAs: String)
        case failed(String)
    }

    let id = UUID()
    var name: String
    var size: Int = 0
    var fileURL: URL?
    /// Stable across app restarts, so a re-picked clip resumes instead of restarting.
    var fingerprint: String = ""
    var ownsFile = false  // true for staged copies, deleted once sent
    var progress: Double = 0
    var status: Status = .preparing

    var isFinished: Bool {
        if case .done = status { return true }
        if case .failed = status { return true }
        return false
    }
}

/// Sends files one at a time with the resumable protocol. Each file is read
/// in chunks straight from disk, so multi-gigabyte clips never sit in memory.
@MainActor
final class UploadQueue: ObservableObject {
    @Published private(set) var items: [UploadItem] = []
    @Published private(set) var isRunning = false

    private var link: ConnectionLink?
    private var worker: Task<Void, Never>?
    private var background: UIBackgroundTaskIdentifier = .invalid

    var pendingCount: Int { items.filter { !$0.isFinished }.count }
    var sentCount: Int { items.filter { if case .done = $0.status { return true } else { return false } }.count }

    func configure(_ link: ConnectionLink?) {
        self.link = link
    }

    /// Placeholder row while a picked item is copied out of Photos.
    func addPreparing(name: String) -> UUID {
        let item = UploadItem(name: name)
        items.append(item)
        return item.id
    }

    func ready(_ id: UUID, file: URL, name: String, stableKey: String, ownsFile: Bool) {
        guard let index = items.firstIndex(where: { $0.id == id }) else { return }
        let size = (try? FileManager.default.attributesOfItem(atPath: file.path)[.size] as? Int) ?? 0
        items[index].name = name
        items[index].size = size
        items[index].fileURL = file
        items[index].ownsFile = ownsFile
        items[index].fingerprint = "\(name):\(size):\(Self.digest(stableKey))"
        items[index].status = .queued
        start()
    }

    func failPreparing(_ id: UUID, _ message: String) {
        guard let index = items.firstIndex(where: { $0.id == id }) else { return }
        items[index].status = .failed(message)
    }

    func retryFailed() {
        for index in items.indices {
            if case .failed = items[index].status, items[index].fileURL != nil {
                items[index].status = .queued
                items[index].progress = 0
            }
        }
        start()
    }

    func clearFinished() {
        items.removeAll { $0.isFinished }
    }

    func cancelAll() {
        worker?.cancel()
    }

    // MARK: - worker

    private func start() {
        guard worker == nil, let link else { return }
        isRunning = true
        UIApplication.shared.isIdleTimerDisabled = true  // a sleeping phone drops Wi-Fi
        background = UIApplication.shared.beginBackgroundTask(withName: "upload") { [weak self] in
            Task { @MainActor in self?.endBackground() }
        }
        let uploader = Uploader(config: ServerConfig(baseURL: link.baseURL, token: link.token),
                                session: ReceiverSession.make(for: link))
        worker = Task { [weak self] in
            while let self, !Task.isCancelled, let index = self.items.firstIndex(where: { $0.status == .queued }) {
                await self.send(at: index, with: uploader)
            }
            self?.finish()
        }
    }

    private func send(at index: Int, with uploader: Uploader) async {
        let item = items[index]
        guard let file = item.fileURL else { return }
        let id = item.id
        items[index].status = .sending
        do {
            let handle = try FileHandle(forReadingFrom: file)
            defer { try? handle.close() }
            let reader = ChunkReader(handle: handle)
            let record = try await uploader.upload(
                name: item.name,
                size: item.size,
                fingerprint: item.fingerprint,
                bytesAt: { range in try await reader.read(range) },
                progress: { fraction in
                    Task { @MainActor [weak self] in self?.setProgress(id, fraction) }
                }
            )
            update(id) {
                $0.progress = 1
                $0.status = .done(savedAs: record.name)
            }
            if item.ownsFile { try? FileManager.default.removeItem(at: file) }
        } catch is CancellationError {
            update(id) { $0.status = .failed("Stopped") }
        } catch {
            update(id) { $0.status = .failed(Self.describe(error)) }
        }
    }

    private func setProgress(_ id: UUID, _ fraction: Double) {
        update(id) { if $0.status == .sending { $0.progress = fraction } }
    }

    private func update(_ id: UUID, _ change: (inout UploadItem) -> Void) {
        guard let index = items.firstIndex(where: { $0.id == id }) else { return }
        change(&items[index])
    }

    private func finish() {
        worker = nil
        isRunning = false
        UIApplication.shared.isIdleTimerDisabled = false
        endBackground()
    }

    private func endBackground() {
        if background != .invalid {
            UIApplication.shared.endBackgroundTask(background)
            background = .invalid
        }
    }

    static func digest(_ key: String) -> String {
        SHA256.hash(data: Data(key.utf8)).prefix(8).map { String(format: "%02x", $0) }.joined()
    }

    static func describe(_ error: Error) -> String {
        switch error {
        case UploadError.http(let status, let message) where status == 401:
            return "The computer refused the link (\(message)). Scan its QR code again."
        case UploadError.http(let status, let message) where status == 413:
            return "Too large for the computer's limit (\(message))."
        case UploadError.http(_, let message):
            return message
        case UploadError.incomplete:
            return "The connection kept dropping. Tap Retry to resume."
        case let error as URLError where error.code == .cancelled:
            return "The computer's certificate did not match. Scan its QR code again."
        case let error as URLError:
            return "Can't reach the computer. Same Wi-Fi? (\(error.code.rawValue))"
        default:
            return error.localizedDescription
        }
    }
}

/// Serialises reads on one file handle; chunk requests can overlap retries.
actor ChunkReader {
    private let handle: FileHandle

    init(handle: FileHandle) {
        self.handle = handle
    }

    func read(_ range: Range<Int>) throws -> Data {
        try handle.seek(toOffset: UInt64(range.lowerBound))
        return try handle.read(upToCount: range.count) ?? Data()
    }
}

/// Where picked clips are copied while they wait to be sent.
enum Staging {
    static var directory: URL {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("outbox", isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir
    }

    static func newURL(for name: String) -> URL {
        directory.appendingPathComponent(UUID().uuidString, isDirectory: true)
            .appendingPathComponent(name)
    }

    /// Leftovers from a previous launch (the app was killed mid-queue).
    static func clear() {
        try? FileManager.default.removeItem(at: directory)
    }
}
