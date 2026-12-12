import SwiftUI
import UIKit

/**
 * An opening's initial, set as the web's adaptive initial sets it. A painted capital two lines deep
 * stands beside the text as it wraps; a short responsory, or prose that fits on its line, takes a
 * smaller capital raised on that line; a psalm keeps its full capital, raised over a single line
 * (elevated), and may break after its mediant rather than leave a stub of a second line (divided).
 * Hymns and the Marian antiphon always drop.
 */
struct Initial: Equatable {
    /// How an opening chooses its setting.
    enum Adapt: Equatable {
        /// Always raised: a short responsory.
        case raised
        /// Raised if the opening then fits its line, else dropped: a chapter, a collect.
        case prose
        /// Dropped, elevated or divided: a psalm or canticle.
        case psalm
        /// Always dropped: a hymn, the Marian antiphon.
        case dropped
    }

    let letter: String
    /// Two lines deep, as CSS `initial-letter: 2` sizes it: its cap height spans a line pitch and the text's cap height.
    let deep: UIFont
    /// A raised capital as a letter of its line (`.initial-raised`): its face, the brush's edge, the space after it.
    let raised: NSAttributedString
    /// Where a deep capital's glyph starts from the measure's edge: its ink at the margin, moved by its hang.
    let left: CGFloat
    /// How far a deep capital's baseline stands below the first line's: its ink top meets that line's cap height.
    let drop: CGFloat
    /// Where the lines beside a deep capital start: past its ink and its gap.
    let edge: CGFloat
    /// How far the first line's opening word moves from where its line starts.
    let tuck: CGFloat
    /// The lines beside a deep capital: two, or three past a descending tail.
    let rows: Int
    let adapt: Adapt
    /// The gilding's flat ochre, which veils and brightens with the season.
    let color: UIColor
}

/**
 * A block's text as the web sets it: every line box exactly `line` tall with the glyphs centred
 * in it (CSS half-leading), hanging indents, tab-set gutters for verse numbers and sigils, and
 * the painted initial with the text running beside it.
 */
struct ProseSpec: Equatable {
    var text: NSAttributedString
    /// The block's face: its metrics seat the baseline in each line box.
    var font: UIFont
    var line: CGFloat
    var alignment: NSTextAlignment = .left
    /// The indent of each paragraph's first line, and of the lines that run on (a hanging indent).
    var firstIndent: CGFloat = 0
    var restIndent: CGFloat = 0
    /// Whether `restIndent` is the text's own edge (a verse, prose), every line after an initial's
    /// first starting there, rather than a hang beneath a line's own start (a hymn's, a chant's).
    var restIsEdge = false
    var tabs: [NSTextTab] = []
    var initial: Initial?
    /// How far the block reaches into the margin before its measure, for a sigil hung there ("All:").
    var hang: CGFloat = 0
}

/// A spec laid out at one width: its line fragments, and where the initial stands.
final class ProseLayout: NSObject, NSLayoutManagerDelegate {
    let spec: ProseSpec
    let width: CGFloat
    private let storage = NSTextStorage()
    private let manager = NSLayoutManager()
    private let container: NSTextContainer
    /// The baseline's depth in each line box: the glyphs' ascent and descent centred in it.
    private let baseline: CGFloat
    private(set) var height: CGFloat = 0
    private(set) var usedWidth: CGFloat = 0
    /// Space above the first line, for a raised initial that stands taller than it.
    private var top: CGFloat = 0
    /// Where the initial's baseline starts, in the view.
    private var capOrigin: CGPoint?
    private var capFont: UIFont?

