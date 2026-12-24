import SwiftUI
import UIKit

/// The verse gutter (`--verse-gutter`, 1.8rem): verse numbers and ℣/℟ sit in it, text beyond it.
let verseGutter: CGFloat = 28.8

/// How far "All:" may hang into the page's margin (`.sigil-all`, 2.25rem less ℣'s 1.4rem).
private let allHang: CGFloat = 13.6

extension Metrics {
    /**
     * A step of the hour's rhythm (`render_blocks::Space`, as the web's `--space-*`) sized by the
     * prayer's body line as set, so the space between blocks grows with the reader's text,
     * Dynamic Type included.
     */
    func space(_ step: Space) -> CGFloat { CGFloat(spaceLines(space: step)) * Scale.body.line * type }
}

/**
 * How a page other than an hour sets the hour's blocks: their type at `size` times the hour's,
 * and prose (all but a hymn's or psalm's lines, which keep their own) at `leading` times its
 * size. A feast's texts are the web's `.feast-text .liturgical-block` (1.08rem/1.5, from 960px
 * 1.14rem/1.55) and About's opening its `.about-intro` (1.08rem/1.58, from 840px 1.14rem), where
 * the hour's body is 1.25rem.
 */
struct BlockSet: Equatable {
    var size: CGFloat = 1
    var leading: CGFloat?

    static let hour = BlockSet()

    static func feast(desk: Bool) -> BlockSet {
        desk ? BlockSet(size: 1.14 / 1.25, leading: 1.55) : BlockSet(size: 1.08 / 1.25, leading: 1.5)
    }

    static func aboutIntro(wide: Bool) -> BlockSet {
        BlockSet(size: (wide ? 1.14 : 1.08) / 1.25, leading: 1.58)
    }

    /// The page's measures with the blocks' type scaled.
    func scaled(_ m: Metrics) -> Metrics {
        var s = m
        s.type *= size
        return s
    }
}

private struct BlockSetKey: EnvironmentKey { static let defaultValue = BlockSet.hour }

extension EnvironmentValues {
    var blockSet: BlockSet {
        get { self[BlockSetKey.self] }
        set { self[BlockSetKey.self] = newValue }
    }
}

/// What a block is set in: its style, colour and alignment (the web's class for the same text).
private struct Setting {
    let style: TextStyle
    let color: KeyPath<Palette, Color>
    var alignment: NSTextAlignment = .left
}

private func setting(_ kind: BlockKind) -> Setting {
    switch kind {
    // The tituli, red ochre on the limewash and gilt on the Apse night, clear of the rubrics' red.
    case .heading: return Setting(style: Scale.heading, color: \.titulus, alignment: .center)
    case .commemorationHeading: return Setting(style: Scale.commemorationName, color: \.titulus, alignment: .center)
    case .itemLabel: return Setting(style: Scale.itemLabel, color: \.titulus, alignment: .center)
    case .latinTitle, .canticleSection: return Setting(style: Scale.bodyItalic, color: \.muted, alignment: .center)
    case .chapterRef, .scriptureRef: return Setting(style: Scale.reference, color: \.rubric, alignment: .center)
    case .rubric, .antiphonNote: return Setting(style: Scale.rubric, color: \.rubric)
    // Under an announcement, centred beneath its words.
    case .announcementNote: return Setting(style: Scale.rubric, color: \.rubric, alignment: .center)
    // A rubric among a hymn's stanzas, centred in its column.
    case .hymnRubric: return Setting(style: Scale.rubric, color: \.rubric, alignment: .center)
    case .speaker: return Setting(style: Scale.speaker, color: \.rubric)
    case .verse, .stanza, .gloriaPatri: return Setting(style: Scale.verse, color: \.text)
    default: return Setting(style: Scale.body, color: \.text)
    }
}

extension NSAttributedString.Key {
    /// Marks a posture cue's run, so a divided opening can keep the cue with its mediant.
    static let posture = NSAttributedString.Key("org.orthodoxwest.office.posture")
    /// Marks a glossed rubric term's run ("secretly") with its note, as the web's `.gloss-term`.
    static let gloss = NSAttributedString.Key("org.orthodoxwest.office.gloss")
    static let illuminatedInk = NSAttributedString.Key("org.orthodoxwest.office.illuminatedInk")
}

/// A rubric term's note (presentation::gloss), carried on its run; equal by its words, so a
/// spec compares equal across renders.
final class GlossNote: NSObject {
    let title: String
    let note: String
    let quiet: Bool
    let acrostic: AcrosticView?

