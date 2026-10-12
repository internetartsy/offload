import XCTest
@testable import OsmoRelayUploader

final class RangeMathTests: XCTestCase {
    func testEmptyMeansWholeFileMissing() {
        XCTAssertEqual(RangeMath.missing([], size: 100), [[0, 99]])
    }

    func testFullCoverageLeavesNothing() {
        XCTAssertEqual(RangeMath.missing([[0, 99]], size: 100), [])
    }

    func testFindsAHoleInTheMiddle() {
        XCTAssertEqual(RangeMath.missing([[0, 39], [50, 99]], size: 100), [[40, 49]])
    }

    func testAdjacentRangesCoalesce() {
        XCTAssertEqual(RangeMath.merge([[0, 10], [11, 20]]), [[0, 20]])
    }

    func testOverlappingRangesCoalesce() {
        XCTAssertEqual(RangeMath.merge([[0, 20], [10, 30]]), [[0, 30]])
    }

    func testRangesStaySorted() {
        XCTAssertEqual(RangeMath.merge([[30, 40], [0, 10]]), [[0, 10], [30, 40]])
    }

    func testTailGapIsReported() {
        XCTAssertEqual(RangeMath.missing([[0, 49]], size: 100), [[50, 99]])
    }

    func testCountsCoverageWithoutDoubleCounting() {
        XCTAssertEqual(RangeMath.covered([[0, 20], [10, 30]]), 31)
    }

    func testEmptyFileIsAlreadyComplete() {
        XCTAssertEqual(RangeMath.missing([], size: 0), [])
    }
}