    init(spec: ProseSpec, width: CGFloat) {
        self.spec = spec
        self.width = max(1, width)
        container = NSTextContainer(size: CGSize(width: max(1, width), height: .greatestFiniteMagnitude))
        let font = spec.font
        baseline = (spec.line - (font.ascender - font.descender)) / 2 + font.ascender
        super.init()
        container.lineFragmentPadding = 0
        manager.delegate = self
        manager.usesFontLeading = false
        manager.addTextContainer(container)
        storage.addLayoutManager(manager)
        guard let initial = spec.initial else {
            set(first: spec.firstIndent, rest: spec.restIndent)
            measure()
            return
        }
        // A line beside a dropped capital starts with its word, as CSS drops a space at a line's start
        // (after a lone O); a raised capital keeps the space, sharing its line.
        let lead = spec.text.string.prefix { $0.isWhitespace }.utf16.count
        let body = spec.text.attributedSubstring(from: NSRange(location: lead, length: spec.text.length - lead))
        let divided = ProseLayout.divideAtMediant(body)
        switch initial.adapt {
        case .raised:
            raise(initial)
        case .prose:
            if raise(initial).count > 1 { drop(initial, body) }
        case .dropped:
            drop(initial, body)
        case .psalm:
            let natural = drop(initial, body)
            if natural.count < 2 {
                // Raising can widen the line past the measure: two whole half-verses beside a dropped
                // capital are then better than a new short tail.
                if elevate(initial, body).count > 1, let divided, drop(initial, divided).count != 2 {
                    elevate(initial, body)
                }
            } else if let divided, natural.count == 2, natural[1].words <= 2, natural[1].width < natural[0].width * 0.3 {
                // A one- or two-word tail under less than 30% of the first line: break at the mediant
                // instead, if that keeps two lines and clearly balances them.
                let rows = drop(initial, divided)
                if !(rows.count == 2 && ProseLayout.balance(rows) > ProseLayout.balance(natural) + 0.15) {
                    drop(initial, body)
                }
            }
        }
        measure()
    }

    /// One line of a setting: how wide its words run, and how many there are.
    private struct Row {
        let width: CGFloat
        let words: Int
    }

    /// Sets `text` beside a dropped capital: two lines (three past a descending tail), the remainder
    /// running on at the text edge. As beside the web's float, a line never starts short of the text's
    /// own edge, and the first line's opening word moves by the capital's tuck from where its line starts.
    /// TextKit adds a line's indent to where an exclusion leaves off. Where the rest indent is the
    /// text's edge, every line after the first (a wrap, or a line after a break) is indented by it, and
    /// the exclusion beside the capital stops that much short, so they all start at the capital's edge;
    /// where it is a hang, a line after a break starts at the edge and its wraps hang past it.
    @discardableResult
    private func drop(_ initial: Initial, _ text: NSAttributedString) -> [Row] {
        let second = max(initial.edge, spec.restIndent)
        let first = max(0, second + initial.tuck)
        let indent = spec.restIsEdge ? spec.restIndent : 0
        container.exclusionPaths = [
            UIBezierPath(rect: CGRect(x: 0, y: 0, width: first, height: spec.line - 0.5)),
            UIBezierPath(rect: CGRect(x: 0, y: spec.line, width: second - indent, height: spec.line * CGFloat(initial.rows - 1) - 0.5)),
        ]
        top = 0
        set(first: 0, rest: spec.restIndent, later: indent, text: text)
        capOrigin = CGPoint(x: initial.left, y: (lines().first?.minY ?? 0) + baseline + initial.drop)
        capFont = initial.deep
        return rows()
    }

    /// Sets `text` on one line under its full capital, raised into a line pitch above it: the
    /// capital's ink top meets that empty line's cap height, its foot the text's baseline, and the
    /// text starts at its lower contour, untucked.
    @discardableResult
    private func elevate(_ initial: Initial, _ text: NSAttributedString) -> [Row] {
        container.exclusionPaths = []
        top = spec.line
        set(first: max(initial.edge, spec.restIndent), rest: spec.restIndent, text: text)
        capOrigin = CGPoint(x: initial.left, y: baseline + initial.drop)
        capFont = initial.deep
        return rows()
    }

    /// Sets the capital raised as a letter of the first line, its line's height unchanged.
    @discardableResult
    private func raise(_ initial: Initial) -> [Row] {
        container.exclusionPaths = []
        top = 0
        let text = NSMutableAttributedString(attributedString: initial.raised)
        text.append(spec.text)
        set(first: spec.firstIndent, rest: spec.restIndent, text: text)
        capOrigin = nil
        capFont = nil
        return rows()
    }

