import Foundation

/// What the receiver's QR code (or a pasted link) carries:
/// `http://192.168.1.5:8787/send?token=…`, optionally `&fp=AA:BB:…` for TLS pinning.
public struct ConnectionLink: Equatable, Sendable {
    public let baseURL: URL
    public let token: String
    public let fingerprint: String?

    public init(baseURL: URL, token: String, fingerprint: String? = nil) {
        self.baseURL = baseURL
        self.token = token
        self.fingerprint = fingerprint
    }

    /// Parses a scanned or pasted link. Any path is accepted (the QR points at
    /// `/send`, the console at `/`); only scheme, host, port and token matter.
    public init?(string raw: String) {
        let text = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard
            let components = URLComponents(string: text),
            let scheme = components.scheme?.lowercased(), scheme == "http" || scheme == "https",
            let host = components.host, !host.isEmpty,
            let token = components.queryItems?.first(where: { $0.name == "token" })?.value,
            !token.isEmpty
        else { return nil }

        var base = URLComponents()
        base.scheme = scheme
        base.host = host
        base.port = components.port
        guard let url = base.url else { return nil }

        let fp = components.queryItems?.first(where: { $0.name == "fp" })?.value
        self.init(baseURL: url, token: token, fingerprint: fp.flatMap(Pinning.normalize))
    }

    /// Host and port, for display — never the token.
    public var displayHost: String {
        guard let host = baseURL.host else { return baseURL.absoluteString }
        if let port = baseURL.port { return "\(host):\(port)" }
        return host
    }
}

/// SHA-256 certificate fingerprints in the receiver's `AA:BB:…` form.
public enum Pinning {
    /// Accepts colon-separated or bare hex, any case; nil unless it is 32 bytes.
    public static func normalize(_ raw: String) -> String? {
        let hex = raw.uppercased().filter { $0.isHexDigit }
        guard hex.count == 64 else { return nil }
        var pairs: [String] = []
        var index = hex.startIndex
        while index < hex.endIndex {
            let next = hex.index(index, offsetBy: 2)
            pairs.append(String(hex[index..<next]))
            index = next
        }
        return pairs.joined(separator: ":")
    }
}
