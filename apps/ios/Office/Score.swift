import CoreText
import Neuma
import SwiftUI
import UIKit

/// Staff spaces per lyric em: neuma's default lyric size, as the web's render-html/src/chant.rs.
private let lyricSpaces: Float = 2.45

/**
 * A chant score (a `.score` block, with the Chant setting on): neuma engraves its GABC at the
 * column's width with its lyrics at the hymn's text size, as the web's chant.js lays it out at its
 * column's, and the staff takes a tint of the theme's lining, as the web's `.chant-score` does. The
 * score keeps to the hymn's measure, as the web's `.hymn-verses`. The opening score carries its
 * mode's figure over the initial, which neuma engraves in capitals,
 * and a whole hymn's stanzas after the first carry their number (the marker), in the rubric's red
 * above the score.
 */
struct ScoreRow: View {
    let block: BlockView
    @Environment(\.palette) private var p
    @Environment(\.ornament) private var o
    @Environment(\.metrics) private var m
    @Environment(\.scoreColumn) private var column
    @State private var width: CGFloat = 0

    var body: some View {
        let lyric = Float(Scale.verse.size * m.type)
        // The row's width as laid out; before that, the column its list gives it, so the row has its
        // height on its first pass and nothing under it moves when it is engraved (a lazy list lays a
        // row out as it is scrolled to).
        let width = self.width > 0 ? self.width : column > 0 ? min(column, m.px(hymnMax)) : 0
        let page = width > 0
            ? Engraving.page(block.score, initial: block.dropCap, phrases: block.phrases, width: Float(width.rounded(.down)), lyric: lyric)
            : nil
        // A custos may reach past the measure: the whole score is fitted to the column.
        let fit = page.map { $0.width > Float(width) ? width / CGFloat($0.width) : 1 } ?? 1
        Canvas { context, _ in
            context.scaleBy(x: fit, y: fit)
            if let page { draw(page, in: &context, fit: fit * displayScale) }
        }
        .frame(maxWidth: .infinity)
        .frame(height: page.map { CGFloat($0.height) * fit } ?? 0)
        .onGeometryChange(for: CGFloat.self) { $0.size.width } action: { self.width = $0 }
        .overlay(alignment: .topLeading) {
            if !block.marker.isEmpty {
                let staffTop = page?.firstStaffTop.map { CGFloat($0) * fit } ?? normalStaffTop * CGFloat(lyric)
                let rise = (normalStaffTop + numberAbove) * CGFloat(lyric) - staffTop
                Text(block.marker).font(Font(garamond(Scale.verse.size * 0.85 * m.type))).foregroundStyle(p.rubric)
                    .fixedSize()
                    .alignmentGuide(.top) { $0[.firstTextBaseline] + rise }
            }
        }
        // A numbered stanza takes a band above it for its number, clear of the last stanza's words
        // (the web's `.chant-stanza` margin).
        .padding(.top, block.marker.isEmpty ? 0 : Scale.verse.size * numberBand * m.type)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(spoken(block))
        .frame(maxWidth: m.px(hymnMax))
        .frame(maxWidth: .infinity)
    }

    @Environment(\.displayScale) private var displayScale

    /// neuma's display list in the theme's inks: glyphs and rectangles, then lyrics in EB Garamond with ligatures off,
    /// the initial in the painted caps' ink as every dropped initial is (muted in a bare hour). Drawn at `fit` device pixels to its unit: staff and ledger lines are
    /// snapped to whole pixels, so every line of a staff is as crisp and as heavy as the others.
    private func draw(_ page: Neuma.Page, in context: inout GraphicsContext, fit: CGFloat) {
        // The web's --chant-* tokens (style.css): neumes in the text's ink, staves a tint of the
        // lining (fainter on a night ground).
        let (note, staff) = (p.text, mix(p.lining, p.bg, p.dark ? 0.62 : 0.82))
        func ink(_ role: Ink) -> Color { role == .staff || role == .ledger ? staff : note }
        for item in page.items {
            switch item {
            case let .glyph(glyph, x, y, scale, role, _):
                guard let path = Engraving.outline(glyph) else { continue }
                var g = context
                g.translateBy(x: CGFloat(x), y: CGFloat(y))
                g.scaleBy(x: CGFloat(scale), y: CGFloat(scale))
                g.fill(path, with: .color(ink(role)))
            case let .rect(x, y, w, h, role, _):
                var (top, height) = (CGFloat(y), CGFloat(h))
                if role == .staff || role == .ledger, fit > 0 {
                    top = (top * fit).rounded() / fit
                    height = max(1, (height * fit).rounded()) / fit
                }
                context.fill(Path(CGRect(x: CGFloat(x), y: top, width: CGFloat(w), height: height)), with: .color(ink(role)))
            case let .text(x, baseline, size, runs, role, _):
                let line = NSMutableAttributedString()
                for run in runs {
                    var attributes: [NSAttributedString.Key: Any] = [
                        .font: garamond(CGFloat(size), italic: run.italic, smallCaps: run.smallCaps),
                        .ligature: 0,
                        .foregroundColor: UIColor(role == .initial ? o.cap ?? o.flat : run.rubric || role == .rubric || role == .annotation ? p.rubric : p.text),
                    ]
                    if run.underline { attributes[.underlineStyle] = NSUnderlineStyle.single.rawValue }
                    line.append(NSAttributedString(string: run.text, attributes: attributes))
                }
                context.withCGContext { cg in
                    // Flip the CTM so Core Text draws both glyphs and underlines right-side up in SwiftUI's y-down canvas.
                    cg.saveGState()
                    cg.translateBy(x: CGFloat(x), y: CGFloat(baseline))
                    cg.scaleBy(x: 1, y: -1)
                    cg.textMatrix = .identity
                    cg.textPosition = .zero
                    CTLineDraw(CTLineCreateWithAttributedString(line), cg)
                    cg.restoreGState()
                }
            }
        }
    }
}

