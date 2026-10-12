import Foundation
import XCTest
@testable import OsmoRelayUploader

/// In-memory stand-in for the Python server. Implements just enough of
/// mobile/PROTOCOL.md to prove the client speaks it correctly.
final class FakeRelay: URLProtocol, @unchecked Sendable {
    struct Upload {
        var name: String
        var size: Int
        var fingerprint: String
        var received: [[Int]] = []
        var bytes: [Int: UInt8] = [:]
    }

    static let lock = NSLock()
    static var uploads: [String: Upload] = [:]
    static var failNextChunks = 0
    static var chunkLog: [(offset: Int, count: Int)] = []

    static func reset() {
        lock.withLock {
            uploads = [:]
            failNextChunks = 0
            chunkLog = []
        }
    }

    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }

    override func startLoading() {
        guard let url = request.url else { return }
        let path = url.path
        let query = URLComponents(url: url, resolvingAgainstBaseURL: false)?
            .queryItems?.reduce(into: [:]) { $0[$1.name] = $1.value } ?? [:]

        // Auth gate, like the server.
        if request.value(forHTTPHeaderField: "Authorization") != "Bearer test-token" {
            return respond(status: 401, json: ["error": "missing or invalid token"])
        }

        // Fault injection for retry tests: fail the next N chunk pushes.
        var shouldFail = false
        Self.lock.withLock {
            if path.hasSuffix("/chunk"), Self.failNextChunks > 0 {
                Self.failNextChunks -= 1
                shouldFail = true
            }
        }
        if shouldFail {
            return respond(status: 500, json: ["error": "boom"])
        }

        if path == "/api/upload/init", request.httpMethod == "POST" {
            // URLSession may move the body to a stream; readBody covers both.
            let body = (try? JSONSerialization.jsonObject(with: readBody())) as? [String: Any] ?? [:]
            let name = body["name"] as? String ?? ""
            let size = body["size"] as? Int ?? 0
            let fingerprint = body["fingerprint"] as? String ?? ""
            var id = ""
            var resumed = false
            Self.lock.withLock {
                if let existing = Self.uploads.values.first(where: {
                    $0.fingerprint == fingerprint && !$0.fingerprint.isEmpty
                        && $0.name == name && $0.size == size
                }), let key = Self.uploads.first(where: { $0.value.fingerprint == existing.fingerprint })?.key {
                    id = key
                    resumed = true
                } else {
                    id = String(format: "%016x", UInt64.random(in: 1...UInt64.max))
                    Self.uploads[id] = Upload(name: name, size: size, fingerprint: fingerprint)
                }
            }
            let missing = gaps(of: id)
            return respond(status: 200, json: [
                "id": id, "chunk_size": 2048, "missing": missing, "resumed": resumed,
            ])
        }

        let parts = path.split(separator: "/").map(String.init)
        // /api/upload/<id> , /api/upload/<id>/chunk , /api/upload/<id>/finalize
        guard parts.count >= 3, parts[0] == "api", parts[1] == "upload" else {
            return respond(status: 404, json: ["error": "nope"])
        }
        let id = parts[2]

        if parts.count == 3, request.httpMethod == "GET" {
            guard let upload = get(id) else {
                return respond(status: 404, json: ["error": "unknown upload id"])
            }
            return respond(status: 200, json: [
                "id": id, "name": upload.name, "size": upload.size,
                "received_bytes": RangeMath.covered(upload.received),
                "missing": gaps(of: id), "age_seconds": 1.0,
            ])
        }

        if parts.count == 4, parts[3] == "chunk", request.httpMethod == "POST" {
            guard var upload = get(id) else {
                return respond(status: 404, json: ["error": "unknown upload id"])
            }
            let offset = Int(query["offset"] ?? "-1") ?? -1
            let body = readBody()
            guard !body.isEmpty, offset >= 0, offset + body.count <= upload.size else {
                return respond(status: offset < 0 ? 400 : 416, json: ["error": "bad chunk"])
            }
            Self.lock.withLock {
                Self.chunkLog.append((offset: offset, count: body.count))
                for (i, byte) in body.enumerated() { upload.bytes[offset + i] = byte }
                upload.received = RangeMath.merge(upload.received + [[offset, offset + body.count - 1]])
                Self.uploads[id] = upload
            }
            return respond(status: 200, json: [
                "id": id, "received_bytes": RangeMath.covered(upload.received),
                "size": upload.size, "missing": gaps(of: id),
            ])
        }

        if parts.count == 4, parts[3] == "finalize", request.httpMethod == "POST" {
            guard let upload = get(id) else {
                return respond(status: 404, json: ["error": "unknown upload id"])
            }
            let missing = gaps(of: id)
            guard missing.isEmpty else {
                return respond(status: 409, json: ["error": "upload is incomplete", "missing": missing])
            }
            Self.lock.withLock { Self.uploads.removeValue(forKey: id) }
            return respond(status: 201, json: [
                "id": "abc123", "name": upload.name, "original": upload.name,
                "bytes": upload.size, "kind": "video", "mime": "video/mp4",
                "received_at": "2026-10-12T00:00:00+00:00", "elapsed": 1.0,
                "path": "/inbox/\(upload.name)", "imported_to": NSNull(),
            ])
        }

        return respond(status: 404, json: ["error": "nope"])
    }

    override func stopLoading() {}

    // MARK: - helpers

    private func get(_ id: String) -> Upload? {
        Self.lock.withLock { Self.uploads[id] }
    }

    private func gaps(of id: String) -> [[Int]] {
        guard let upload = get(id) else { return [] }
        return RangeMath.missing(upload.received, size: upload.size)
    }

    private func readBody() -> Data {
        if let body = request.httpBody { return body }
        if let stream = request.httpBodyStream {
            stream.open()
            defer { stream.close() }
            var data = Data()
            let chunk = 4096
            var buffer = [UInt8](repeating: 0, count: chunk)
            while stream.hasBytesAvailable {
                let n = stream.read(&buffer, maxLength: chunk)
                if n <= 0 { break }
                data.append(buffer, count: n)
            }
            return data
        }
        return Data()
    }

    private func respond(status: Int, json object: [String: Any]) {
        let response = HTTPURLResponse(
            url: request.url!, statusCode: status, httpVersion: nil,
            headerFields: ["Content-Type": "application/json"]
        )!
        let data = try! JSONSerialization.data(withJSONObject: object)
        client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: data)
        client?.urlProtocolDidFinishLoading(self)
    }
}