    private func rows() -> [Row] {
        var out: [Row] = []
        let glyphs = manager.glyphRange(for: container)
        manager.enumerateLineFragments(forGlyphRange: glyphs) { _, used, _, range, _ in
            let chars = self.manager.characterRange(forGlyphRange: range, actualGlyphRange: nil)
            let words = (self.storage.string as NSString).substring(with: chars).split(whereSeparator: \.isWhitespace).count
            out.append(Row(width: used.width, words: words))
        }
        return out
    }

    /// How evenly a two-line setting fills its lines: the shorter over the longer.
    private static func balance(_ rows: [Row]) -> CGFloat {
        guard rows.count == 2, let wide = rows.map(\.width).max(), wide > 0 else { return 0 }
        return rows.map(\.width).min()! / wide
    }

    /// The opening with a break after its mediant (the web's `.initial-divided`), if it has one. A
    /// posture cue at the mediant ("Sit.") ends the first line with it rather than opening the
    /// second beside the initial, where it read as the first word of the half-verse.
    private static func divideAtMediant(_ text: NSAttributedString) -> NSAttributedString? {
        let s = text.string as NSString
        let at = s.range(of: "*")
        guard at.location != NSNotFound else { return nil }
        var head = at.location + at.length
        let space = (String(s.substring(from: head).prefix { $0.isWhitespace }) as NSString).length
        var cue = NSRange(location: NSNotFound, length: 0)
        if head + space < text.length, text.attribute(.posture, at: head + space, effectiveRange: &cue) != nil, cue.location == head + space {
            head = cue.location + cue.length
        }
        let tail = s.substring(from: head)
        let skip = (String(tail.prefix { $0.isWhitespace }) as NSString).length
        let out = NSMutableAttributedString(attributedString: text.attributedSubstring(from: NSRange(location: 0, length: head)))
        out.append(NSAttributedString(string: "\n", attributes: text.attributes(at: at.location, effectiveRange: nil)))
        out.append(text.attributedSubstring(from: NSRange(location: head + skip, length: text.length - head - skip)))
        return out
    }

    /// Sets the paragraph style: `first` opens the text, `later` (`first` unless given) each paragraph after it.
    private func set(first: CGFloat, rest: CGFloat, later: CGFloat? = nil, text source: NSAttributedString? = nil) {
        let text = NSMutableAttributedString(attributedString: source ?? spec.text)
        func style(_ head: CGFloat) -> NSParagraphStyle {
            let style = NSMutableParagraphStyle()
            style.alignment = spec.alignment
            style.firstLineHeadIndent = head
            style.headIndent = rest
            style.minimumLineHeight = spec.line
            style.maximumLineHeight = spec.line
            style.lineBreakMode = .byWordWrapping
            style.tabStops = spec.tabs
            style.defaultTabInterval = 0
            return style
        }
        let whole = NSRange(location: 0, length: text.length)
        text.addAttribute(.paragraphStyle, value: style(first), range: whole)
        if let later, later != first {
            let opening = (text.string as NSString).paragraphRange(for: NSRange(location: 0, length: 0))
            let after = NSRange(location: opening.upperBound, length: text.length - opening.upperBound)
            if after.length > 0 { text.addAttribute(.paragraphStyle, value: style(later), range: after) }
        }
        storage.setAttributedString(text)
    }

    /// The line fragments, top to bottom.
    private func lines() -> [CGRect] {
        var out: [CGRect] = []
        let glyphs = manager.glyphRange(for: container)
        manager.enumerateLineFragments(forGlyphRange: glyphs) { rect, _, _, _, _ in out.append(rect) }
        return out
    }

    private func measure() {
        let fragments = lines()
        height = top + (fragments.last?.maxY ?? 0)
        var used: CGFloat = 0
        let glyphs = manager.glyphRange(for: container)
        manager.enumerateLineFragments(forGlyphRange: glyphs) { _, usedRect, _, _, _ in used = max(used, usedRect.maxX) }
        usedWidth = used.rounded(.up)
    }

