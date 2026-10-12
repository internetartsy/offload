import Foundation
import XCTest
@testable import OsmoRelayUploader

/// Interop: Swift client against the real Python server.
///
/// Skipped unless OSMORELAY_TEST_URL and OSMORELAY_TEST_TOKEN are set, so the
/// normal suite stays hermetic. Run it with a live server:
///
///     OSMORELAY_TEST_URL=http://localhost:8787 \
///     OSMORELAY_TEST_TOKEN=<token from the banner> \
///     swift test --filter InteropTests
///
/// This is the test that proves mobile/PROTOCOL.md is accurate and both sides
/// actually agree — unit tests with a fake server cannot do that.
final class InteropTests: XCTestCase {
    static var config: ServerConfig? {
        guard
            let urlString = ProcessInfo.processInfo.environment["OSMORELAY_TEST_URL"],
            let url = URL(string: urlString),
            let token = ProcessInfo.processInfo.environment["OSMORELAY_TEST_TOKEN"]
        else { return nil }
        return ServerConfig(baseURL: url, token: token)
    }

    func testUploadAgainstTheRealServer() throws {
        guard let config = Self.config else {
            throw XCTSkip("set OSMORELAY_TEST_URL and OSMORELAY_TEST_TOKEN to run interop")
        }
        let uploader = Uploader(config: config)
        let payload = Data((0..<100_000).map { UInt8($0 % 256) })
        let fingerprint = Uploader.fingerprint(
            name: "INTEROP_SWIFT.mp4", size: payload.count, lastModified: Int(Date().timeIntervalSince1970))

        let expectation = expectation(description: "upload")
        var result: Result<FileRecord, Error>?
        Task {
            do {
                let record = try await uploader.upload(
                    name: "INTEROP_SWIFT.mp4", size: payload.count,
                    fingerprint: fingerprint,
                    bytesAt: { Data(payload[$0]) }
                )
                result = .success(record)
            } catch {
                result = .failure(error)
            }
            expectation.fulfill()
        }
        wait(for: [expectation], timeout: 60)

        let record = try result!.get()
        XCTAssertEqual(record.bytes, payload.count)
        XCTAssertEqual(record.kind, "video")
    }
}
