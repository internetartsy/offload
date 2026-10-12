import CryptoKit
import Foundation
import OsmoRelayUploader

/// A URLSession for the receiver. When the link carries a certificate
/// fingerprint (the receiver runs HTTPS with its own certificate), the server
/// must present exactly that certificate; otherwise normal system trust applies.
enum ReceiverSession {
    static func make(for link: ConnectionLink) -> URLSession {
        let config = URLSessionConfiguration.default
        config.timeoutIntervalForRequest = 60
        config.waitsForConnectivity = false
        guard let pin = link.fingerprint else { return URLSession(configuration: config) }
        return URLSession(configuration: config, delegate: PinningDelegate(pin: pin), delegateQueue: nil)
    }
}

final class PinningDelegate: NSObject, URLSessionDelegate, @unchecked Sendable {
    private let pin: String

    init(pin: String) {
        self.pin = pin
    }

    func urlSession(
        _ session: URLSession,
        didReceive challenge: URLAuthenticationChallenge,
        completionHandler: @escaping (URLSession.AuthChallengeDisposition, URLCredential?) -> Void
    ) {
        guard
            challenge.protectionSpace.authenticationMethod == NSURLAuthenticationMethodServerTrust,
            let trust = challenge.protectionSpace.serverTrust,
            let chain = SecTrustCopyCertificateChain(trust) as? [SecCertificate],
            let leaf = chain.first
        else {
            completionHandler(.performDefaultHandling, nil)
            return
        }
        let der = SecCertificateCopyData(leaf) as Data
        let digest = SHA256.hash(data: der).map { String(format: "%02X", $0) }.joined(separator: ":")
        if digest == pin {
            completionHandler(.useCredential, URLCredential(trust: trust))
        } else {
            completionHandler(.cancelAuthenticationChallenge, nil)
        }
    }
}