final class UploaderTests: XCTestCase {
    var uploader: Uploader!

    override func setUp() {
        super.setUp()
        FakeRelay.reset()
        let config = URLSessionConfiguration.ephemeral
        config.protocolClasses = [FakeRelay.self]
        let session = URLSession(configuration: config)
        uploader = Uploader(
            config: ServerConfig(
                baseURL: URL(string: "http://relay:8787")!,
                token: "test-token"
            ),
            session: session
        )
    }

    func bytes(_ payload: Data) -> @Sendable (Range<Int>) async throws -> Data {
        { range in Data(payload[range]) }
    }

    func testFullUploadRoundTrip() async throws {
        let payload = Data((0..<10_000).map { UInt8($0 % 256) })
        let record = try await uploader.upload(
            name: "clip.mp4", size: payload.count,
            fingerprint: Uploader.fingerprint(name: "clip.mp4", size: payload.count, lastModified: 1),
            bytesAt: bytes(payload)
        )
        XCTAssertEqual(record.bytes, payload.count)
        XCTAssertEqual(record.kind, "video")
    }

    func testResumePicksUpWhereItLeftOff() async throws {
        let payload = Data((0..<8_000).map { UInt8($0 % 256) })
        let fingerprint = Uploader.fingerprint(name: "clip.mp4", size: payload.count, lastModified: 7)

        // Simulate a dead connection: open, push the first chunk, vanish.
        let opened = try await uploader.open(
            name: "clip.mp4", size: payload.count, fingerprint: fingerprint)
        _ = try await uploader.putChunk(id: opened.id, offset: 0, data: payload[0..<2048])

        FakeRelay.lock.withLock { FakeRelay.chunkLog = [] }
        let record = try await uploader.upload(
            name: "clip.mp4", size: payload.count, fingerprint: fingerprint, bytesAt: bytes(payload))
        XCTAssertEqual(record.bytes, payload.count)

        // The resumed upload must not have re-sent the banked bytes.
        let resent = FakeRelay.lock.withLock { FakeRelay.chunkLog.map(\.offset) }
        XCTAssertFalse(resent.contains(0), "re-sent bytes the server already held: \(resent)")
        XCTAssertGreaterThan(resent.count, 0)
    }

    func testPrematureFinalizeSurfacesAsIncomplete() async throws {
        let opened = try await uploader.open(name: "a.mp4", size: 100, fingerprint: "fp-x")
        do {
            _ = try await uploader.finalize(id: opened.id)
            XCTFail("expected incomplete")
        } catch UploadError.incomplete(let missing) {
            XCTAssertEqual(missing, [[0, 99]])
        }
    }

    func testChunkRetryRidesOutTransientFailures() async throws {
        FakeRelay.lock.withLock { FakeRelay.failNextChunks = 2 }
        let payload = Data(repeating: 0xAB, count: 3000)
        let record = try await uploader.upload(
            name: "retry.mp4", size: payload.count,
            fingerprint: "retry-1", bytesAt: bytes(payload))
        XCTAssertEqual(record.bytes, payload.count)
    }

    func testWrongTokenIsRejected() async throws {
        let bad = Uploader(
            config: ServerConfig(baseURL: URL(string: "http://relay:8787")!, token: "wrong"),
            session: uploaderSession())
        do {
            _ = try await bad.open(name: "a.mp4", size: 1, fingerprint: "f")
            XCTFail("expected 401")
        } catch UploadError.http(let status, _) {
            XCTAssertEqual(status, 401)
        }
    }

    func testFingerprintFormat() {
        XCTAssertEqual(
            Uploader.fingerprint(name: "DJI_1.MP4", size: 10, lastModified: 99),
            "DJI_1.MP4:10:99"
        )
    }

    // MARK: - helpers

    private func uploaderSession() -> URLSession {
        let config = URLSessionConfiguration.ephemeral
        config.protocolClasses = [FakeRelay.self]
        return URLSession(configuration: config)
    }
}
