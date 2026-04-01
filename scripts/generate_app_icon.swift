import AppKit

let outputPath = CommandLine.arguments.dropFirst().first ?? "app-icon.png"
let canvasSize = CGSize(width: 1024, height: 1024)
let canvasRect = CGRect(origin: .zero, size: canvasSize)

guard
    let bitmap = NSBitmapImageRep(
        bitmapDataPlanes: nil,
        pixelsWide: Int(canvasSize.width),
        pixelsHigh: Int(canvasSize.height),
        bitsPerSample: 8,
        samplesPerPixel: 4,
        hasAlpha: true,
        isPlanar: false,
        colorSpaceName: .deviceRGB,
        bytesPerRow: 0,
        bitsPerPixel: 0
    )
else {
    fatalError("Failed to create bitmap context.")
}

func color(_ hex: UInt32, alpha: CGFloat = 1.0) -> NSColor {
    let red = CGFloat((hex >> 16) & 0xff) / 255.0
    let green = CGFloat((hex >> 8) & 0xff) / 255.0
    let blue = CGFloat(hex & 0xff) / 255.0
    return NSColor(srgbRed: red, green: green, blue: blue, alpha: alpha)
}

func drawPortCell(
    rect: CGRect,
    label: String,
    strokeColor: NSColor,
    textColor: NSColor
) {
    let insetRect = rect.insetBy(dx: 6, dy: 6)
    let notchDepth = insetRect.height * 0.23
    let stepHeight = insetRect.height * 0.09
    let leftStep = insetRect.minX + insetRect.width * 0.14
    let innerLeft = insetRect.minX + insetRect.width * 0.28
    let innerRight = insetRect.minX + insetRect.width * 0.72
    let rightStep = insetRect.minX + insetRect.width * 0.86

    let path = NSBezierPath()
    path.lineWidth = 15
    path.lineJoinStyle = .round
    path.lineCapStyle = .round

    path.move(to: CGPoint(x: insetRect.minX, y: insetRect.maxY))
    path.line(to: CGPoint(x: insetRect.maxX, y: insetRect.maxY))
    path.line(to: CGPoint(x: insetRect.maxX, y: insetRect.minY))
    path.line(to: CGPoint(x: rightStep, y: insetRect.minY))
    path.line(to: CGPoint(x: rightStep, y: insetRect.minY + stepHeight))
    path.line(to: CGPoint(x: innerRight, y: insetRect.minY + stepHeight))
    path.line(to: CGPoint(x: innerRight, y: insetRect.minY + notchDepth))
    path.line(to: CGPoint(x: innerLeft, y: insetRect.minY + notchDepth))
    path.line(to: CGPoint(x: innerLeft, y: insetRect.minY + stepHeight))
    path.line(to: CGPoint(x: leftStep, y: insetRect.minY + stepHeight))
    path.line(to: CGPoint(x: leftStep, y: insetRect.minY))
    path.line(to: CGPoint(x: insetRect.minX, y: insetRect.minY))
    path.close()

    strokeColor.setStroke()
    path.stroke()

    let fontSize: CGFloat
    switch label.count {
    case 4...:
        fontSize = 50
    case 3:
        fontSize = 56
    default:
        fontSize = 64
    }

    let paragraph = NSMutableParagraphStyle()
    paragraph.alignment = .center

    let attributes: [NSAttributedString.Key: Any] = [
        .font: NSFont.monospacedDigitSystemFont(ofSize: fontSize, weight: .medium),
        .foregroundColor: textColor,
        .paragraphStyle: paragraph,
    ]

    let textRect = CGRect(
        x: insetRect.minX,
        y: insetRect.minY + insetRect.height * 0.33,
        width: insetRect.width,
        height: insetRect.height * 0.4
    )
    (label as NSString).draw(in: textRect, withAttributes: attributes)
}

NSGraphicsContext.saveGraphicsState()
guard let context = NSGraphicsContext(bitmapImageRep: bitmap) else {
    fatalError("Failed to create graphics context.")
}
NSGraphicsContext.current = context