    init(_ gloss: GlossView) {
        title = gloss.title
        note = gloss.note
        quiet = gloss.quiet
        acrostic = gloss.acrostic
    }

    override func isEqual(_ object: Any?) -> Bool {
        guard let other = object as? GlossNote else { return false }
        return title == other.title && note == other.note && quiet == other.quiet && acrostic == other.acrostic
    }

    override var hash: Int { title.hashValue ^ note.hashValue ^ quiet.hashValue ^ acrostic.hashValue }
}

/// A block's runs as styled text in `style`, each run in its web class's colour and face.
func runs(_ block: BlockView, _ style: TextStyle, color: Color, _ p: Palette, _ m: Metrics) -> NSMutableAttributedString {
    let k = m.type
    let size = style.size * k
    let base: [NSAttributedString.Key: Any] = [
        .font: style.uiFont(k),
        .kern: style.tracking * k,
        .foregroundColor: UIColor(color),
    ]
    let out = NSMutableAttributedString()
    for run in block.runs {
        var a = base
        switch run.style {
        case .plain, .break:
            break
        case .prayed:
            a[.foregroundColor] = UIColor(p.text)
        case .mediant:
            // The pointing asterisk is quiet, and lowered 0.25em to the line's optical middle, as the
            // web's `.mediant` (Garamond draws its asterisk high, as a footnote mark).
            a[.foregroundColor] = UIColor(p.muted)
            a[.baselineOffset] = -0.25 * size
        case .flex:
            // The flex † is quiet as the mediant is, on the line (the web's `.flex`).
            a[.foregroundColor] = UIColor(p.muted)
        case .secret:
            // Words not said aloud.
            a[.foregroundColor] = UIColor(p.unsaid)
        case .cross:
            a[.foregroundColor] = UIColor(p.rubric)
            a[.font] = crossUIFont(size * 0.8)
        case .latin:
            // Latin within a small-caps label is set in lower case italic and muted, as the web's `.psalm-incipit`.
            a[.font] = garamond(size, italic: true, smallCaps: false, lining: true)
            a[.kern] = 0.4 * k
            a[.foregroundColor] = UIColor(p.muted)
        case .kicker:
            // "Commemoration of", on its own line in the heading's small caps and tracking, as the
            // web's `.commemoration-kicker`; the name beneath stays in mixed case.
            a[.font] = garamond(size * 0.78, italic: style.italic, smallCaps: true, lining: style.lining, oldstyle: style.oldstyle)
            a[.foregroundColor] = UIColor(p.muted)
            a[.kern] = Scale.heading.tracking * k
        case .posture:
            a[.font] = garamond(size * 0.9, italic: style.italic, smallCaps: style.smallCaps, lining: style.lining, oldstyle: style.oldstyle)
            a[.foregroundColor] = UIColor(p.rubric)
            a[.posture] = true
        case .numeral:
            // A psalm's numbers ("66 (67)") out of its label's small caps, as the web's `.psalm-num`:
            // a small-cap "1" is a bare stem that reads as the section numeral "i".
            a[.font] = garamond(size * 0.9, italic: style.italic, smallCaps: false, lining: true)
            a[.kern] = 0.02 * size * 0.9
        case .hebrewNumeral:
            // The Hebrew number beside it, "(67)", muted and a little smaller, as `.psalm-heb`
            // (0.86 of the numeral's 0.9).
            a[.font] = garamond(size * 0.774, italic: style.italic, smallCaps: false, lining: true)
            a[.kern] = 0.02 * size * 0.774
            a[.foregroundColor] = UIColor(p.muted)
        case .illuminatedInitial:
            // Keep the ordinary advance. ProseLayout paints the larger O over it.
            a[.foregroundColor] = UIColor.clear
            a[.illuminatedInk] = UIColor(p.gold)
        }
        if let gloss = run.gloss { a[.gloss] = GlossNote(gloss) }
        out.append(NSAttributedString(string: run.text, attributes: a))
    }
    return out
}

private func isSpace(_ c: unichar) -> Bool {
    guard let s = Unicode.Scalar(c) else { return false }
    return CharacterSet.whitespacesAndNewlines.contains(s)
}

private func isLetter(_ c: unichar) -> Bool {
    guard let s = Unicode.Scalar(c) else { return false }
    return CharacterSet.letters.contains(s)
}

private func inWord(_ c: unichar) -> Bool {
    isLetter(c) || c == 0x27 || c == 0x2019 || c == 0x2D
}

/**
 * The opening letter and the text after it, with the small-caps transition applied: the rest of
 * the first word, or the next word after a lone O or I, as the eye leaves the capital. Only an
 * opening whose first run is ordinary spoken text takes an initial, or a psalm's whose opening
 * words go unsaid after its antiphon: the initial stays gilt, the words after it muted.
 */
