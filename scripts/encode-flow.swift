import AVFoundation
import CoreGraphics
import CoreVideo
import Darwin
import Dispatch
import Foundation
import ImageIO

struct FlowEncodeError: LocalizedError {
    let message: String
    var errorDescription: String? { message }
}

func fail(_ message: String) -> FlowEncodeError {
    FlowEncodeError(message: message)
}

func loadImage(_ url: URL) throws -> CGImage {
    guard let source = CGImageSourceCreateWithURL(url as CFURL, nil),
          let image = CGImageSourceCreateImageAtIndex(source, 0, nil) else {
        throw fail("Cannot decode PNG frame at \(url.path)")
    }
    return image
}

func makePixelBuffer(
    image: CGImage,
    adaptor: AVAssetWriterInputPixelBufferAdaptor
) throws -> CVPixelBuffer {
    guard let pool = adaptor.pixelBufferPool else {
        throw fail("The H.264 writer did not create a pixel buffer pool")
    }

    var pixelBuffer: CVPixelBuffer?
    let status = CVPixelBufferPoolCreatePixelBuffer(kCFAllocatorDefault, pool, &pixelBuffer)
    guard status == kCVReturnSuccess, let pixelBuffer else {
        throw fail("Cannot allocate video frame buffer (CoreVideo \(status))")
    }
    guard CVPixelBufferLockBaseAddress(pixelBuffer, []) == kCVReturnSuccess else {
        throw fail("Cannot lock the video frame buffer")
    }
    defer { CVPixelBufferUnlockBaseAddress(pixelBuffer, []) }
    guard let baseAddress = CVPixelBufferGetBaseAddress(pixelBuffer) else {
        throw fail("The video frame buffer has no base address")
    }

    guard let context = CGContext(
        data: baseAddress,
        width: CVPixelBufferGetWidth(pixelBuffer),
        height: CVPixelBufferGetHeight(pixelBuffer),
        bitsPerComponent: 8,
        bytesPerRow: CVPixelBufferGetBytesPerRow(pixelBuffer),
        space: CGColorSpaceCreateDeviceRGB(),
        bitmapInfo: CGBitmapInfo.byteOrder32Little.rawValue
            | CGImageAlphaInfo.premultipliedFirst.rawValue
    ) else {
        throw fail("Cannot create a drawing context for the video frame")
    }
    context.draw(
        image,
        in: CGRect(
            x: 0,
            y: 0,
            width: CVPixelBufferGetWidth(pixelBuffer),
            height: CVPixelBufferGetHeight(pixelBuffer)
        )
    )
    return pixelBuffer
}

func encode(frameDirectory: URL, outputURL: URL) throws {
    let manager = FileManager.default
    guard manager.fileExists(atPath: frameDirectory.path) else {
        throw fail("Frame directory does not exist: \(frameDirectory.path)")
    }
    guard !manager.fileExists(atPath: outputURL.path) else {
        throw fail("Refusing to overwrite existing video: \(outputURL.path)")
    }

    let frames = try manager.contentsOfDirectory(
        at: frameDirectory,
        includingPropertiesForKeys: nil
    )
    .filter { $0.lastPathComponent.range(of: #"^frame-\d{3}\.png$"#, options: .regularExpression) != nil }
    .sorted { $0.lastPathComponent < $1.lastPathComponent }
    guard !frames.isEmpty else {
        throw fail("No frame-NNN.png images found in \(frameDirectory.path)")
    }

    let firstImage = try loadImage(frames[0])
    let width = firstImage.width
    let height = firstImage.height
    let writer = try AVAssetWriter(outputURL: outputURL, fileType: .mp4)
    defer {
        if writer.status != .completed {
            writer.cancelWriting()
            try? manager.removeItem(at: outputURL)
        }
    }
    let input = AVAssetWriterInput(
        mediaType: .video,
        outputSettings: [
            AVVideoCodecKey: AVVideoCodecType.h264,
            AVVideoWidthKey: width,
            AVVideoHeightKey: height,
        ]
    )
    input.expectsMediaDataInRealTime = false
    let adaptor = AVAssetWriterInputPixelBufferAdaptor(
        assetWriterInput: input,
        sourcePixelBufferAttributes: [
            kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_32BGRA,
            kCVPixelBufferWidthKey as String: width,
            kCVPixelBufferHeightKey as String: height,
            kCVPixelBufferCGImageCompatibilityKey as String: true,
            kCVPixelBufferCGBitmapContextCompatibilityKey as String: true,
        ]
    )
    guard writer.canAdd(input) else {
        throw fail("H.264 writer cannot accept a video input")
    }
    writer.add(input)
    guard writer.startWriting() else {
        throw writer.error ?? fail("Cannot start the H.264 writer")
    }
    writer.startSession(atSourceTime: .zero)

    let frameRate: Int32 = 12
    for (frameIndex, url) in frames.enumerated() {
        let image = frameIndex == 0 ? firstImage : try loadImage(url)
        guard image.width == width, image.height == height else {
            throw fail("Frame dimensions differ from the first PNG: \(url.lastPathComponent)")
        }
        for holdFrame in 0..<Int(frameRate) {
            while !input.isReadyForMoreMediaData {
                if writer.status == .failed || writer.status == .cancelled {
                    throw writer.error ?? fail("H.264 writer failed while waiting for input")
                }
                Thread.sleep(forTimeInterval: 0.005)
            }
            let time = CMTime(
                value: Int64(frameIndex * Int(frameRate) + holdFrame),
                timescale: frameRate
            )
            let pixels = try makePixelBuffer(image: image, adaptor: adaptor)
            guard adaptor.append(pixels, withPresentationTime: time) else {
                throw writer.error ?? fail("Cannot append \(url.lastPathComponent)")
            }
        }
    }

    input.markAsFinished()
    let finished = DispatchSemaphore(value: 0)
    writer.finishWriting { finished.signal() }
    finished.wait()
    guard writer.status == .completed else {
        throw writer.error ?? fail("H.264 writer did not finish successfully")
    }
    print("Encoded \(frames.count) frames to \(outputURL.path)")
}

do {
    guard CommandLine.arguments.count == 3 else {
        throw fail("Usage: swift scripts/encode-flow.swift <frame-directory> <output.mp4>")
    }
    try encode(
        frameDirectory: URL(fileURLWithPath: CommandLine.arguments[1]),
        outputURL: URL(fileURLWithPath: CommandLine.arguments[2])
    )
} catch {
    fputs("encode-flow: \(error.localizedDescription)\n", stderr)
    exit(EXIT_FAILURE)
}