let cgContext = context.cgContext
cgContext.setAllowsAntialiasing(true)
cgContext.setShouldAntialias(true)

NSColor.clear.setFill()
canvasRect.fill()

let backgroundRect = canvasRect.insetBy(dx: 18, dy: 18)
let backgroundPath = NSBezierPath(roundedRect: backgroundRect, xRadius: 96, yRadius: 96)
let backgroundGradient = NSGradient(
    colors: [
        color(0x2f160f),
        color(0x26120d),
        color(0x1b0c09),
    ]
)!
backgroundGradient.draw(in: backgroundPath, angle: 270)

let vignetteGradient = NSGradient(
    starting: color(0xffa874, alpha: 0.22),
    ending: color(0x2a140e, alpha: 0.0)
)!
vignetteGradient.draw(fromCenter: CGPoint(x: 290, y: 780), radius: 80, toCenter: CGPoint(x: 512, y: 512), radius: 620, options: [])

color(0xffe4d8, alpha: 0.9).setStroke()
backgroundPath.lineWidth = 4
backgroundPath.stroke()

let accent = color(0xff9b63)
let accentSoft = color(0xffb287, alpha: 0.95)
let detailStroke = color(0xffc9ac, alpha: 0.35)
let textColor = color(0xffdfcf, alpha: 0.98)

let frameRect = CGRect(x: 152, y: 150, width: 720, height: 720)
let framePath = NSBezierPath(roundedRect: frameRect, xRadius: 48, yRadius: 48)
framePath.lineWidth = 18
accent.setStroke()
framePath.stroke()

let gridRect = CGRect(x: 218, y: 230, width: 588, height: 588)
let lowerPanelRect = CGRect(
    x: frameRect.minX + 1,
    y: frameRect.minY + 1,
    width: frameRect.width - 2,
    height: gridRect.minY - frameRect.minY + 14
)
let lowerPanelPath = NSBezierPath(rect: lowerPanelRect)
accent.withAlphaComponent(0.18).setFill()
lowerPanelPath.fill()

let connector = NSBezierPath()
connector.lineWidth = 18
connector.lineJoinStyle = .round
connector.lineCapStyle = .round
connector.move(to: CGPoint(x: 430, y: gridRect.minY))
connector.line(to: CGPoint(x: 430, y: 182))
connector.line(to: CGPoint(x: 470, y: 182))
connector.line(to: CGPoint(x: 470, y: 150))
connector.line(to: CGPoint(x: 554, y: 150))
connector.line(to: CGPoint(x: 554, y: 182))
connector.line(to: CGPoint(x: 594, y: 182))
connector.line(to: CGPoint(x: 594, y: gridRect.minY))
accent.setStroke()
connector.stroke()

let gridOutline = NSBezierPath(rect: gridRect)
gridOutline.lineWidth = 12
detailStroke.setStroke()
gridOutline.stroke()

let labels = [
    ["80", "443", "3000", "5173"],
    ["22", "53", "110", "123"],
    ["3306", "5432", "6379", "8080"],
    ["9000", "9090", "27017", "6378"],
]

let cellWidth = gridRect.width / 4.0
let cellHeight = gridRect.height / 4.0

for row in 0..<4 {
    for column in 0..<4 {
        let cellRect = CGRect(
            x: gridRect.minX + CGFloat(column) * cellWidth,
            y: gridRect.maxY - CGFloat(row + 1) * cellHeight,
            width: cellWidth,
            height: cellHeight
        )
        drawPortCell(rect: cellRect, label: labels[row][column], strokeColor: accentSoft, textColor: textColor)
    }
}

NSGraphicsContext.restoreGraphicsState()

let outputURL = URL(fileURLWithPath: outputPath)
guard let pngData = bitmap.representation(using: .png, properties: [:]) else {
    fatalError("Failed to encode PNG data.")
}

try pngData.write(to: outputURL)