func splitInitial(_ block: BlockView, _ text: NSAttributedString) -> (letter: String, rest: NSAttributedString)? {
    let lead = block.runs.first?.style
    guard lead == .plain || (lead == .secret && block.kind == .verse) else { return nil }
    let s = text.string as NSString
    var at = 0
    while at < s.length && isSpace(s.character(at: at)) { at += 1 }
    guard at < s.length, isLetter(s.character(at: at)) else { return nil }
    let letter = s.rangeOfComposedCharacterSequence(at: at)
    let after = NSMaxRange(letter)
    let rest = NSMutableAttributedString(attributedString: text.attributedSubstring(from: NSRange(location: after, length: s.length - after)))
    let r = rest.string as NSString
    func first(from: Int, _ test: (unichar) -> Bool) -> Int {
        var i = from
        while i < r.length && !test(r.character(at: i)) { i += 1 }
        return i
    }
    var start = 0
    var end = first(from: 0) { !inWord($0) }
    if end == 0 {
        start = first(from: 0) { !isSpace($0) }
        end = first(from: start) { !inWord($0) }
    }
    if end > start {
        let range = NSRange(location: start, length: end - start)
        rest.enumerateAttribute(.font, in: range) { value, sub, _ in
            guard let font = value as? UIFont else { return }
            rest.addAttribute(.font, value: garamond(font.pointSize, italic: font.fontName.contains("Italic"), smallCaps: true), range: sub)
            rest.addAttribute(.kern, value: font.pointSize * 0.04, range: sub)
        }
    }
    return (s.substring(with: letter), rest)
}

/**
 * The initial for an opening in `style`, painted in the gilding: two lines deep as the web's
 * `initial-letter: 2` sets it, fitted by its ink and the capital's optical profile (see
 * `render_blocks::initials`), or raised as a letter of its line.
 */
private func initial(_ letter: String, _ style: TextStyle, _ o: Ornament, _ m: Metrics, adapt: Initial.Adapt) -> Initial {
    let size = style.size * m.type
    let fit = initialFit(letter: letter)
    let em = size * CGFloat(initialSize(lineHeightEm: Float(style.line / style.size)))
    let deep = garamond(em)
    let ink = CTLineGetBoundsWithOptions(CTLineCreateWithAttributedString(NSAttributedString(string: letter, attributes: [.font: deep])), .useGlyphPathBounds)
    // The profiles are measured in the web's declared initial, not the size it is drawn at.
    let profile = size * CGFloat(initialProfileEm())
    let left = CGFloat(fit.hang) * profile
    // The capital's ink: the gilding, or a bare hour's muted ink.
    let paint = UIColor(o.cap ?? o.flat)
    // Raised: the brush's edge a point below (the web's 1px text-shadow at 30%), and the space after.
    let shadow = NSShadow()
    shadow.shadowOffset = CGSize(width: 0, height: 1)
    shadow.shadowBlurRadius = 0
    shadow.shadowColor = paint.withAlphaComponent(0.3)
    let raisedSize = size * CGFloat(raisedInitialSize())
    let raised = NSAttributedString(string: letter, attributes: [
        .font: garamond(raisedSize),
        .foregroundColor: paint,
        .shadow: shadow,
        .kern: CGFloat(raisedInitialGap()) * raisedSize + CGFloat(fit.raisedTuck) * size,
    ])
    return Initial(
        letter: letter,
        deep: deep,
        raised: raised,
        left: left - ink.minX,
        drop: ink.maxY - CGFloat(capHeight()) * size,
        edge: left + ink.width + CGFloat(fit.gap) * profile,
        tuck: CGFloat(fit.tuck) * size,
        rows: fit.depth > 0 ? 3 : 2,
        adapt: adapt,
        color: paint
    )
}