    /// Where each line's first glyph stands, top to bottom.
    var lineStarts: [CGFloat] {
        var out: [CGFloat] = []
        let glyphs = manager.glyphRange(for: container)
        manager.enumerateLineFragments(forGlyphRange: glyphs) { rect, _, _, range, _ in
            out.append(rect.minX + self.manager.location(forGlyphAt: range.location).x)
        }
        return out
    }

    /// The width a string sets in a face.
    static func advance(_ s: String, _ font: UIFont) -> CGFloat {
        let line = CTLineCreateWithAttributedString(NSAttributedString(string: s, attributes: [.font: font]))
        return CGFloat(CTLineGetTypographicBounds(line, nil, nil, nil))
    }

    // Every line box exactly `line` tall, its baseline where CSS's half-leading puts it.
    func layoutManager(
        _ layoutManager: NSLayoutManager,
        shouldSetLineFragmentRect lineFragmentRect: UnsafeMutablePointer<CGRect>,
        lineFragmentUsedRect: UnsafeMutablePointer<CGRect>,
        baselineOffset: UnsafeMutablePointer<CGFloat>,
        in textContainer: NSTextContainer,
        forGlyphRange glyphRange: NSRange
    ) -> Bool {
        lineFragmentRect.pointee.size.height = spec.line
        lineFragmentUsedRect.pointee.size.height = spec.line
        baselineOffset.pointee = baseline
        return true
    }

    /// A glossed rubric term ("secretly"): its note, its ink, and its box on each line it runs over.
    struct GlossTerm {
        let note: GlossNote
        let color: UIColor
        let illuminatedInk: UIColor?
        let rects: [CGRect]
    }

    /// The text's glossed terms, in order, their boxes in the view.
    lazy var glossTerms: [GlossTerm] = {
        var out: [GlossTerm] = []
        storage.enumerateAttribute(.gloss, in: NSRange(location: 0, length: storage.length)) { value, range, _ in
            guard let note = value as? GlossNote else { return }
            let color = storage.attribute(.foregroundColor, at: range.location, effectiveRange: nil) as? UIColor ?? .label
            let glyphs = manager.glyphRange(forCharacterRange: range, actualCharacterRange: nil)
            var rects: [CGRect] = []
            manager.enumerateEnclosingRects(forGlyphRange: glyphs, withinSelectedGlyphRange: NSRange(location: NSNotFound, length: 0), in: container) { r, _ in
                rects.append(r.offsetBy(dx: 0, dy: self.top))
            }
            let ink = storage.attribute(.illuminatedInk, at: range.location, effectiveRange: nil) as? UIColor
            out.append(GlossTerm(note: note, color: color, illuminatedInk: ink, rects: rects))
        }
        return out
    }()

    func draw(in ctx: CGContext, openGloss: Int? = nil) {
        let glyphs = manager.glyphRange(for: container)
        manager.drawBackground(forGlyphRange: glyphs, at: CGPoint(x: 0, y: top))
        manager.drawGlyphs(forGlyphRange: glyphs, at: CGPoint(x: 0, y: top))
        // Each underlined rubric term's hairline in its own red at 40%, solid while its note is
        // open, 0.24em under the baseline (the web's `.gloss-term`). Quiet structural glosses
        // (`Ant.`, `(63)`, `Chapter`, `Preces`, `Suffrage`) carry no underline at rest.
        let rise = spec.font.pointSize * 0.24
        for (i, term) in glossTerms.enumerated() {
            if let ink = term.illuminatedInk, let r = term.rects.first {
                let font = spec.font.withSize(spec.font.pointSize * CGFloat(illuminatedInitialSize()))
                let width = ("O" as NSString).size(withAttributes: [.font: font]).width
                let origin = CGPoint(x: r.midX - width / 2, y: r.minY + baseline)
                ProseLayout.paint("O", font, at: origin, color: ink, in: ctx)
            }
            if term.note.quiet { continue }
            ctx.setFillColor(term.color.withAlphaComponent(i == openGloss ? 1 : 0.4).cgColor)
            for r in term.rects {
                let y = r.minY + baseline + rise
                ctx.fill(CGRect(x: r.minX, y: y - 0.5, width: r.width, height: 1))
            }
        }
        guard let initial = spec.initial, let origin = capOrigin, let font = capFont else { return }
        ProseLayout.paint(initial.letter, font, at: origin, color: initial.color, in: ctx)
    }

