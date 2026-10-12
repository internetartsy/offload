import OsmoRelayUploader
import XCTest
@testable import OsmoRelay

@MainActor
final class UploadQueueTests: XCTestCase {
    func testFingerprintIsStableForTheSameClip() {
        XCTAssertEqual(UploadQueue.digest("photos-id-1"), UploadQueue.digest("photos-id-1"))
        XCTAssertNotEqual(UploadQueue.digest("photos-id-1"), UploadQueue.digest("photos-id-2"))
    }

    func testErrorsReadAsPlainSentences() {
        let refused = UploadQueue.describe(UploadError.http(status: 401, message: "missing or invalid token"))
        XCTAssertTrue(refused.contains("Scan its QR code again"))
        XCTAssertTrue(UploadQueue.describe(URLError(.cannotConnectToHost)).contains("Same Wi-Fi"))
    }

    func testTokenIsKeptOutOfUserDefaults() throws {
        let defaults = try XCTUnwrap(UserDefaults(suiteName: "osmorelay-tests"))
        defaults.removePersistentDomain(forName: "osmorelay-tests")
        let store = ConnectionStore(defaults: defaults)
        let link = try XCTUnwrap(ConnectionLink(string: "http://10.0.0.2:8787/send?token=top-secret"))
        store.save(link)
        let everything = defaults.dictionaryRepresentation().values.map { "\($0)" }.joined()
        XCTAssertFalse(everything.contains("top-secret"))
        XCTAssertEqual(ConnectionStore(defaults: defaults).link?.token, "top-secret")
        store.forget()
        XCTAssertNil(ConnectionStore(defaults: defaults).link)
    }
}