/// How a block is typeset: its text, face, measure and any initial, as the Android app's `Block`.
func proseSpec(_ block: BlockView, _ p: Palette, _ o: Ornament, _ m: Metrics, flushDropCap: Bool = false, leading: CGFloat? = nil) -> ProseSpec {
    let look = setting(block.kind)
    var style = look.style
    // A page's own leading for its prose; a hymn's and a psalm's lines keep theirs (`BlockSet`).
    if let leading, ![.stanza, .verse, .gloriaPatri].contains(block.kind) {
        style = style.sized(style.size, line: style.size * leading)
    }
    let color = p[keyPath: look.color]
    let font = style.uiFont(m)
    let line = style.line * m.type
    let text = runs(block, style, color: color, p, m)
    var spec = ProseSpec(text: text, font: font, line: line, alignment: look.alignment)
    let gutter = m.px(verseGutter)

    /// An opening with its initial, the lines after the capital running on at `textStart`.
    func opening(textStart: CGFloat, raised: Bool = false) -> ProseSpec {
        guard let split = splitInitial(block, text) else {
            var s = spec
            s.firstIndent = textStart
            s.restIndent = textStart
            return s
        }
        var s = spec
        s.text = split.rest
        s.restIndent = max(s.restIndent, textStart)
        // A hymn's or a chant's rest indent hangs a wrap beneath its line; elsewhere it is the text's edge.
        s.restIsEdge = !(block.kind == .stanza || block.kind == .chantLine)
        let adapt: Initial.Adapt
        switch block.kind {
        case .verse: adapt = .psalm
        case .stanza, .chantLine: adapt = .dropped
        default: adapt = raised ? .raised : .prose
        }
        s.initial = initial(split.letter, style, o, m, adapt: adapt)
        return s
    }

    func marked(_ marker: String, _ markerStyle: TextStyle, _ markerColor: Color) -> NSMutableAttributedString {
        NSMutableAttributedString(string: marker, attributes: [
            .font: markerStyle.uiFont(m),
            .kern: markerStyle.tracking * m.type,
            .foregroundColor: UIColor(markerColor),
        ])
    }

    switch block.kind {
    case .antiphon where block.marker.isEmpty:
        // The invitatory's repeats carry no "Ant.": each opens where "Ant." stands, out from the
        // strophes' edge, and a wrap hangs as the antiphon's does (the web's `.antiphon-repeat`).
        spec.restIndent = 21.6 * m.type
    case .antiphon, .announcedAntiphon:
        // Body antiphons hang left: the sigil opens the line, wrapped lines clear it. An announcement's
        // opening words stand centred over the psalm's label, as the web's `.antiphon-announce`.
        var sigil = Scale.body
        sigil.smallCaps = true
        sigil.tracking = 1.4
        let t = marked(block.marker, sigil, p.titulus)
        if let mg = block.markerGloss {
            t.addAttribute(.gloss, value: GlossNote(mg), range: NSRange(location: 0, length: t.length))
        }
        t.append(NSAttributedString(string: " ", attributes: [.font: font]))
        t.append(text)
        spec.text = t
        if block.kind == .announcedAntiphon {
            spec.alignment = .center
        } else {
            spec.restIndent = 21.6 * m.type
        }
    case .antiphonNote:
        // Under the antiphon's words, past its "Ant." (the antiphon's hanging indent).
        spec.firstIndent = 21.6 * m.type
        spec.restIndent = 21.6 * m.type
    case .verse:
        if block.dropCap { return opening(textStart: gutter) }
        spec.restIndent = gutter
        if block.marker.isEmpty {
            spec.firstIndent = gutter
        } else {
            // The number set right in the gutter, the verse from its edge.
            let t = NSMutableAttributedString(string: "\t", attributes: [.font: font])
            t.append(marked(block.marker, Scale.verseNumber, p.muted))
            t.append(NSAttributedString(string: "\t", attributes: [.font: font]))
            t.append(text)
            spec.text = t
            spec.tabs = [NSTextTab(textAlignment: .right, location: gutter - m.px(8)), NSTextTab(textAlignment: .left, location: gutter)]
        }
    case .gloriaPatri:
        // The Gloria Patri keeps the verses' edge; each line's wrap steps in (the web's `.source-line`, 1.1rem).
        spec.firstIndent = gutter
        spec.restIndent = gutter + 17.6 * m.type
    case .versicle, .response, .all:
        if block.dropCap { return opening(textStart: 0, raised: true) }
        if block.marker.isEmpty { break }
        // The sigil set right in its gutter; the gutter keeps its stop at any size. "All:" is
        // wider than ℣./℟. and hangs its extra width into the page's gutter, so its words keep
        // the edge the ℣/℟ lines' words share (the web's `.sigil-all`): the block reaches out
        // by `hang` and its stops move in by as much.
        let mark = marked(block.marker, Scale.body, p.rubric)
        let t = NSMutableAttributedString(string: "\t", attributes: [.font: font])
        t.append(mark)
        t.append(NSAttributedString(string: "\t", attributes: [.font: font]))
        t.append(text)
        spec.text = t
        let sigil = m.px(22.4)
        let width = CGFloat(CTLineGetTypographicBounds(CTLineCreateWithAttributedString(NSAttributedString(attributedString: mark)), nil, nil, nil))
        let hang = block.kind == .all ? min(m.px(allHang), max(0, width - sigil)) : 0
        let stop = max(sigil, width - hang) + hang
        spec.tabs = [NSTextTab(textAlignment: .right, location: stop), NSTextTab(textAlignment: .left, location: stop + m.px(6.4))]
        spec.restIndent = stop + m.px(6.4)
        spec.hang = hang
    case .blessing:
        // "Blessing." run in before its words in the rubrics' small red, as the Monastic Diurnal
        // prints it (p. 147), the words on the edge the ℣/℟ lines' words share (`.blessing-line`).
        let t = marked(block.marker, Scale.rubric, p.rubric)
        t.append(NSAttributedString(string: " ", attributes: [.font: font]))
        t.append(text)
        spec.text = t
        spec.firstIndent = gutter
        spec.restIndent = gutter
    case .stanza:
        // A wrapped line hangs beneath its own start (`.hymn-line`, 1.1rem).
        spec.restIndent = 17.6 * m.type
        if block.dropCap { return opening(textStart: 0) }
    case .paragraph:
        // A prose opening (a chapter, a collect, the Our Father) turns over below its initial at the
        // edge its ℟'s words share, the initial hung in the gutter, as a psalm's first verse does.
        if block.dropCap { return opening(textStart: flushDropCap ? 0 : gutter) }
    case .chantLine:
        // A sung line's wrap hangs beneath its own start (`.chant-line`, 1.2rem).
        spec.restIndent = 19.2 * m.type
        if block.dropCap { return opening(textStart: 0) }
    default:
        break
    }
    return spec
}

