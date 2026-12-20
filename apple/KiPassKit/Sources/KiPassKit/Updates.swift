import CryptoKit
import Foundation

/// Updates from the GitHub releases of this repository. The repository holds the releases of every KiPass program;
/// Mac ones are tagged `macos-vX.Y.Z` and carry `KiPass-X.Y.Z.dmg`. The Linux `latest` release is never used.
public enum Updates {
    static let api = URL(string: "https://api.github.com/repos/Mourat/kipass/releases?per_page=50")!
    static let downloads = "https://github.com/Mourat/kipass/releases/download/"

    public struct Release {
        public let version: String
        public let url: String
        public let sha256: String?
        public let shaURL: String?
    }

    /// Compares versions like 0.10.1 number by number.
    public static func isNewer(_ a: String, than b: String) -> Bool {
        let x = a.split(separator: ".").map { Int($0) ?? 0 }, y = b.split(separator: ".").map { Int($0) ?? 0 }
        for i in 0..<max(x.count, y.count) {
            let d = (i < x.count ? x[i] : 0) - (i < y.count ? y[i] : 0)
            if d != 0 { return d > 0 }
        }
        return false
    }

    /// The newest published Mac release in GitHub's list (newest first), or nil.
    public static func newest(_ json: Data) -> Release? {
        guard let list = (try? JSONSerialization.jsonObject(with: json)) as? [[String: Any]] else { return nil }
        for r in list {
            if r["draft"] as? Bool == true || r["prerelease"] as? Bool == true { continue }
            let tag = r["tag_name"] as? String ?? ""
            guard tag.range(of: #"^macos-v\d+(\.\d+)*$"#, options: .regularExpression) != nil else { continue }
            let version = String(tag.dropFirst("macos-v".count))
            var url: String?, sha: String?, shaURL: String?
            for a in r["assets"] as? [[String: Any]] ?? [] {
                let name = a["name"] as? String, link = a["browser_download_url"] as? String
                if name == "KiPass-\(version).dmg" {
                    url = link
                    if let d = a["digest"] as? String, d.hasPrefix("sha256:") { sha = String(d.dropFirst(7)) }
                } else if name == "KiPass-\(version).dmg.sha256" { shaURL = link }
            }
            if let url { return Release(version: version, url: url, sha256: sha, shaURL: shaURL) }
        }
        return nil
    }

    static func request(_ url: URL) -> URLRequest {
        var r = URLRequest(url: url, timeoutInterval: 60)
        r.setValue("KiPass-macOS", forHTTPHeaderField: "User-Agent")
        r.setValue("application/vnd.github+json", forHTTPHeaderField: "Accept")
        return r
    }

    /// Looks for a newer version than `current`; throws when GitHub cannot be reached.
    public static func check(current: String) async throws -> Release? {
        let (data, _) = try await URLSession.shared.data(for: request(api))
        Prefs.checkedAt = Int(Date().timeIntervalSince1970)
        guard let found = newest(data), isNewer(found.version, than: current) else { return nil }
        return found
    }

    /// Downloads the image and checks its SHA-256 against the one GitHub lists; returns the file.
    public static func download(_ r: Release, into dir: URL, progress: @escaping @Sendable (Double) -> Void) async throws -> URL {
        struct Failure: Error { let text: String }
        guard r.url.hasPrefix(downloads) else { throw Failure(text: "unexpected address") }
        var expected = r.sha256
        if expected == nil, let s = r.shaURL, let u = URL(string: s) {
            let text = String(decoding: try await URLSession.shared.data(for: request(u)).0, as: UTF8.self)
            expected = text.range(of: "[0-9a-fA-F]{64}", options: .regularExpression).map { String(text[$0]) }
        }
        guard let expected, !expected.isEmpty, let link = URL(string: r.url) else { throw Failure(text: "no checksum") }
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        let file = dir.appendingPathComponent("KiPass-\(r.version).dmg")
        let (bytes, response) = try await URLSession.shared.bytes(for: request(link))
        let total = response.expectedContentLength
        FileManager.default.createFile(atPath: file.path, contents: nil)
        let out = try FileHandle(forWritingTo: file)
        var hash = SHA256()
        var buffer = Data()
        var done: Int64 = 0
        for try await b in bytes {
            buffer.append(b)
            if buffer.count >= 1 << 16 {
                hash.update(data: buffer)
                try out.write(contentsOf: buffer)
                done += Int64(buffer.count)
                buffer.removeAll(keepingCapacity: true)
                if total > 0 { progress(Double(done) / Double(total)) }
            }
        }
        hash.update(data: buffer)
        try out.write(contentsOf: buffer)
        try out.close()
        let hex = hash.finalize().map { String(format: "%02x", $0) }.joined()
        if hex.lowercased() != expected.lowercased() {
            try? FileManager.default.removeItem(at: file)
            throw Failure(text: "checksum differs")
        }
        return file
    }
}
