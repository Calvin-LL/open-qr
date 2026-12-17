import Foundation

/// Collects the scanned codes of one message that was split over several
/// codes, in any order and from any number of scans, and joins them once
/// every part has been seen.
public struct ScannedSequence: Sendable {
    private var parts: [ScannedCode?] = []

    /// The byte every part carries to identify the message, once a part has
    /// arrived.
    public private(set) var parity: Int?

    public init() {}

    /// Starts with `codes`, as if each had been passed to `add(_:)`.
    public init(_ codes: some Sequence<ScannedCode>) {
        for code in codes {
            add(code)
        }
    }

    /// Takes one scanned code and returns whether it is a part of this
    /// message. That is `false` for a code that is not part of a split
    /// message, and for a part of another message than the one the first
    /// part belonged to. A part that was already added is kept as it was.
    @discardableResult
    public mutating func add(_ code: ScannedCode) -> Bool {
        guard let header = code.structuredAppend, (0..<header.total).contains(header.index) else {
            return false
        }
        if parts.isEmpty {
            parity = header.parity
            parts = Array(repeating: nil, count: header.total)
        } else if parts.count != header.total || parity != header.parity {
            return false
        }
        if parts[header.index] == nil {
            parts[header.index] = code
        }
        return true
    }

    /// How many codes the message was split over, once a part has arrived.
    public var total: Int? { parts.isEmpty ? nil : parts.count }

    /// The positions, starting at 0, of the parts still to be scanned.
    public var missingIndices: [Int] { parts.indices.filter { parts[$0] == nil } }

    /// Whether every part has arrived.
    public var isComplete: Bool { complete != nil }

    /// The whole message as text, once every part has arrived.
    public var text: String? { complete?.map(\.text).joined() }

    /// The whole message as the bytes the codes hold, once every part has
    /// arrived.
    public var bytes: Data? { complete.map { Data($0.map(\.bytes).joined()) } }

    /// Forgets every part, to collect another message.
    public mutating func removeAll() {
        parts = []
        parity = nil
    }

    private var complete: [ScannedCode]? {
        let present = parts.compactMap { $0 }
        return present.isEmpty || present.count != parts.count ? nil : present
    }
}
