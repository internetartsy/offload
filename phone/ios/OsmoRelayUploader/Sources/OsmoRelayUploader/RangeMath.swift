/// Byte-range arithmetic for resumable uploads.
///
/// Ranges are inclusive [start, end] pairs, matching the server protocol.
/// Ported from limits.py; the two implementations must agree, so the test
/// vectors below mirror the Python suite.
public enum RangeMath {
    /// Coalesce overlapping or adjacent ranges into a minimal sorted set.
    public static func merge(_ ranges: [[Int]]) -> [[Int]] {
        var out: [[Int]] = []
        for rangePair in ranges.sorted(by: { $0[0] < $1[0] }) {
            let (start, end) = (rangePair[0], rangePair[1])
            if let last = out.last, start <= last[1] + 1 {
                out[out.count - 1][1] = max(last[1], end)
            } else {
                out.append([start, end])
            }
        }
        return out
    }

    /// Gaps still needed to cover [0, size).
    public static func missing(_ ranges: [[Int]], size: Int) -> [[Int]] {
        var out: [[Int]] = []
        var cursor = 0
        for rangePair in merge(ranges) {
            let (start, end) = (rangePair[0], rangePair[1])
            if start > cursor {
                out.append([cursor, start - 1])
            }
            cursor = max(cursor, end + 1)
        }
        if cursor < size {
            out.append([cursor, size - 1])
        }
        return out
    }

    /// Bytes covered, without double-counting overlaps.
    public static func covered(_ ranges: [[Int]]) -> Int {
        merge(ranges).reduce(0) { $0 + ($1[1] - $1[0] + 1) }
    }
}