/// A psalm label's part (its title, or its Latin incipit) as a block of its own.
private func labelPart(_ block: BlockView, _ runs: ArraySlice<RunView>) -> BlockView {
    var part = block
    part.runs = Array(runs)
    return part
}

/// A heading block's level for the rotor, as the web tags it: a section's heading (a
/// commemoration's too) h2 under the hour's h1, a psalm's or canticle's label h3, a canticle's
/// part h4. Other blocks are no headings (`.unspecified`).
func headingLevel(_ kind: BlockKind) -> AccessibilityHeadingLevel {
    switch kind {
    case .heading, .commemorationHeading: return .h2
    case .itemLabel: return .h3
    case .canticleSection: return .h4
    default: return .unspecified
    }
}

extension View {
    /// A heading's level, leaving a block that is no heading as it is.
    @ViewBuilder func heading(_ level: AccessibilityHeadingLevel) -> some View {
        if level == .unspecified { self } else { accessibilityHeading(level) }
    }
}

/**
 * One block of a composed hour, styled after the web's classes for the same text. A hymn's
 * stanzas and rubrics are set in `column`, the width of the hymn's longest line (see `hymnColumns`).
 */
struct BlockRow: View {
    let block: BlockView
    var column: CGFloat?
    var flushDropCap: Bool = false
    @Environment(\.palette) private var p
    @Environment(\.ornament) private var o
    @Environment(\.metrics) private var page
    @Environment(\.blockSet) private var blockSet
    @Environment(\.readerActivity) private var readerActivity
    /// The page's measures, with the type as the page sets its blocks.
    private var m: Metrics { blockSet.scaled(page) }
    /// A rubric's glossed term whose note is open, and that term's box.
    @State private var openGloss: Int?
    @State private var glossRect: CGRect = .zero
    /// The last term opened, kept while its note closes so the card does not empty as it goes.
    @State private var shownGloss = 0