    /**
     * Draws `letter` flat in `color`, as a painter laid it, its baseline at `origin`, with a hint of
     * the brush's edge a point below it (the web's 1px text-shadow at 30%).
     */
    static func paint(_ letter: String, _ font: UIFont, at origin: CGPoint, color: UIColor, in ctx: CGContext) {
        let line = CTLineCreateWithAttributedString(NSAttributedString(string: letter, attributes: [.font: font]))
        let outline = CGMutablePath()
        for run in CTLineGetGlyphRuns(line) as! [CTRun] {
            let attributes = CTRunGetAttributes(run) as NSDictionary
            guard let runFont = attributes[kCTFontAttributeName as String] else { continue }
            let ctFont = runFont as! CTFont
            let count = CTRunGetGlyphCount(run)
            var glyphs = [CGGlyph](repeating: 0, count: count)
            var positions = [CGPoint](repeating: .zero, count: count)
            CTRunGetGlyphs(run, CFRange(location: 0, length: count), &glyphs)
            CTRunGetPositions(run, CFRange(location: 0, length: count), &positions)
            for i in 0..<count {
                guard let glyph = CTFontCreatePathForGlyph(ctFont, glyphs[i], nil) else { continue }
                // Core Text draws upward from the baseline; the view counts down from its top.
                let t = CGAffineTransform(translationX: origin.x + positions[i].x, y: origin.y).scaledBy(x: 1, y: -1)
                outline.addPath(glyph, transform: t)
            }
        }
        let shadow = CGMutablePath()
        shadow.addPath(outline, transform: CGAffineTransform(translationX: 0, y: 1))
        ctx.saveGState()
        ctx.addPath(shadow)
        ctx.setFillColor(color.withAlphaComponent(0.3).cgColor)
        ctx.fillPath()
        ctx.addPath(outline)
        ctx.setFillColor(color.cgColor)
        ctx.fillPath()
        ctx.restoreGState()
    }
}

/// The view that draws a laid-out spec, keeping the last layout for its width.
final class ProseView: UIView, UIGestureRecognizerDelegate {
    var spec: ProseSpec? {
        didSet { if spec != oldValue { setNeedsDisplay() } }
    }

    /// The glossed term whose note is open, by its order in the text.
    var openGloss: Int? {
        didSet { if openGloss != oldValue { setNeedsDisplay() } }
    }

    /// A tap on a glossed term, with its box in the view on the line it starts.
    var onGloss: ((Int, CGRect) -> Void)?

    private var cache: ProseLayout?
    private var glossTap: UITapGestureRecognizer!

