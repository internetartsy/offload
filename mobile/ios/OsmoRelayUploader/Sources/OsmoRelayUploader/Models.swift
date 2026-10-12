import Foundation

/// Server connection details. The token is the whole access control —
/// never log it, never put it in a crash report.
public struct ServerConfig: Sendable {
    public let baseURL: URL
    public let token: String

    public init(baseURL: URL, token: String) {
        self.baseURL = baseURL
        self.token = token
    }
}

public struct InitResponse: Codable, Sendable {
    public let id: String
    public let chunkSize: Int
    public let missing: [[Int]]
    public let resumed: Bool

    enum CodingKeys: String, CodingKey {
        case id
        case chunkSize = "chunk_size"
        case missing, resumed
    }
}

public struct ChunkResponse: Codable, Sendable {
    public let id: String
    public let receivedBytes: Int
    public let size: Int
    public let missing: [[Int]]

    enum CodingKeys: String, CodingKey {
        case id
        case receivedBytes = "received_bytes"
        case size, missing
    }
}

public struct UploadState: Codable, Sendable {
    public let id: String
    public let name: String
    public let size: Int
    public let receivedBytes: Int
    public let missing: [[Int]]
    public let ageSeconds: Double

    enum CodingKeys: String, CodingKey {
        case id, name, size, missing
        case receivedBytes = "received_bytes"
        case ageSeconds = "age_seconds"
    }
}

public struct FileRecord: Codable, Sendable {
    public let id: String
    public let name: String
    public let original: String
    public let bytes: Int
    public let kind: String
    public let mime: String
    public let receivedAt: String
    public let elapsed: Double
    public let path: String
    public let importedTo: String?

    enum CodingKeys: String, CodingKey {
        case id, name, original, bytes, kind, mime, elapsed, path
        case receivedAt = "received_at"
        case importedTo = "imported_to"
    }
}

public struct ServerError: Codable, Sendable {
    public let error: String
    public let missing: [[Int]]?
}

public enum UploadError: Error, Sendable {
    case http(status: Int, message: String)
    case incomplete(missing: [[Int]])
    case invalidResponse
}