    var body: some View {
        if block.kind == .gap {
            // A source's blank line: its space is the block's own, above it.
            Color.clear.frame(height: 0).accessibilityHidden(true)
        } else if block.kind == .score {
            ScoreRow(block: block).environment(\.metrics, m)
        } else {
            let spec = proseSpec(block, p, o, m, flushDropCap: flushDropCap, leading: blockSet.leading)
            let glosses: [GlossView] = (block.markerGloss.map { [$0] } ?? []) + block.runs.compactMap(\.gloss)
            let tapGloss: ((Int, CGRect) -> Void)? = glosses.isEmpty ? nil : { i, rect in
                readerActivity()
                glossRect = rect
                if openGloss != i { shownGloss = i }
                openGloss = openGloss == i ? nil : i
            }
            let level = headingLevel(block.kind)
            let rawProse = Prose(
                spec: spec,
                spoken: spoken(block),
                header: level != .unspecified,
                openGloss: openGloss,
                onGloss: tapGloss
            )
            let popoverBinding = Binding(get: { openGloss != nil }, set: { if !$0 { openGloss = nil } })
            if block.kind == .itemLabel, let latin = block.runs.firstIndex(where: { $0.style == .latin }), latin > 0 {
                // A psalm's number and its Latin incipit share a line, a dot between them. When the
                // line cannot hold both, the incipit stands on its own line beneath and the dot goes
                // (the web's `.item-label.stacked`): a separator ending a line alone separates nothing.
                let title = labelPart(block, block.runs[..<(latin - 1)])
                let incipit = labelPart(block, block.runs[latin...])
                // The note hangs from the Prose that was tapped, whose box `glossRect` is measured in,
                // so its arrow points at the number however the label is centred.
                ViewThatFits(in: .horizontal) {
                    noted(rawProse.fixedSize(horizontal: true, vertical: false), glosses, popoverBinding)
                    VStack(spacing: 0) {
                        noted(Prose(spec: proseSpec(title, p, o, m, leading: blockSet.leading), openGloss: openGloss, onGloss: tapGloss), glosses, popoverBinding)
                        Prose(spec: proseSpec(incipit, p, o, m, leading: blockSet.leading))
                    }
                }
                .frame(maxWidth: .infinity)
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(spoken(block))
                .accessibilityAddTraits(.isHeader)
                .accessibilityHeading(.h3)
                .accessibilityActions {
                    ForEach(Array(glosses.enumerated()), id: \.offset) { i, g in
                        Button("Explain “\(g.title)”") {
                            tapGloss?(i, .zero)
                        }
                    }
                }
            } else if block.kind == .stanza || block.kind == .hymnRubric {
                // The hymn's column, centred: the rag balanced by an equal indent on the left,
                // as the web's fit-content `.hymn-verses`.
                rawProse.frame(maxWidth: column ?? .infinity).frame(maxWidth: .infinity)
            } else {
                // SwiftUI's accessibilityHeading does not cross a UIViewRepresentable boundary, so
                // heading blocks carry their VoiceOver element, level and gloss actions on the
                // SwiftUI container (matching the stacked itemLabel above).
                let prose = accessibleProse(rawProse, level: level, glosses: glosses, tapGloss: tapGloss)
                if !glosses.isEmpty {
                    // A glossed term's note opens over the word, so it never covers the prayer it
                    // explains (the web's `.gloss-note`); a tap elsewhere puts it away.
                    noted(prose, glosses, popoverBinding)
                        .padding(.leading, -spec.hang)
                } else {
                    // A sigil hung into the margin ("All:") takes the room it hangs into.
                    prose.padding(.leading, -spec.hang)
                }
            }
        }
    }

    @ViewBuilder
    private func accessibleProse(_ prose: Prose, level: AccessibilityHeadingLevel, glosses: [GlossView], tapGloss: ((Int, CGRect) -> Void)?) -> some View {
        if level == .unspecified {
            prose
        } else {
            let headed = prose
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(spoken(block))
                .accessibilityAddTraits(.isHeader)
                .heading(level)
            if glosses.isEmpty {
                headed
            } else {
                headed.accessibilityActions {
                    ForEach(Array(glosses.enumerated()), id: \.offset) { i, g in
                        Button("Explain “\(g.title)”") {
                            tapGloss?(i, .zero)
                        }
                    }
                }
            }
        }
    }

    /// `prose` with its glossed terms' note, the arrow on the card's bottom edge pointing down to
    /// the word (`glossRect`, in that Prose's own box); iOS may still place the card itself where
    /// the room above is short.
    private func noted<V: View>(_ prose: V, _ glosses: [GlossView], _ isPresented: Binding<Bool>) -> some View {
        prose.popover(isPresented: isPresented, attachmentAnchor: .rect(.rect(glossRect)), arrowEdge: .bottom) {
            if shownGloss < glosses.count {
                let g = glosses[shownGloss]
                NoteCard(title: g.title, note: g.note, acrostic: g.acrostic)
            }
        }
    }
}

/**
 * The app's one answer to "what does this mean?", as the web's `.gloss-note`, shown in the system's
 * popover: a card of the surface, a rubric term's heading in the rubric's red small caps over its
 * note in the text's ink, 19rem wide; an ordo mark's name alone (no heading), as wide as its words.
 */
struct NoteCard: View {
    let title: String
    let note: String
    var acrostic: AcrosticView? = nil
    @Environment(\.palette) private var p
    @Environment(\.metrics) private var m

    var body: some View {
        Group {
            if acrostic != nil {
                ViewThatFits(in: .vertical) {
                    content.fixedSize(horizontal: false, vertical: true)
                    ScrollView { content }
                }
            } else {
                content
            }
        }
        .presentationCompactAdaptation(.popover)
        .presentationBackground(p.surface)
    }

