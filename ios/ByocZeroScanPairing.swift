import CommonCrypto
import CryptoKit
import Foundation
import Security

/// Accountless Zero-Scan 6-digit Short-Code (`X25519` + `60,000`-round `PBKDF2-HMAC-SHA256` + TLS X.509 channel binding)
/// and L4 1-Tap Peer-Knock client for iOS (`CryptoKit`).
enum ByocZeroScanPairing {
    struct PairedCredential: Codable {
        let deviceId: String
        let clusterId: String
        let bearerToken: String
        let hubCertFingerprint: String
        let clusterE2eeKeyB64: String
        let homeUrl: String
    }

    private static func b64UrlNoPad(_ data: Data) -> String {
        data.base64EncodedString()
            .replacingOccurrences(of: "+", with: "-")
            .replacingOccurrences(of: "/", with: "_")
            .replacingOccurrences(of: "=", with: "")
    }

    private static func b64UrlDecode(_ raw: String) -> Data? {
        var s = raw.replacingOccurrences(of: "-", with: "+")
            .replacingOccurrences(of: "_", with: "/")
        while s.count % 4 != 0 { s.append("=") }
        return Data(base64Encoded: s)
    }

    private static func hex(_ data: Data) -> String {
        data.map { String(format: "%02x", $0) }.joined()
    }

    private static func pbkdf2Sha256(password: String, salt: String, rounds: UInt32 = 60_000) throws -> Data {
        let pwd = Array(password.utf8)
        let slt = Array(salt.utf8)
        var derived = [UInt8](repeating: 0, count: 32)
        let status = CCKeyDerivationPBKDF(
            CCPBKDFAlgorithm(kCCPBKDF2),
            pwd, pwd.count,
            slt, slt.count,
            CCPseudoRandomAlgorithm(kCCPRFHmacAlgSHA256),
            rounds,
            &derived, derived.count
        )
        guard status == kCCSuccess else {
            throw NSError(domain: "MoconZeroScan", code: Int(status), userInfo: [NSLocalizedDescriptionKey: "PBKDF2 failed"])
        }
        return Data(derived)
    }

    /// Completes 6-digit short-code forward-secret `X25519` + `ChaCha20-Poly1305` pairing with TLS leaf X.509 channel binding.
    static func pairWithShortCode(
        homeUrl: URL,
        shortCode: String,
        observedTlsCertDer: Data?,
        displayName: String
    ) async throws -> PairedCredential {
        let digits = shortCode.filter { $0.isNumber }
        guard digits.count == 6 else {
            throw NSError(domain: "MoconZeroScan", code: 1, userInfo: [NSLocalizedDescriptionKey: "Enter a 6-digit pairing code"])
        }

        let observedFp: String? = observedTlsCertDer.map { "sha256:" + hex(Data(SHA256.hash(data: $0))) }
        let channelMode = observedFp == nil ? "relay-e2ee" : "tls-x509"
        let channelLabel = observedFp.map { "tls-x509|\($0)" } ?? "relay-e2ee"

        var rnd = [UInt8](repeating: 0, count: 16)
        _ = SecRandomCopyBytes(kSecRandomDefault, rnd.count, &rnd)
        let clientNonce = "scn_" + b64UrlNoPad(Data(rnd))

        let clientPriv = Curve25519.KeyAgreement.PrivateKey()
        let clientPkB64 = b64UrlNoPad(clientPriv.publicKey.rawRepresentation)

        let rendezvousTag = hex(Data(SHA256.hash(data: Data(("mocon-rendezvous-tag-v1|" + digits).utf8))))
        let sasKey = try pbkdf2Sha256(password: digits, salt: "mocon-sas-pbkdf2-v1|" + clientNonce)

        let proofInput = "mocon-sas-client-v1|\(channelLabel)|\(clientNonce)|\(clientPkB64)|\(displayName)"
        let proofMac = HMAC<SHA256>.authenticationCode(for: Data(proofInput.utf8), using: SymmetricKey(data: sasKey))
        let proofHex = hex(Data(proofMac))

        let payload: [String: Any] = [
            "rendezvous_tag": rendezvousTag,
            "client_nonce": clientNonce,
            "client_x25519_pk_b64": clientPkB64,
            "channel_mode": channelMode,
            "client_proof_hmac_hex": proofHex,
            "display_name": displayName,
            "role": "mobile-ios",
            "capabilities": ["mobile-ios", "hitl-approver", "camera"]
        ]

        var req = URLRequest(url: homeUrl.appendingPathComponent("v1/pair/short-code"))
        req.httpMethod = "POST"
        req.setValue("application/json", forHTTPHeaderField: "Content-Type")
        req.httpBody = try JSONSerialization.data(withJSONObject: payload)

        let (respData, resp) = try await URLSession.shared.data(for: req)
        guard let http = resp as? HTTPURLResponse, (200..<300).contains(http.statusCode),
              let json = try JSONSerialization.jsonObject(with: respData) as? [String: Any],
              let hubPkStr = json["hub_x25519_pk_b64"] as? String,
              let nonceStr = json["nonce_b64"] as? String,
              let ctStr = json["ciphertext_b64"] as? String,
              let hubPkRaw = b64UrlDecode(hubPkStr),
              let nonceRaw = b64UrlDecode(nonceStr),
              let ctRaw = b64UrlDecode(ctStr),
              ctRaw.count >= 16 else {
            throw NSError(domain: "MoconZeroScan", code: 2, userInfo: [NSLocalizedDescriptionKey: "6-digit pairing rejected by home node"])
        }

        let hubPub = try Curve25519.KeyAgreement.PublicKey(rawRepresentation: hubPkRaw)
        let shared = try clientPriv.sharedSecretFromKeyAgreement(with: hubPub)
        var ikm = shared.withUnsafeBytes { Data($0) }
        ikm.append(sasKey)

        let aeadKey = HKDF<SHA256>.deriveKey(
            inputKeyMaterial: SymmetricKey(data: ikm),
            salt: Data(clientNonce.utf8),
            info: Data("mocon-sas-x25519-aead-v1".utf8),
            outputByteCount: 32
        )
        let aad = Data("mocon-sas-seal-v1|\(channelLabel)|\(clientNonce)".utf8)
        let box = try ChaChaPoly.SealedBox(
            nonce: ChaChaPoly.Nonce(data: nonceRaw),
            ciphertext: ctRaw.prefix(ctRaw.count - 16),
            tag: ctRaw.suffix(16)
        )
        let plain = try ChaChaPoly.open(box, using: aeadKey, authenticating: aad)
        guard let secret = try JSONSerialization.jsonObject(with: plain) as? [String: Any],
              let devId = secret["device_id"] as? String,
              let clusterId = secret["cluster_id"] as? String,
              let token = secret["device_bearer_token"] as? String,
              let fp = secret["hub_cert_fingerprint"] as? String,
              let e2ee = secret["cluster_e2ee_key_b64"] as? String else {
            throw NSError(domain: "MoconZeroScan", code: 3, userInfo: [NSLocalizedDescriptionKey: "Malformed paired secret"])
        }
        if let obs = observedFp, obs != fp {
            throw NSError(domain: "MoconZeroScan", code: 4, userInfo: [NSLocalizedDescriptionKey: "TLS X.509 fingerprint mismatch"])
        }
        return PairedCredential(
            deviceId: devId,
            clusterId: clusterId,
            bearerToken: token,
            hubCertFingerprint: fp,
            clusterE2eeKeyB64: e2ee,
            homeUrl: homeUrl.absoluteString
        )
    }
}
