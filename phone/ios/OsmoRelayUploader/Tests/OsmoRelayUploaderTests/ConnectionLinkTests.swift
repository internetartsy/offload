import XCTest
@testable import OsmoRelayUploader

final class ConnectionLinkTests: XCTestCase {
    func testParsesTheReceiversQRLink() throws {
        let link = try XCTUnwrap(ConnectionLink(string: "http://192.168.1.5:8787/send?token=abc123"))
        XCTAssertEqual(link.baseURL.absoluteString, "http://192.168.1.5:8787")
        XCTAssertEqual(link.token, "abc123")
        XCTAssertNil(link.fingerprint)
        XCTAssertEqual(link.displayHost, "192.168.1.5:8787")
    }

    func testAcceptsTheConsoleLinkAndWhitespace() throws {
        let link = try XCTUnwrap(ConnectionLink(string: "  https://mac.local:8787/?token=t0k  \n"))
        XCTAssertEqual(link.baseURL.absoluteString, "https://mac.local:8787")
    }

    func testReadsAnOptionalFingerprint() throws {
        let hex = String(repeating: "ab", count: 32)
        let link = try XCTUnwrap(ConnectionLink(string: "https://10.0.0.2:8787/send?token=t&fp=\(hex)"))
        XCTAssertEqual(link.fingerprint, Pinning.normalize(hex))
        XCTAssertTrue(link.fingerprint!.hasPrefix("AB:AB:"))
    }

    func testRejectsLinksWithoutAToken() {
        XCTAssertNil(ConnectionLink(string: "http://192.168.1.5:8787/send"))
        XCTAssertNil(ConnectionLink(string: "http://192.168.1.5:8787/send?token="))
    }

    func testRejectsOtherSchemesAndJunk() {
        XCTAssertNil(ConnectionLink(string: "ftp://192.168.1.5/send?token=x"))
        XCTAssertNil(ConnectionLink(string: "not a link"))
    }

    func testDisplayHostNeverShowsTheToken() throws {
        let link = try XCTUnwrap(ConnectionLink(string: "http://h:1/send?token=secret"))
        XCTAssertFalse(link.displayHost.contains("secret"))
    }

    func testFingerprintNormalisation() {
        XCTAssertNil(Pinning.normalize("ab:cd"))
        let colons = (0..<32).map { _ in "0f" }.joined(separator: ":")
        XCTAssertEqual(Pinning.normalize(colons), Pinning.normalize(String(repeating: "0F", count: 32)))
    }
}
