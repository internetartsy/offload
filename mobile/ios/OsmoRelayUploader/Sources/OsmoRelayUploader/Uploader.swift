import Foundation

/// Client for the OsmoRelay chunked upload protocol (mobile/PROTOCOL.md).
///
/// `bytesAt` supplies file bytes for a range, so callers can stream from disk
/// without loading multi-gigabyte clips into memory, and tests can feed
/// synthetic data without files.
public final class Uploader: Sendable {
    private let config: ServerConfig
    private let session: URLSession
    private let chunkAttempts: Int
    private let maxRounds: Int

    public init(
        config: ServerConfig,
        session: URLSession = .shared,
        chunkAttempts: Int = 4,
        maxRounds: Int = 4
    ) {
        self.config = config
        self.session = session
        self.chunkAttempts = chunkAttempts
        self.maxRounds = maxRounds
    }

    /// Recommended fingerprint: name:size:lastModified.
    public static func fingerprint(name: String, size: Int, lastModified: Int) -> String {
        "\(name):\(size):\(lastModified)"
    }

    public func upload(
        name: String,
        size: Int,
        fingerprint: String,
        bytesAt: @Sendable (Range<Int>) async throws -> Data,
        progress: (@Sendable (Double) -> Void)? = nil
    ) async throws -> FileRecord {
        let opened = try await open(name: name, size: size, fingerprint: fingerprint)
        var gaps = opened.missing
        progress?(fractionDone(gaps: gaps, size: size))

        var rounds = 0
        while !gaps.isEmpty, rounds < maxRounds {
            for gap in gaps {
                do {
                    try await sendGap(
                        id: opened.id, gap: gap, chunkSize: opened.chunkSize,
                        size: size, bytesAt: bytesAt, progress: progress
                    )
                } catch {
                    break  // re-sync from the server, retry the round
                }
            }
            gaps = try await state(id: opened.id).missing
            progress?(fractionDone(gaps: gaps, size: size))
            rounds += 1
        }

        guard gaps.isEmpty else {
            throw UploadError.incomplete(missing: gaps)
        }
        return try await finalize(id: opened.id)
    }

    private func sendGap(
        id: String, gap: [Int], chunkSize: Int, size: Int,
        bytesAt: @Sendable (Range<Int>) async throws -> Data,
        progress: (@Sendable (Double) -> Void)?
    ) async throws {
        var offset = gap[0]
        let end = gap[1]
        while offset <= end {
            let stop = min(offset + chunkSize, end + 1)
            let data = try await bytesAt(offset..<stop)
            let response = try await putChunk(id: id, offset: offset, data: data)
            progress?(fractionDone(gaps: response.missing, size: size))
            offset = stop
        }
    }

    private func fractionDone(gaps: [[Int]], size: Int) -> Double {
        guard size > 0 else { return 1 }
        let remaining = gaps.reduce(0) { $0 + ($1[1] - $1[0] + 1) }
        return 1 - Double(remaining) / Double(size)
    }

    // MARK: - endpoints

    func open(name: String, size: Int, fingerprint: String) async throws -> InitResponse {
        let body = ["name": name, "size": size, "fingerprint": fingerprint] as [String: Any]
        let data = try await post(path: "/api/upload/init", json: body)
        return try decode(InitResponse.self, from: data)
    }

    func state(id: String) async throws -> UploadState {
        let data = try await get(path: "/api/upload/\(id)")
        return try decode(UploadState.self, from: data)
    }

    func putChunk(id: String, offset: Int, data: Data) async throws -> ChunkResponse {
        var lastError: Error = UploadError.invalidResponse
        for attempt in 0...chunkAttempts {
            do {
                let request = try chunkRequest(id: id, offset: offset, data: data)
                let (responseData, response) = try await session.data(for: request)
                try check(response, data: responseData)
                return try decode(ChunkResponse.self, from: responseData)
            } catch {
                lastError = error
                if attempt < chunkAttempts {
                    try await backoff(attempt: attempt)
                }
            }
        }
        throw lastError
    }

    func finalize(id: String) async throws -> FileRecord {
        let data = try await post(path: "/api/upload/\(id)/finalize", json: [:])
        return try decode(FileRecord.self, from: data)
    }

    // MARK: - http

    private func authed(_ path: String) -> URLRequest {
        var request = URLRequest(url: config.baseURL.appendingPathComponent(path))
        request.setValue("Bearer \(config.token)", forHTTPHeaderField: "Authorization")
        return request
    }

    private func get(path: String) async throws -> Data {
        let (data, response) = try await session.data(for: authed(path))
        try check(response, data: data)
        return data
    }

    private func post(path: String, json body: [String: Any]) async throws -> Data {
        var request = authed(path)
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = try JSONSerialization.data(withJSONObject: body)
        let (data, response) = try await session.data(for: request)
        try check(response, data: data)
        return data
    }

    private func chunkRequest(id: String, offset: Int, data: Data) throws -> URLRequest {
        var components = URLComponents(
            url: config.baseURL.appendingPathComponent("/api/upload/\(id)/chunk"),
            resolvingAgainstBaseURL: false
        )!
        components.queryItems = [URLQueryItem(name: "offset", value: String(offset))]
        var request = URLRequest(url: components.url!)
        request.httpMethod = "POST"
        request.setValue("Bearer \(config.token)", forHTTPHeaderField: "Authorization")
        request.setValue("application/octet-stream", forHTTPHeaderField: "Content-Type")
        request.httpBody = data
        return request
    }

    private func check(_ response: URLResponse, data: Data) throws {
        guard let http = response as? HTTPURLResponse else {
            throw UploadError.invalidResponse
        }
        guard (200..<300).contains(http.statusCode) else {
            let message: String
            if let server = try? JSONDecoder().decode(ServerError.self, from: data) {
                message = server.error
                if http.statusCode == 409, let missing = server.missing {
                    throw UploadError.incomplete(missing: missing)
                }
            } else {
                message = HTTPURLResponse.localizedString(forStatusCode: http.statusCode)
            }
            throw UploadError.http(status: http.statusCode, message: message)
        }
    }

    private func decode<T: Decodable>(_ type: T.Type, from data: Data) throws -> T {
        do {
            return try JSONDecoder().decode(type, from: data)
        } catch {
            throw UploadError.invalidResponse
        }
    }

    private func backoff(attempt: Int) async throws {
        let delay = UInt64(400_000_000 * (1 << attempt))
        try await Task.sleep(nanoseconds: delay)
    }
}