    override init(frame: CGRect) {
        super.init(frame: frame)
        isOpaque = false
        backgroundColor = .clear
        contentMode = .redraw
        // All Palette inks are 8-bit sRGB; pin the layer backing store so CoreAnimation never
        // switches between RGBA8Uint and wide-gamut RGBA16Float on Display P3 screens (#1052).
        layer.contentsFormat = .RGBA8Uint
        isAccessibilityElement = true
        glossTap = UITapGestureRecognizer(target: self, action: #selector(tapped(_:)))
        glossTap.delegate = self
        addGestureRecognizer(glossTap)
    }

    /// Squared distance from `point` to the nearest edge of `rect` (0 when `point` lies inside).
    private static func distanceSquared(_ rect: CGRect, to point: CGPoint) -> CGFloat {
        let dx = point.x < rect.minX ? rect.minX - point.x : (point.x > rect.maxX ? point.x - rect.maxX : 0)
        let dy = point.y < rect.minY ? rect.minY - point.y : (point.y > rect.maxY ? point.y - rect.maxY : 0)
        return dx * dx + dy * dy
    }

    /// The glossed term under `point`, with a finger's slop about one word of rubric type.
    /// When two terms sit side by side (e.g. `Ant.` and a Great Antiphon's illuminated `O`),
    /// picks the term whose uninflated box is nearest `point`.
    func gloss(at point: CGPoint) -> (Int, CGRect)? {
        guard let spec else { return nil }
        var best: (index: Int, rect: CGRect, dist: CGFloat)?
        for (i, term) in layout(spec, width: bounds.width).glossTerms.enumerated() {
            for r in term.rects where r.insetBy(dx: -8, dy: -10).contains(point) {
                let d = ProseView.distanceSquared(r, to: point)
                if best == nil || d < best!.dist {
                    best = (i, term.rects.first ?? r, d)
                }
            }
        }
        return best.map { ($0.index, $0.rect) }
    }

    // Single-line glossed blocks (e.g. an announced Great O Antiphon) gain modest vertical touch
    // reach without encroaching on the heading or psalm label beside them.
    override func point(inside point: CGPoint, with event: UIEvent?) -> Bool {
        if super.point(inside: point, with: event) { return true }
        return onGloss != nil && bounds.insetBy(dx: 0, dy: -4).contains(point) && gloss(at: point) != nil
    }

    // Only a tap on a term is this view's; any other touch goes on to the page. UIKit asks the
    // touched view about its ancestors' recognizers too (the page's scroll), so those keep the
    // default answer.
    override func gestureRecognizerShouldBegin(_ recognizer: UIGestureRecognizer) -> Bool {
        guard recognizer === glossTap else { return super.gestureRecognizerShouldBegin(recognizer) }
        return gloss(at: recognizer.location(in: self)) != nil
    }

    @objc private func tapped(_ recognizer: UITapGestureRecognizer) {
        guard let hit = gloss(at: recognizer.location(in: self)) else { return }
        onGloss?(hit.0, hit.1)
    }

    /// VoiceOver opens a term's note from the block's actions, as the drawn hairline is for the eye.
    func updateGlossActions() {
        guard let spec, bounds.width > 0 else {
            accessibilityCustomActions = nil
            return
        }
        let terms = layout(spec, width: bounds.width).glossTerms
        accessibilityCustomActions = terms.isEmpty ? nil : terms.enumerated().map { i, term in
            UIAccessibilityCustomAction(name: "Explain “\(term.note.title)”") { [weak self] _ in
                self?.onGloss?(i, term.rects.first ?? .zero)
                return true
            }
        }
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        updateGlossActions()
    }

    required init?(coder: NSCoder) { fatalError("not used") }

    func layout(_ spec: ProseSpec, width: CGFloat) -> ProseLayout {
        if let cache, cache.width == width, cache.spec == spec { return cache }
        let layout = ProseLayout(spec: spec, width: width)
        cache = layout
        return layout
    }

    override func draw(_ rect: CGRect) {
        guard let spec, let ctx = UIGraphicsGetCurrentContext() else { return }
        layout(spec, width: bounds.width).draw(in: ctx, openGloss: openGloss)
    }
}

/// A spec set on the page; `spoken` is what VoiceOver says for it.
struct Prose: UIViewRepresentable {
    let spec: ProseSpec
    var spoken: String?
    var header = false
    /// A rubric's open glossed term, and what a tap on a term does.
    var openGloss: Int?
    var onGloss: ((Int, CGRect) -> Void)?

    func makeUIView(context: Context) -> ProseView { ProseView() }

    func updateUIView(_ view: ProseView, context: Context) {
        view.spec = spec
        view.openGloss = openGloss
        view.onGloss = onGloss
        view.accessibilityLabel = spoken ?? spec.text.string
        view.accessibilityTraits = header ? [.staticText, .header] : .staticText
        view.updateGlossActions()
    }

    func sizeThatFits(_ proposal: ProposedViewSize, uiView: ProseView, context: Context) -> CGSize? {
        let proposed = proposal.width.flatMap { $0.isFinite ? $0 : nil }
        let layout = uiView.layout(spec, width: proposed ?? 10_000)
        return CGSize(width: proposed ?? layout.usedWidth, height: layout.height)
    }
}