/// Scores engraved once per width and text size, and neuma's glyph outlines fetched once.
private enum Engraving {
    private static let lock = NSLock()
    private static var pages: [String: (page: Neuma.Page, used: UInt64)] = [:]
    private static var clock: UInt64 = 0
    private static var outlines: [Int32: Path] = [:]

    /// The score laid out `width` points wide with its lyrics `lyric` points high; the first stanza alone takes the
    /// initial, and a hymn's phrases each take a staff.
    static func page(_ gabc: String, initial: Bool, phrases: Bool, width: Float, lyric: Float) -> Neuma.Page {
        let key = "\(initial) \(phrases) \(width) \(lyric)\n\(gabc)"
        lock.lock()
        defer { lock.unlock() }
        clock += 1
        if let entry = pages[key] {
            pages[key] = (entry.page, clock)
            return entry.page
        }
        // Each rotation, Split View resize or text size engraves anew; keep the cache from growing without end.
        if pages.count >= 64, let oldest = pages.min(by: { $0.value.used < $1.value.used }) {
            pages.removeValue(forKey: oldest.key)
        }
        // Set as the web sets it (`page_options` in render-html's chant.rs): lyrics measured in the app's
        // own Garamond (the table the core sets, `.custom`); a hyphen between every two syllables; the
        // initial half the Solesmes size and flush with the margin, the mode's figure over it; the lyrics
        // nearer their own staff than the next; the last staff ending at the final bar; and a hymn's
        // phrases each on a staff of their own.
        let options = ChantOptions(
            initial: initial ? 1 : 0, font: .custom, everyHyphen: true, initialScale: 0.5, initialMargin: 0,
            shortLastStaff: true, phraseLines: phrases, lyricDrop: 2.6, modeCase: .upper
        )
        let chant = Chant(gabc: gabc, options: options)
        let page = chant.layout(width: width, options: LayoutOptions(scale: lyric / lyricSpaces)).page()
        pages[key] = (page, clock)
        return page
    }

    static func outline(_ id: Int32) -> Path? {
        lock.lock()
        defer { lock.unlock() }
        if let path = outlines[id] { return path }
        guard let commands = glyphOutline(id: id)?.commands else { return nil }
        func point(_ x: Float, _ y: Float) -> CGPoint { CGPoint(x: CGFloat(x), y: CGFloat(y)) }
        var path = Path()
        for command in commands {
            switch command {
            case let .moveTo(x, y): path.move(to: point(x, y))
            case let .lineTo(x, y): path.addLine(to: point(x, y))
            case let .cubicTo(x1, y1, x2, y2, x, y):
                path.addCurve(to: point(x, y), control1: point(x1, y1), control2: point(x2, y2))
            case .close: path.closeSubpath()
            }
        }
        outlines[id] = path
        return path
    }
}

private struct ScoreColumnKey: EnvironmentKey { static let defaultValue: CGFloat = 0 }

extension EnvironmentValues {
    /// The width of the column a score row stands in, as the list that holds it knows it before the
    /// row is laid out; 0 where it is not known, and the row learns its width on its first pass.
    var scoreColumn: CGFloat {
        get { self[ScoreColumnKey.self] }
        set { self[ScoreColumnKey.self] = newValue }
    }
}

/// Te lucis stanza 2's first staff top in verse ems.
private let normalStaffTop: CGFloat = 0.877045

/**
 * How far a stanza's number stands above the score, in verse ems, when the staff starts
 * `normalStaffTop` down: the web's `.chant-stanza-number` box rises 1.1 of its own ems (0.85 of the
 * verse's) and, at line-height 1, holds its baseline at Garamond's 0.71em ascent. Its baseline
 * thus stands 0.877 + 0.3315 = 1.2085 verse ems above the first staff line at any staff top.
 */
private let numberAbove: CGFloat = 0.85 * (1.1 - 0.71)

/// The band above a numbered stanza's score for its number, in the verse's em (style.css's
/// `.chant-stanza`).
private let numberBand: CGFloat = 0.4