    private var content: some View {
        VStack(alignment: .leading, spacing: m.px(3.2)) {
            if !title.isEmpty {
                Text(title)
                    .font(Font(garamond(14.44 * m.type, smallCaps: true)))
                    .kerning(0.72 * m.type)
                    .foregroundStyle(p.rubric)
            }
            Text(note)
                .font(Font(garamond(15.2 * m.type)))
                .lineSpacing(3 * m.type)
                .foregroundStyle(p.text)
                .fixedSize(horizontal: title.isEmpty, vertical: true)
            if let acrostic {
                VStack(spacing: m.px(9.6)) {
                    Text(acrosticTitles(acrostic))
                        .lineSpacing(6 * m.type)
                        .fixedSize(horizontal: false, vertical: true)
                    Text(acrosticAnswer(acrostic))
                        .lineSpacing(3 * m.type)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .frame(maxWidth: .infinity)
                .multilineTextAlignment(.center)
                .padding(.top, m.px(6.4))
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(acrostic.spoken)
            }
        }
        .padding(.horizontal, m.px(14.4))
        .padding(.top, m.px(11.2))
        .padding(.bottom, m.px(12.8))
        .frame(width: title.isEmpty ? nil : m.px(304), alignment: .leading)
        .accessibilityElement(children: .combine)
    }

    private func acrosticTitles(_ acrostic: AcrosticView) -> AttributedString {
        var out = AttributedString()
        let bodyFont = Font(garamond(15.2 * m.type))
        let initialFont = Font(garamond(15.2 * 1.15 * m.type))
        for (idx, word) in acrostic.titles.enumerated() {
            if idx == 3 || idx == 5 {
                out += AttributedString("\n")
            } else if idx > 0 {
                var sep = AttributedString("\u{00A0}· ")
                sep.swiftUI.font = bodyFont
                sep.swiftUI.foregroundColor = p.muted
                out += sep
            }
            guard let first = word.first else { continue }
            var lead = AttributedString(String(first))
            lead.swiftUI.font = initialFont
            lead.swiftUI.foregroundColor = p.dark ? p.gold : Color(hex: 0x76561A)
            out += lead
            var rest = AttributedString(String(word.dropFirst()).replacingOccurrences(of: " ", with: "\u{00A0}"))
            rest.swiftUI.font = bodyFont
            rest.swiftUI.foregroundColor = p.text
            out += rest
        }
        return out
    }

    private func acrosticAnswer(_ acrostic: AcrosticView) -> AttributedString {
        var phrase = AttributedString(acrostic.phrase)
        phrase.swiftUI.font = Font(garamond(15.2 * m.type, italic: true))
        phrase.swiftUI.foregroundColor = p.text
        var tail = AttributedString(" — \(acrostic.translation)")
        tail.swiftUI.font = Font(garamond(15.2 * m.type))
        tail.swiftUI.foregroundColor = p.text
        return phrase + tail
    }
}

/// The web's `.hymn-verses` max-width, 28rem.
let hymnMax: CGFloat = 448

/// Slack on a hymn's column, so its longest line does not wrap on rounding. The web's `.hymn-line`
/// hang adds nothing to the column: its padding and negative text-indent cancel in `fit-content`.
private let hymnSlack: CGFloat = 1

/// Where a block is in an hour: its section, and its place there.
struct BlockAt: Hashable {
    let section: Int
    let block: Int
}

/**
 * Each hymn's column width, by the place of its stanzas: its longest metrical line, the opening
 * initial included, capped at 28rem. The web centres `.hymn-verses` on the same measure
 * (`width: fit-content`). A hymn is a run of stanzas, with any rubric or gap among them.
 */
func hymnColumns(_ sections: [SectionView], _ p: Palette, _ o: Ornament, _ m: Metrics) -> [BlockAt: CGFloat] {
    func width(_ t: NSAttributedString) -> CGFloat {
        CGFloat(CTLineGetTypographicBounds(CTLineCreateWithAttributedString(t), nil, nil, nil))
    }
    let style = Scale.verse
    func stanzaWidth(_ block: BlockView) -> CGFloat {
        let text = runs(block, style, color: p.text, p, m)
        let s = text.string as NSString
        var widest: CGFloat = 0
        var start = 0
        var i = 0
        for line in text.string.components(separatedBy: "\n") {
            let length = (line as NSString).length
            let piece = text.attributedSubstring(from: NSRange(location: start, length: length))
            var w = width(piece)
            if block.dropCap && i <= 1 && !line.trimmingCharacters(in: .whitespaces).isEmpty {
                // The initial stands beside the first two lines, which start at its fitted edges.
                let letter = String(line.trimmingCharacters(in: .whitespaces).prefix(1))
                let cap = initial(letter, style, o, m, adapt: .dropped)
                if i == 0 {
                    let after = line.drop { $0.isWhitespace }.dropFirst().drop { $0.isWhitespace }
                    let from = (line as NSString).length - (String(after) as NSString).length
                    w = width(piece.attributedSubstring(from: NSRange(location: from, length: length - from))) + cap.edge + cap.tuck
                } else {
                    w += cap.edge
                }
            }
            widest = max(widest, w)
            start += length + 1
            i += 1
            if start > s.length { break }
        }
        return widest
    }
    var out: [BlockAt: CGFloat] = [:]
    for (si, section) in sections.enumerated() {
        var run: [Int] = []
        var widest: CGFloat = 0
        func close() {
            let column = min((widest + m.px(hymnSlack)).rounded(.up), m.px(hymnMax))
            if widest > 0 { for b in run { out[BlockAt(section: si, block: b)] = column } }
            run = []
            widest = 0
        }
        for (bi, b) in section.blocks.enumerated() {
            switch b.kind {
            case .stanza:
                run.append(bi)
                widest = max(widest, stanzaWidth(b))
            // A hymn's rubric takes its column without widening it (the web's width: 0; min-width: 100%).
            case .hymnRubric:
                run.append(bi)
            case .rubric, .gap:
                break
            default:
                close()
            }
        }
        close()
    }
    return out
}

private let crossMark = "\u{E000}"

private extension String {
    func replacing(pattern: String, with template: String) -> String {
        replacingOccurrences(of: pattern, with: template, options: .regularExpression)
    }
}

/**
 * A block as VoiceOver says it: ℣ and ℟ named, the pointing marks (the mediant's * and the
 * flex †) turned to the pauses they mark, printed verse numbers left silent, and ✠ said as the
 * sign of the cross.
 */
func spoken(_ block: BlockView) -> String {
    var words = block.runs.map { run -> String in
        switch run.style {
        // The pause between half-verses, as the printed psalter's colon.
        case .mediant: return ": "
        case .cross: return crossMark
        case .break: return " "
        // A posture cue within a verse ("Sit.") is an aside to the words around it.
        case .posture: return " (\(run.text.trimmingCharacters(in: .whitespacesAndNewlines))) "
        default: return run.text
        }
    }.joined()
    words = words
        .replacingOccurrences(of: "✠", with: crossMark)
        .replacingOccurrences(of: "†", with: ", ")
        .replacingOccurrences(of: "·", with: ".")
        .replacingOccurrences(of: "℣.", with: "Versicle.").replacingOccurrences(of: "℟.", with: "Response.")
        .replacingOccurrences(of: "℣", with: "Versicle").replacingOccurrences(of: "℟", with: "Response")
        .replacing(pattern: "[\\s\\u00a0]+", with: " ")
        .replacing(pattern: "[,;:]?\\s*\(crossMark)\\s*", with: ", sign of the cross, ")
        // No pause doubled: a mark after punctuation, or a comma before it, gives way.
        .replacing(pattern: "([,.;:!?])\\s*[,:]", with: "$1")
        .replacing(pattern: ",\\s*([,.;:!?])", with: "$1")
        .replacing(pattern: " ([,.;:!?])", with: "$1")
        .trimmingCharacters(in: .whitespaces)
    if words.hasPrefix(", ") { words.removeFirst(2) }
    if words.hasSuffix(",") { words.removeLast() }
    if let first = words.first { words = first.uppercased() + words.dropFirst() }
    let marker: String
    switch block.kind {
    // The invitatory's unmarked repeats are said as the web says them, without the name.
    case .antiphon, .announcedAntiphon: marker = block.marker.isEmpty ? "" : "Antiphon."
    case .versicle, .response: marker = block.marker.replacingOccurrences(of: "℣.", with: "Versicle.").replacingOccurrences(of: "℟.", with: "Response.").replacingOccurrences(of: "℣", with: "Versicle").replacingOccurrences(of: "℟", with: "Response")
    case .verse: marker = ""
    case .score:
        let num = block.marker.trimmingCharacters(in: CharacterSet(charactersIn: ". "))
        marker = num.isEmpty ? "" : "Stanza \(num)."
    default: marker = block.marker
    }
    return [marker, words].filter { !$0.isEmpty }.joined(separator: " ")
}
