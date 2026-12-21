import CoreGraphics
import Foundation
import OpenQRBindings

/// An image for the middle of a code, such as a logo. The modules it covers
/// are left out, and it is drawn only as large as the code can take and still
/// scan, so a higher error correction level leaves it more room. A small code
/// at a low level may have no room at all: the image is then left out.
///
/// An image that cannot be drawn makes generating the code throw
/// `OpenQRError.invalidArgument`.
public struct CenterImage: Equatable, Sendable {
    private enum Source: Equatable, Sendable {
        case svg(String, alpha: Data?)
        case rgba(Data)
        case url(URL, alpha: Data?)
    }

    private let source: Source
    /// The size of the pixels, 0 by 0 for markup without its alpha channel.
    private let width: Int
    private let height: Int

    /// The widest the image may be, as a fraction of the code's width without
    /// its padding, 0 to 1.
    public var maxSize: Double
    /// Clear space on every side of the image, as a fraction of the code's
    /// width without its padding, 0 to 0.5.
    public var margin: Double

    private init(source: Source, width: Int, height: Int, maxSize: Double, margin: Double) {
        self.source = source
        self.width = width
        self.height = height
        self.maxSize = maxSize
        self.margin = margin
    }

    /// An image of any pixel format. Its transparent pixels hide no modules.
    public init(_ image: CGImage, maxSize: Double = 1, margin: Double = 0.05) throws {
        self.init(
            source: .rgba(try image.rgbaPixels()), width: image.width, height: image.height,
            maxSize: maxSize, margin: margin)
    }

    /// An image given as SVG markup, which is copied into the code. It is
    /// rendered once to learn which modules its opaque parts hide. Text is
    /// drawn in the system's fonts. A viewer may show the code in other
    /// fonts, so convert text to paths, or pass the alpha channel yourself.
    public init(svg: String, maxSize: Double = 1, margin: Double = 0.05) {
        self.init(
            source: .svg(svg, alpha: nil), width: 0, height: 0, maxSize: maxSize, margin: margin)
    }

    /// An image given as SVG markup with its `alpha` channel at `width` by
    /// `height` pixels, one byte a pixel.
    public init(
        svg: String, alpha: Data, width: Int, height: Int, maxSize: Double = 1,
        margin: Double = 0.05
    ) {
        self.init(
            source: .svg(svg, alpha: alpha), width: width, height: height, maxSize: maxSize,
            margin: margin)
    }

    /// An image the code's SVG links to, `width` by `height` pixels. Without
    /// `alpha`, one byte a pixel, the whole rectangle hides the modules under
    /// it. `QRCode.png(size:)` leaves the image out unless it is a data URL.
    public init(
        url: URL, width: Int, height: Int, alpha: Data? = nil, maxSize: Double = 1,
        margin: Double = 0.05
    ) {
        self.init(
            source: .url(url, alpha: alpha), width: width, height: height, maxSize: maxSize,
            margin: margin)
    }

    func bindings() throws -> OpenQRBindings.CenterImage {
        let width: UInt16 = try narrow(self.width, "width")
        let height: UInt16 = try narrow(self.height, "height")
        let source: OpenQRBindings.ImageSource
        switch self.source {
        case .svg(let svg, let alpha):
            source = .svg(
                svg: svg,
                alpha: alpha.map {
                    OpenQRBindings.AlphaChannel(alpha: $0, width: width, height: height)
                })
        case .rgba(let pixels):
            source = .rgba(pixels: pixels, width: width, height: height)
        case .url(let url, let alpha):
            source = .url(url: url.absoluteString, width: width, height: height, alpha: alpha)
        }
        return OpenQRBindings.CenterImage(
            source: source, maxSize: Float(maxSize), margin: Float(margin))
    }
}
