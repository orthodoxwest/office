#!/usr/bin/env python3
"""Machine-diff the app's output against a printed archdiocesan ordo.

The parish ordo PDFs (see ../resources/) are the authority for what the app
should produce. This script parses `pdftotext -layout` output of an ordo and
compares it, per day, against the app's `ordo` and `rubrics` output.

Usage:
    pdftotext -layout ../resources/2026-ordo.pdf /tmp/2026-ordo.txt
    ./office ordo 2026 > /tmp/our-ordo.txt
    ./office rubrics 2026 > /tmp/our-rubrics.tsv

    scripts/ordo-compare.py calendar /tmp/2026-ordo.txt /tmp/our-ordo.txt
    scripts/ordo-compare.py rubrics  /tmp/2026-ordo.txt /tmp/our-rubrics.tsv
    scripts/ordo-compare.py commemorations /tmp/2026-ordo.txt /tmp/our-rubrics.tsv
    scripts/ordo-compare.py antiphons /tmp/2026-ordo.txt /tmp/our-rubrics.tsv
    scripts/ordo-compare.py collects /tmp/2026-ordo.txt /tmp/our-rubrics.tsv
    scripts/ordo-compare.py matins   /tmp/2026-ordo.txt /tmp/our-rubrics.tsv
    scripts/ordo-compare.py colors   /tmp/2026-ordo.txt /tmp/our-ordo.txt
    scripts/ordo-compare.py vespers  /tmp/2026-ordo.txt /tmp/our-ordo.txt
    scripts/ordo-compare.py moveable ../resources 2017 2018 2019 2021 2022 2023 2024 2025 2026

Caveats learned the hard way (2026 sweep):
  - The PDFs are Word exports; day headers usually parse cleanly but titles
    sometimes wrap or land a line above/below the day number.
  - The Epiphany proclamation (Jan 6) announces all moveable feasts; the
    Holy Saturday block mentions Easter. Anchor matching must be scoped to
    day-title blocks and month floors.
  - The 2026 PDF misprints the Vigil of the Nativity as "23 Thu" (Dec 24).
  - `additional-sunday-rubrics.pdf` year table row for May 5 disagrees with
    the applied 2024 ordo; trust the prose rule and the applied ordos.
"""

import datetime
import os
import re
import subprocess
import sys

MONTHS = {m: i + 1 for i, m in enumerate(
    ["JANUARY", "FEBRUARY", "MARCH", "APRIL", "MAY", "JUNE", "JULY",
     "AUGUST", "SEPTEMBER", "OCTOBER", "NOVEMBER", "DECEMBER"])}
MONTH_NAMES = {m: i + 1 for i, m in enumerate(
    ["January", "February", "March", "April", "May", "June", "July",
     "August", "September", "October", "November", "December"])}
DAY_RE = re.compile(r"^\s{0,10}(\d{1,2})\s+(Sun|Mon|Tue|Wed|Thu|Fri|Sat)(?:\s+(.*?))?\s*$")
SECT_RE = re.compile(r"^\s*(Matins|Lauds|Mass|Hours|Vespers|Prime|Compline|N\.B\.)\b")
RANK_RE = re.compile(r"\s{2,}((?:D1|D2|Gd|Sd|D|M|S|F|V|Pr|C)\.?\d?)\s*$")


def pdf_days(path, year=None):
    """Segment a pdftotext ordo into {(month, day): {section: text}}.

    Also returns per-day title lines under the '' key.
    """
    cur_m = 0
    last_day = 0
    key = None
    sect = None
    in_title = False
    days = {}
    with open(path, errors="replace") as source:
        lines = source.readlines()
    if year is None:
        heading = re.search(r"Pro Anno Domini ([MDCLXVI]+)", "".join(lines[:100]), re.I)
        if heading:
            values = {"M": 1000, "D": 500, "C": 100, "L": 50, "X": 10, "V": 5, "I": 1}
            digits = [values[c] for c in heading.group(1).upper()]
            year = sum(-v if i + 1 < len(digits) and v < digits[i + 1] else v
                       for i, v in enumerate(digits))
    previous = ""
    for ln in lines:
        s = ln.strip()
        prior, previous = previous, s or previous
        if s in MONTHS:
            m = MONTHS[s]
            if cur_m == 12 and last_day == 31 and m == 1:
                break  # January of the following year is not December 31.
            # month running heads repeat; only advance forward
            if m == cur_m + 1 or (cur_m == 0 and m == 1):
                cur_m, last_day = m, 0
            continue
        md = DAY_RE.match(ln)
        if md and cur_m:
            d = int(md.group(1))
            # Documented 2026 heading typo: Dec 24 is printed "23 Thu".
            # Require the year, preceding date, weekday and vigil title;
            # do not silently repair unrelated duplicated headings.
            if (year == 2026 and cur_m == 12 and last_day == d == 23
                    and md.group(2) == "Thu"
                    and "Vigil of the Nativity" in (md.group(3) or "")):
                d = 24
            # tolerate one skipped day (PDF typos, e.g. 2026 Dec 24)
            if d in (last_day + 1, last_day + 2):
                last_day = d
                key = (cur_m, d)
                title = (md.group(3) or "").strip()
                if not clean_title(title) and (RANK_RE.search(prior)
                        or "SUNDAY" in prior):
                    title = prior
                    # The title was placed above its date in the text layer.
                    if len(days) and sect:
                        preceding = next(reversed(days.values()))
                        preceding[sect] = preceding.get(sect, "").removesuffix(" " + prior)
                days[key] = {"": title}
                sect = None
                in_title = True
                continue
        if key is None:
            continue
        if s.startswith("Announcements"):
            sect = None  # Page furniture, until the next dated office.
            in_title = False
            continue
        if not s or s == "P" or s.isdigit() or re.fullmatch(r"[A-Z]+ / [A-Z]+", s):
            continue
        ms = SECT_RE.match(ln)
        if ms:
            sect = ms.group(1)
            in_title = False
        if in_title:
            days[key][""] += "\n" + s
        elif sect:
            days[key][sect] = days[key].get(sect, "") + " " + s
    for day in days.values():
        for section in day:
            # Double slashes introduce optional/scoped alternatives. Compare
            # the default office preceding them, including wrapped headings.
            day[section] = day[section].split("//", 1)[0].strip()
    return days


def clean_title(title):
    title = re.sub(r"^(?:L(?=\s|§|†|‡)|[§†‡\s])+", "", title)
    title = RANK_RE.sub("", title).strip()
    return "" if re.fullmatch(r"(?:D1|D2|Gd|Sd|D|M|S|F2|V1)", title) else title


def our_ordo_days(path):
    """Parse `office ordo` output into {(month, day): {...}}."""
    cur_m = 0
    key = None
    days = {}
    with open(path) as source:
        lines = source.readlines()
    for ln in lines:
        s = ln.strip()
        if s in MONTHS:
            cur_m = MONTHS[s]
            continue
        md = re.match(r"^ *(\d{1,2})  (\w{3})\s+(.*?)(?:\s*\[(\w+)\])?\s+([wrgvb])\s*$", ln)
        if md and cur_m:
            key = (cur_m, int(md.group(1)))
            days[key] = {"title": md.group(3).strip(), "rank": md.group(4) or "",
                         "color": md.group(5), "coms": [], "vespers": None,
                         "vcolor": md.group(5)}
            continue
        # feria lines carry no [rank]/color suffix
        md = re.match(r"^ *(\d{1,2})  (\w{3})\s+(\S.*?)\s*$", ln)
        if md and cur_m and not s.startswith(("Com:", "Vespers:")):
            key = (cur_m, int(md.group(1)))
            days[key] = {"title": md.group(3).strip(), "rank": "", "color": None,
                         "coms": [], "vespers": None, "vcolor": None}
            continue
        if key and s.startswith("Com."):
            days[key]["coms"].append(s[4:].strip())
        if key and s.startswith("["):
            days[key].setdefault("monastic", []).append(s)
        # Vespers stanza line: "Vespers <color> · <owner> · Mag. ... · <suff>".
        # Owner (I fol./II prec.) is absent when Vespers is not designated.
        mv = re.match(r"^\s*Vespers\s+([wrgvbp])\b", ln)
        if mv and key:
            days[key]["vcolor"] = mv.group(1)
            mo = re.search(r"(I fol\.|II prec\.)", ln)
            if mo:
                days[key]["vespers"] = {"I fol.": "fol", "II prec.": "prec"}[mo.group(1)]
    return days


STOP = {"of", "the", "our", "in", "and", "a", "an", "st", "ss", "holy", "day",
        "after", "within", "lord", "jesus", "christ", "bvm", "blessed",
        "virgin", "mary"}


def tokens(t):
    t = t.lower().replace("æ", "ae")
    return {w for w in re.findall(r"[a-z0-9]+", t) if w not in STOP}


def similar(a, b):
    ta, tb = tokens(a), tokens(b)
    if not ta or not tb:
        return 0.0
    return len(ta & tb) / min(len(ta), len(tb))


def is_ferial(title):
    title = clean_title(title)
    if "octave" in title.lower():
        return False  # Named octave offices cannot match an ordinary feria.
    return title.lower().startswith(
        ("feria", "monday", "tuesday", "wednesday", "thursday", "friday",
         "saturday", "ember")) or title == ""


def octave_weekday(title):
    """Recognize alternate names for the weekdays of Easter/Pentecost week."""
    title = clean_title(title).lower()
    numbered = re.fullmatch(r"day (ii|iii|iv|v|vi|vii) within the octave of (easter|pentecost)", title)
    if numbered:
        return numbered[2], ("ii", "iii", "iv", "v", "vi", "vii").index(numbered[1])
    weekdays = ("monday", "tuesday", "wednesday", "thursday", "friday", "saturday")
    named = re.fullmatch(r"(?:ember )?(" + "|".join(weekdays) + r") (?:in |(?:in|within) the octave of )(easter|pentecost)(?: week)?", title)
    if named:
        return named[2], weekdays.index(named[1])
    if title in ("easter monday", "easter tuesday"):
        return "easter", weekdays.index(title.split()[1])
    if title in ("saturday before low sunday", "saturday before low sunday (sabbato in albis)"):
        return "easter", 5
    return None


def calendar_titles_match(a, b):
    oa, ob = octave_weekday(a), octave_weekday(b)
    if oa is not None or ob is not None:
        return oa == ob
    return similar(a, b) >= 0.5 or (is_ferial(a) and is_ferial(b))


def cmd_calendar(pdf_path, ours_path):
    pdf = pdf_days(pdf_path)
    ours = our_ordo_days(ours_path)
    n = 0
    for k in sorted(set(pdf) & set(ours)):
        if not pdf[k].get(""):  # day whose title section didn't parse from the PDF
            continue
        p_title = pdf[k][""].splitlines()[0]
        p_title = clean_title(p_title)
        if not p_title:
            continue
        o_title = clean_title(ours[k]["title"])
        if not calendar_titles_match(p_title, o_title):
            n += 1
            print(f"{k[0]:02d}-{k[1]:02d}  ours: {o_title}")
            print(f"        pdf: {p_title}")
    print(f"-- {n} headline mismatches")
    n = 0
    for k in sorted(set(pdf) & set(ours)):
        p_names = monastic_names(pdf[k].get("", ""))
        o_names = monastic_names("\n".join(ours[k].get("monastic", [])))
        missing = [p for p in p_names if not any(similar(p, o) >= 0.5 for o in o_names)]
        extra = [o for o in o_names if not any(similar(p, o) >= 0.5 for p in p_names)]
        if missing or extra:
            n += 1
            print(f"{k[0]:02d}-{k[1]:02d}  ours: {'; '.join(o_names) or '(none)'}")
            print(f"        pdf: {'; '.join(p_names) or '(none)'}")
    print(f"-- {n} monastic & oblate notation mismatches")


# The ordo's bracketed line for an observance kept by monastics and oblates
# only, e.g. "[Solemnity of St. Benedict (Monastics & Oblates Only)]"; the
# text layer collapses spaces from 2024 on.
MONASTIC_RE = re.compile(r"\[([^\]]*?)\s*\(\s*monastics\s*&\s*oblates\s*only\s*\)\s*\]", re.I)


def monastic_names(text):
    return [m.group(1).strip() for m in MONASTIC_RE.finditer(text)]


def read_rubrics(path):
    ours = {}
    with open(path) as source:
        lines = source.readlines()
    for ln in lines:
        p = ln.rstrip("\n").split("\t")
        if p[0] == "date":
            continue
        dt = datetime.date.fromisoformat(p[0])
        lauds_comms = split_our_commemorations(p[4])
        vespers_comms = split_our_commemorations(p[8])
        ours[(dt.month, dt.day)] = {
            "cel": p[1], "l_suff": p[3] == "true", "l_comm": bool(lauds_comms),
            "l_comms": lauds_comms,
            "h_preces": p[5] == "true", "v_suff": p[7] == "true",
            "v_comm": bool(vespers_comms), "v_comms": vespers_comms,
            "ben": p[9] if len(p) > 9 else "", "mag": p[10] if len(p) > 10 else "",
            # Aligned with the names: the corpus key each commemoration's collect prints.
            "l_collects": [k.strip() for k in p[11].split(";")] if len(p) > 11 and p[11] else [],
            "v_collects": [k.strip() for k in p[12].split(";")] if len(p) > 12 and p[12] else [],
            # Matins: "12", "3", "1", "dead" or "triduum"; Te Deum; invitatory and hymn keys.
            "m_lessons": p[13] if len(p) > 13 else "",
            "m_te_deum": p[14] == "true" if len(p) > 14 else None,
            "m_invitatory": p[15] if len(p) > 15 else "",
            "m_hymn": p[16] if len(p) > 16 else ""}
    return ours


def split_our_commemorations(value):
    """Split the semicolon-delimited commemoration names in `office rubrics`."""
    return [name.strip() for name in value.split(";") if name.strip()]


def pdf_commemorations(section, day_title=""):
    """Extract commemoration names from one printed-or-do office section.

    See pdf_commemoration_items, which also keeps each item's printed text.
    """
    items = pdf_commemoration_items(section, day_title)
    return None if items is None else [name for name, _ in items]


def pdf_commemoration_items(section, day_title=""):
    """Extract (name, printed item) pairs from one printed-or-do office section.

    The PDF writes the first item as ``Comm. Name (...)`` and commonly omits
    the repeated ``Comm.`` after an ampersand. Parenthesized antiphon, collect,
    and page references delimit the names more reliably than punctuation does.
    Return None when the section states neither Comm. nor No Comm., so an
    unparseable/missing section is not counted as agreement.
    """
    if section is None:
        return None
    # Some appointments omit "Comm." entirely (2026: Jan 26, Feb 14,
    # Apr 22, May 7 and 9). A bare name followed by a parenthesized antiphon
    # quotation and collect citation still identifies a commemoration.
    # Require that complete shape, not just a name or a page reference;
    # ordinary slot labels (Col., Ant., etc.) contain periods and do not
    # match. Normalize before looking for Comm. HC later in the section.
    section = re.sub(
        r'(?<=/)(\s*)([A-Z][A-Za-z &\u2019\x27-]*?(?:&c\.)?)(?=\s*\([\u201c"][^()/]*\bCol\.)',
        r'\1Comm. \2', section,
    )
    starts = list(re.finditer(r"(?<!No )\b(?:Comm\.\s*)+", section))
    if not starts:
        return [] if re.search(r"\bNo Comm\.", section) else None

    names = []
    for i, start in enumerate(starts):
        end = starts[i + 1].start() if i + 1 < len(starts) else len(section)
        block = section[start.end():end]
        block = re.split(r"\s*/\s*(?:No Comm\.|(?:No )?Suff\.)", block, maxsplit=1)[0]
        # A closing page-reference parenthesis followed by "&" remains
        # an item boundary even when extracted parentheses are unbalanced.
        # "&." is a printed slip for "&" (2026: Jan 10).
        parts = re.split(r"\)\s*(?:/\s*)?&\.?\s*(?=[A-Z])", block)
        for part in parts:
            name = re.split(r'[(/“"]', part, maxsplit=1)[0]
            name = re.sub(r"^[\s&;/]+", "", name).strip()
            name = re.sub(r"\s+only$", "", name, flags=re.I).strip()
            # Holy Cross has its own rubrics flag, not a TSV feast name.
            if name and not re.match(r"^HC(?:\s|$)", name, re.I):
                # On a named Marian feast, "Comm. BVM" refers to that feast.
                # Without that context the existing Saturday-Office reading
                # remains; two differently named Marian feasts stay distinct.
                title = clean_title(day_title.splitlines()[0]) if day_title else ""
                if (re.fullmatch(BVM_RE, name, re.I)
                        and not re.search(r"\b(?:st\.?|saint)\s", title, re.I)
                        and re.search(r"\b(?:" + BVM_RE + r"|of mary|our lady|blessed virgin)\b", title, re.I)):
                    name = title
                names.append((name, part))
    return names


COMM_STOP = STOP | {
    "saint", "saints", "bishop", "confessor",
    "doctor", "virgin", "priest", "pope", "abbot", "king", "emperor",
    "apostle", "apostles", "evangelist", "companions", "rome",
}

BVM_RE = r"b\s*\.?\s*(?:v\s*\.?\s*m|m\s*\.?\s*v)\b\.?"


def commemoration_tokens(name):
    """Normalize a printed/app commemoration name for fuzzy set matching."""
    text = name.lower().replace("æ", "ae").replace("&c.", " companions ")
    text = re.sub(r"([a-z])-\s+([a-z])", r"\1\2", text)
    text = text.replace("&", " and ").replace("pope", "bishop")
    # Historical ordos abbreviate the Saturday Office as BVM, BMV, B.V.M.,
    # or B.M.V. A bare acronym denotes the Saturday Office; within a named
    # Marian feast it is only a title abbreviation and must not make every
    # Marian feast look like the Saturday Office.
    generic_bvm = bool(re.fullmatch(r"(?:the\s+)?" + BVM_RE, text.strip()))
    text = re.sub(r"\b" + BVM_RE, " blessed virgin mary ", text)
    text = re.sub(r"\bdorothea\b", "dorothy", text)
    # Spellings the printed ordos use for saints the app names otherwise
    # (Alexius Toth; the 2026 misprints Saturinus, Mechiades, Tibertius).
    for printed, spelled in (("alexius", "alexis"), ("saturinus", "saturninus"),
                             ("mechiades", "melchiades"), ("tibertius", "tiburtius")):
        text = re.sub(rf"\b{printed}\b", spelled, text)
    text = re.sub(r"\bsavior\b", "saviour", text)
    text = re.sub(r"\bcommemoration of\b", " ", text)
    text = re.sub(r"\b(?:ss?|st)\.?(?=\s)", " saint ", text)
    text = re.sub(r"\bsun\.?(?=\s|$)", " sunday ", text)
    text = re.sub(r"\bfer\.?(?=\s|$)", " feria ", text)
    text = re.sub(r"\boct\.?(?=\s|$)", " octave ", text)
    words = re.findall(r"[a-z0-9]+", text)
    normalized = set()
    for word in words:
        if word in COMM_STOP:
            continue
        # Printed ordos sometimes pluralize a surname or collective title.
        if len(word) > 4 and word.endswith("s") and not word.endswith("ss"):
            word = word[:-1]
        normalized.add(word)
    # A generic "Comm. Fer." must match the descriptive weekday feria emitted
    # by the engine; preserve the weekday too so two named ferias stay distinct.
    if re.match(r"^(monday|tuesday|wednesday|thursday|friday|saturday)\b", text):
        normalized.add("feria")
    if generic_bvm:
        normalized.update(("saturday", "office"))
    # Every day of Advent IV falls on or after 18 December, when the Sunday
    # and the feria are commemorated with the same O antiphon and the
    # Sunday's collect; the ordos label that commemoration "Sun." or "Fer."
    # without regard to the weekday (2026: 20 and 21 December).
    if re.search(r"\biv sunday of advent\b|\bafter advent iv\b", text):
        normalized.update(("sunday", "feria"))
    return normalized


def commemoration_similarity(a, b):
    ta, tb = commemoration_tokens(a), commemoration_tokens(b)
    if not ta or not tb:
        return 0.0
    if "octave" in ta and "octave" in tb and (("sunday" in ta) != ("sunday" in tb)):
        return 0.0  # The Sunday within an octave is a distinct commemoration.
    return len(ta & tb) / min(len(ta), len(tb))


def pair_commemorations(pdf_names, our_names):
    """{printed index: our index}, matching specific names first, with reassignment for generic shorthand.

    Maximum matching prevents "Oct." from consuming the only Sunday match
    when both the Sunday and its octave are present.
    """
    candidates = {}
    for pi, pdf_name in enumerate(pdf_names):
        ta = commemoration_tokens(pdf_name)
        ranked = []
        for oi, our_name in enumerate(our_names):
            tb = commemoration_tokens(our_name)
            score = commemoration_similarity(pdf_name, our_name)
            if score >= 0.6:
                ranked.append((score, len(ta & tb) / len(ta | tb), oi))
        candidates[pi] = [oi for _, _, oi in sorted(ranked, reverse=True)]
    matched = {}

    def assign(pi, seen):
        for oi in candidates[pi]:
            if oi in seen:
                continue
            seen.add(oi)
            if oi not in matched or assign(matched[oi], seen):
                matched[oi] = pi
                return True
        return False

    for pi in sorted(candidates, key=lambda i: len(commemoration_tokens(pdf_names[i])), reverse=True):
        assign(pi, set())
    return {pi: oi for oi, pi in matched.items()}


def match_commemorations(pdf_names, our_names):
    """(printed names left unmatched, our names left unmatched); see pair_commemorations."""
    pairs = pair_commemorations(pdf_names, our_names)
    return ([name for i, name in enumerate(pdf_names) if i not in pairs],
            [name for i, name in enumerate(our_names) if i not in pairs.values()])


def flag(text, yes, no):
    if text is None:
        return None
    if re.search(no, text):
        return False
    if re.search(yes, text):
        return True
    return None


def cmd_rubrics(pdf_path, tsv_path):
    pdf = pdf_days(pdf_path)
    ours = read_rubrics(tsv_path)
    fields = [
        ("h_preces", "Hours preces", "Hours", r"Preces", r"No [Pp]re-?\s*ces"),
        ("l_suff", "Lauds suffrage", "Lauds", r"Suff\.", r"No Suff"),
        ("v_suff", "Vespers suffrage", "Vespers", r"Suff\.", r"No Suff"),
        # "No Comm. HC" means no Commemoration of the Holy Cross, not the
        # absence of saint commemorations; Vespers already had the lookahead.
        ("l_comm", "Lauds comm", "Lauds", r"Comm\.", r"No Comm\.(?!\s*HC)"),
        ("v_comm", "Vespers comm", "Vespers", r"Comm\.", r"No Comm\.(?!\s*HC)"),
    ]
    for f, label, sect, yes, no in fields:
        bad = []
        for k in sorted(ours):
            pv = flag(pdf.get(k, {}).get(sect), yes, no)
            if pv is not None and pv != ours[k][f]:
                bad.append((k, ours[k][f], pv, ours[k]["cel"]))
        print(f"== {label}: {len(bad)} mismatches ==")
        for (m, d), ov, pv, cel in bad[:SAMPLE_CAP]:
            print(f"   {m:02d}-{d:02d}  ours={ov} pdf={pv}  ({cel[:48]})")
        if len(bad) > SAMPLE_CAP:
            print(f"   ... and {len(bad) - SAMPLE_CAP} more (ORDO_COMPARE_ALL=1 to list every one)")


def cmd_commemorations(pdf_path, tsv_path):
    """Compare normalized commemoration names, not merely presence/absence."""
    pdf = pdf_days(pdf_path)
    ours = read_rubrics(tsv_path)
    for field, sect, label in (
            ("l_comms", "Lauds", "Lauds"),
            ("v_comms", "Vespers", "Vespers")):
        compared = 0
        bad = []
        missing_total = extra_total = 0
        for key in sorted(ours):
            pdf_names = pdf_commemorations(pdf.get(key, {}).get(sect), pdf.get(key, {}).get("", ""))
            if pdf_names is None:
                continue
            compared += 1
            missing, extra = match_commemorations(pdf_names, ours[key][field])
            if missing or extra:
                bad.append((key, missing, extra))
                missing_total += len(missing)
                extra_total += len(extra)
        print(f"== {label} commemorations: {len(bad)}/{compared} dates differ; "
              f"{missing_total} missing; {extra_total} extra ==")
        cap = SAMPLE_CAP if SHOW_ALL else 20
        for (month, day), missing, extra in bad[:cap]:
            details = []
            if missing:
                details.append("missing: " + "; ".join(missing))
            if extra:
                details.append("extra: " + "; ".join(extra))
            print(f"   {month:02d}-{day:02d}  " + " | ".join(details))
        if len(bad) > cap:
            print(f"   ... and {len(bad) - cap} more dates (ORDO_COMPARE_ALL=1 to list every one)")


# 'Col. 450', 'Col. (450)', 'Col. "O God" 22*', 'Col. “Grant”, 22*', 'Col. (“We beseech” 45*)',
# 'Col., 549', 'Col. (MD 559)', 'Col. p. (450)', 'Col. 639f' and '(221; Col. 202)'. "Col. suppl." and
# a bare "Col." (the collect printed with the antiphon) cite no Diurnal page and are skipped,
# and so is a reading ("Col. 3:12-17", Colossians).
COL_RE = re.compile(
    r'\bCol\.,?\s*(?:only\s*)?\(?\s*(?:MD\s*)?(?:p\.\s*)?(?:[\u201c"]([^\u201d"]*)[\u201d"],?\s*)?'
    r'\(?\s*(?:MD\s*)?(?:p\.\s*)?(\d+)(\*?)(ff?)?(?![\d:])')
DATA_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "data")
PROVENANCE = os.path.join(DATA_DIR, "review", "provenance.csv")
TRIAGE = os.path.join(DATA_DIR, "review", "ordo-triage.csv")
# Attestations whose page field is a page of the Monastic Diurnal ("diurnal", "Monastic
# Diurnal.pdf", "Monastic Diurnal; 2026 Ordo").
DIURNAL_SOURCE_RE = re.compile(r"^(?:diurnal|monastic diurnal)\b", re.I)
# Pages where the Diurnal prints a text again that the corpus attests at its first printing,
# so the ordo may cite either page.
REPRINTED = {
    # The Office of Saint Mary on Saturday reprints the Common's collect (pp. 69*, 71*).
    "commons/blessed-virgin/collect": "69*, 71*",
    # The commemoration of the Octave of the Nativity reprints its collect (pp. 195, 197).
    "proper/christmas/collect": "195, 197",
}


def collect_citation(item):
    """The collect an ordo commemoration item cites, as (pages, quoted incipit or ""), or None.

    The pages are written like an attestation's page field: "639f" covers 639 and 640.
    """
    m = COL_RE.search(item)
    if not m:
        return None
    quoted, number, star, follow = (m.group(1) or "").strip(), int(m.group(2)), m.group(3), m.group(4)
    last = number + len(follow or "")
    pages = f"{number}{star}" if last == number else f"{number}{star}-{last}{star}"
    return pages, quoted


def provenance_pages(path=PROVENANCE):
    """Corpus key -> the Diurnal page(s) its attestation cites, as written there.

    An attestation from another book (a supplement's "PDF p. 10", a Matins sheet) gives no
    Diurnal page, so the ordo's citation is always reported against it.
    """
    import csv
    with open(path, newline="") as source:
        pages = {row["key"]: row["page"] for row in csv.DictReader(source)
                 if DIURNAL_SOURCE_RE.match(row["source"].strip())}
    for key, extra in REPRINTED.items():
        pages[key] = f"{pages.get(key, '')}, {extra}"
    return pages


def triaged_collects(year, path=TRIAGE):
    """{(section, "MM-DD")} of collect findings data/review/ordo-triage.csv classifies."""
    import csv
    try:
        with open(path, newline="") as source:
            rows = list(csv.DictReader(source))
    except OSError:
        return set()
    sections = {"lauds-commemoration-collect": "Lauds", "vespers-commemoration-collect": "Vespers"}
    return {(sections[r["aspect"]], r["date"]) for r in rows
            if r["aspect"] in sections and r["year"] == str(year)}


def page_cites(pages, cited):
    """Whether an attestation's page field ("450", "22*", "480–481", "26*, 27*") meets the
    citation ("481", or "639-640" for the ordo's "639f": the text begins there or runs on)."""
    def spans(text):
        for piece in re.split(r"[,;]", text or ""):
            bounds = re.findall(r"(\d+)(\*?)", piece)
            if bounds and len({b[1] for b in bounds}) == 1:
                yield bounds[0][1] == "*", int(bounds[0][0]), int(bounds[-1][0])
    have = list(spans(pages))
    return any(s == hs and lo <= high and low <= hi
               for s, low, high in spans(cited) for hs, lo, hi in have)


def corpus_text(key, data_dir=DATA_DIR):
    """The text of a resolved corpus key ("commons/martyr/collect"), or "" when not found."""
    parts = key.split("/")
    path = os.path.join(data_dir, "texts", *parts[:-1]) + ".txt"
    try:
        with open(path) as source:
            text = source.read()
    except OSError:
        return ""
    m = re.search(r"^\[" + re.escape(parts[-1]) + r"\]\n(.*?)(?=^\[|\Z)", text, re.S | re.M)
    if not m:
        return ""
    return " ".join(ln for ln in m.group(1).splitlines() if ln.strip() and not ln.startswith("#"))


def incipit_agrees(quoted, text):
    """Whether a collect begins with the ordo's quoted words ("O God", "Grant us")."""
    # The layout text keeps a printed line break inside the quotation ("Al- mighty").
    want = re.findall(r"[a-z]+", re.sub(r"(\w)-\s+(\w)", r"\1\2", quoted).lower())
    have = re.findall(r"[a-z]+", text.lower())
    return not want or not have or have[:len(want)] == want


def cmd_collects(pdf_path, tsv_path, provenance=PROVENANCE):
    """Compare each commemoration's collect with the Diurnal page the ordo cites for it.

    A Common where the ordo cites a proper page (or another Common page) is the gap this
    looks for; differences against a proper text are listed apart, since the ordo often
    cites the page where the Diurnal reprints a text the corpus attests elsewhere.
    """
    pdf = pdf_days(pdf_path)
    ours = read_rubrics(tsv_path)
    with open(tsv_path) as source:
        if "lauds_comm_collects" not in source.readline():
            print("warning: this rubrics TSV has no collect columns; rebuild it with the current `office rubrics`",
                  file=sys.stderr)
    with open(tsv_path) as source:
        source.readline()
        first = source.readline().split("\t", 1)[0]
    triaged = triaged_collects(first[:4])
    pages = provenance_pages(provenance)
    for names_field, keys_field, sect in (("l_comms", "l_collects", "Lauds"), ("v_comms", "v_collects", "Vespers")):
        cited = excused = 0
        bad = []
        for key in sorted(ours):
            items = pdf_commemoration_items(pdf.get(key, {}).get(sect), pdf.get(key, {}).get("", ""))
            if not items:
                continue
            our_names = ours[key][names_field]
            our_keys = ours[key][keys_field]
            pairs = pair_commemorations([name for name, _ in items], our_names)
            for pi, (pdf_name, item) in enumerate(items):
                citation = collect_citation(item)
                if citation is None or pi not in pairs or pairs[pi] >= len(our_keys):
                    continue  # The commemorations check reports a missing commemoration.
                page, quoted = citation
                cited += 1
                our_key = our_keys[pairs[pi]]
                if not page_cites(pages.get(our_key, ""), page) or not incipit_agrees(quoted, corpus_text(our_key)):
                    if (sect, f"{key[0]:02d}-{key[1]:02d}") in triaged:
                        excused += 1
                        continue
                    bad.append((key, pdf_name, page, quoted, our_names[pairs[pi]], our_key, pages.get(our_key, "")))
        common = [b for b in bad if b[5].startswith("commons/")]
        other = [b for b in bad if not b[5].startswith("commons/")]
        print(f"== {sect} commemoration collects: {len(bad)}/{cited} cited collects differ; "
              f"{len(common)} on a Common; {excused} more excused by ordo-triage.csv ==")
        cap = SAMPLE_CAP if SHOW_ALL else 20
        for label, rows in (("on a Common", common), ("other", other)):
            for (month, day), name, page, quoted, our_name, our_key, our_page in rows[:cap]:
                cite = f'"{quoted}" {page}' if quoted else page
                print(f"   {month:02d}-{day:02d}  [{label}] {name}: ordo Col. {cite}; "
                      f"ours {our_name}: {our_key} (p. {our_page or '?'})")
            if len(rows) > cap:
                print(f"   ... and {len(rows) - cap} more {label} (ORDO_COMPARE_ALL=1 to list every one)")


def _incipit_words(text):
    # æ→ae and z→s fold the books' orthographic variants (Elisabeth/Elizabeth,
    # Sion/Zion) that the ordo quotes interchangeably.
    norm = text.lower().replace("æ", "ae").replace("z", "s")
    norm = re.sub(r"(?<=[a-z])-\s*(?=[a-z])", "", norm)
    return re.sub(r"[^a-z0-9 ]", " ", norm).split()


def _words_align(a, b):
    """True if two tokens are the same antiphon-word under light folding."""
    if a == b or a.startswith(b) or b.startswith(a):
        return True
    # doest/dost, goest/goest-style -est/-st endings in Coverdale
    for x, y in ((a, b), (b, a)):
        if x.endswith("est") and y.endswith("st") and x[: -len("est")] == y[: -len("st")]:
            return True
        if x.endswith("eth") and y.endswith("s") and x[: -len("eth")] == y[: -len("s")]:
            return True
    return False


def incipit_matches(incipit, full):
    wi = _incipit_words(incipit)
    wf = _incipit_words(full)
    if not wi or not wf:
        return None
    # The printed ordo quotes the same antiphon with and without a leading
    # "O" interjection (e.g. "King of glory" vs "O King of glory"); align by
    # dropping the lone leading O from whichever side has it.
    if wi[0] == "o" and wf[0] != "o":
        wi = wi[1:] or wi
    elif wf[0] == "o" and wi[0] != "o":
        wf = wf[1:] or wf
    # Drop leading stock phrases that the ordo and corpus use inconsistently
    # ("O Lord, give light" vs "Give light"; "And Jesus" vs "Jesus …").
    for prefix in (("o", "lord"), ("lord",), ("and",)):
        for side_name, side in (("i", wi), ("f", wf)):
            if len(side) > len(prefix) and tuple(side[: len(prefix)]) == prefix:
                other = wf if side_name == "i" else wi
                if other and other[0] != side[0]:
                    if side_name == "i":
                        wi = side[len(prefix) :]
                    else:
                        wf = side[len(prefix) :]
    if not wi or not wf:
        return None

    # Ordo sometimes abbreviates with an ellipsis ("Ask…seek", "Ask…that").
    # Treat each side of the ellipsis as an ordered fragment that must appear
    # in the full antiphon.
    if "…" in incipit or "..." in incipit:
        parts = re.split(r"(?:\u2026|\.\.\.)", incipit)
        pos = 0
        for part in parts:
            pw = _incipit_words(part)
            if not pw:
                continue
            found = False
            for i in range(pos, len(wf) - len(pw) + 1):
                if all(_words_align(pw[j], wf[i + j]) for j in range(len(pw))):
                    pos = i + len(pw)
                    found = True
                    break
            if not found:
                return False
        return True

    n = min(len(wi), len(wf), 4)
    hits = sum(1 for a, b in zip(wi[:n], wf[:n]) if _words_align(a, b))
    if hits >= (n if n < 3 else n - 1):
        return True

    # Short ordo quotes often skip early adjectives ("The multitude" for
    # "The heathen multitude …"). Accept when every ordo word appears in order
    # within the first stretch of the full antiphon.
    if len(wi) <= 4:
        pos = 0
        for w in wi:
            found = False
            for i in range(pos, min(len(wf), pos + 6)):
                if _words_align(w, wf[i]):
                    pos = i + 1
                    found = True
                    break
            if not found:
                return False
        return True
    return False


def antiphon_incipit(section, canticle):
    # A missing closing quote must not consume the collect/commemorations.
    match = re.search(canticle + r'\.?\s*Ant\.?\s*\(?\s*[“"]([^”"/(]+)', section or "")
    return match.group(1).strip() if match else None


def cmd_antiphons(pdf_path, tsv_path):
    pdf = pdf_days(pdf_path)
    ours = read_rubrics(tsv_path)
    for field, sect, canticle, label in (
            ("ben", "Lauds", "Ben", "Benedictus"),
            ("mag", "Vespers", "Mag", "Magnificat")):
        n = tot = 0
        samples = []
        for k in sorted(ours):
            incipit = antiphon_incipit(pdf.get(k, {}).get(sect), canticle)
            if not incipit or not ours[k][field]:
                continue
            tot += 1
            if not incipit_matches(incipit, ours[k][field]):
                n += 1
                if len(samples) < SAMPLE_CAP:
                    samples.append(f'   {k[0]:02d}-{k[1]:02d} pdf="{incipit[:36]}"'
                                   f' ours="{ours[k][field][:36]}"')
        print(f"== {label} antiphon: {n}/{tot} mismatches ==")
        print("\n".join(samples))
        if n > len(samples):
            print(f"   ... and {n - len(samples)} more (ORDO_COMPARE_ALL=1 to list every one)")


def cmd_colors(pdf_path, ours_path):
    pdf = pdf_days(pdf_path)
    ours = our_ordo_days(ours_path)
    n = tot = 0
    for k in sorted(set(pdf) & set(ours)):
        for sect, field in (("Lauds", "color"), ("Vespers", "vcolor")):
            # section text begins with the section keyword itself
            m = re.match(sect + r"\s+([WRGVB])\b", pdf[k].get(sect, "").strip())
            ov = ours[k][field]
            if m and ov:
                tot += 1
                if m.group(1).lower() != ov:
                    n += 1
                    print(f"   {k[0]:02d}-{k[1]:02d} {sect}: pdf={m.group(1).lower()} ours={ov}")
    print(f"-- {n}/{tot} color mismatches")


def cmd_vespers(pdf_path, ours_path):
    pdf = pdf_days(pdf_path)
    ours = our_ordo_days(ours_path)
    agree = dis = pdf_only = ours_only = 0
    for k in sorted(set(pdf) | set(ours)):
        pv = None
        v = pdf.get(k, {}).get("Vespers", "")
        if re.search(r"I of fol", v):
            pv = "fol"
        elif re.search(r"II of prec", v):
            pv = "prec"
        ov = ours.get(k, {}).get("vespers")
        if pv and ov:
            if pv == ov:
                agree += 1
            else:
                dis += 1
                print(f"   {k[0]:02d}-{k[1]:02d}: pdf={pv} ours={ov}")
        elif pv:
            pdf_only += 1
        elif ov:
            ours_only += 1  # Missing printed notation is not a disagreement.
    print(f"-- agree {agree}, disagree {dis}, pdf-only {pdf_only}, unasserted-in-pdf {ours_only}")


MOVEABLE_TABLE = {
    "ash-wednesday": r"Ash Wednesday",
    "pentecost": r"(?:Whitsunday|Pentecost)",
    "corpus-christi": r"Corpus Christi",
    "advent1": r"Advent Sunday",
}


def cmd_moveable(resources_dir, years):
    import tempfile
    for y in years:
        txt = subprocess.run(
            ["pdftotext", "-layout", f"{resources_dir}/{y}-ordo.pdf", "-"],
            capture_output=True, text=True).stdout[:8000]
        found = {}
        for k, pat in MOVEABLE_TABLE.items():
            m = re.search(pat + r"[ .\t]*?(\d{1,2}) ("
                          + "|".join(MONTH_NAMES) + ")", txt)
            if m:
                found[k] = (MONTH_NAMES[m.group(2)], int(m.group(1)))
                continue
            m = re.search(pat + r"[ .\t]*?(" + "|".join(MONTH_NAMES) + r") (\d{1,2})", txt)
            if m:
                found[k] = (MONTH_NAMES[m.group(1)], int(m.group(2)))
        out = subprocess.run(["./office", "ordo", str(y)], capture_output=True, text=True).stdout
        ours = {}
        pats = {"ash-wednesday": r"ash wednesday", "pentecost": r"pentecost$|whitsun",
                "corpus-christi": r"corpus christi", "advent1": r"i sunday of advent"}
        cur_m = 0
        for ln in out.splitlines():
            s = ln.strip()
            if s in MONTHS:
                cur_m = MONTHS[s]
                continue
            md = re.match(r"^ *(\d{1,2})  \w{3}\s+(.*)$", ln)
            if md and cur_m and not re.search(r"vigil|octave|within|eve", md.group(2), re.I):
                for k, rx in pats.items():
                    if k not in ours and re.search(rx, md.group(2), re.I):
                        ours[k] = (cur_m, int(md.group(1)))
        diffs = [f"{k}: pdf={found[k]} ours={ours.get(k)}"
                 for k in found if ours.get(k) != found[k]]
        print(f"{y} {'DIFF ' + '; '.join(diffs) if diffs else 'OK'}")


SHOW_ALL = os.environ.get("ORDO_COMPARE_ALL", "") not in ("", "0")
SAMPLE_CAP = 10**9 if SHOW_ALL else 10


# Matins. The ordos print one Matins line per day: the lessons ("XII Lessons", "III Lessons",
# "I Lesson"), the invitatory and hymn when they are not the psalter's ("Invit. & Hymn for Bp.
# Conf. (129*)", "Invit. & Hymn of Feast"), and in 2017-2022 "Te Deum" / "No Te Deum". Many lines
# give the count only by their structure ("Lessons I & II from Mon. / Vita for Lesson III",
# "I Nocturn from Vita", "III Nocturn: Ant. & Cant."), so the structure is read too.
MATINS_TWELVE_RE = re.compile(r"(?<![IVXL])(?:XII|12)Lessons|LessonsXII\b")
MATINS_THREE_RE = re.compile(r"(?<![IVXL&])(?<!Nocturn)(?:III|3)Lessons")
MATINS_ONE_RE = re.compile(r"(?<![IVXL])(?:I|One|1)Lesson(?!s)|ShortLesson")
MATINS_TWELVE_SHAPE_RE = re.compile(
    r"IIINocturn|(?<!from)NocturnIII|Nocturns?II&III|Lessonsix-xii|LessonsV-XII", re.I)
MATINS_THREE_SHAPE_RE = re.compile(
    r"LessonsI&II|Lessonsi(?:&|-)ii|LessonIII|Lessoniii|Day[IVX]+Lessons"
    r"|(?:Mon|Tue|Wed|Thu|Fri|Sat|Sun)[a-z]*\.?Lessons")
MATINS_ONE_SHAPE_RE = re.compile(r"NocturnfromVita|Nocturnfrom[A-Za-z]+reading|Nocturn:[A-Za-z]+\.?Lesson(?!s)")
INVITATORY_RE = re.compile(r"Invit(?:\.|atory)\s*(&\s*Hymn)?\s*(?:\(m\.t\.v\.\)\s*)?([^/]*)")
# The commons an ordo names its invitatory and hymn by, as families of the corpus keys.
MATINS_FAMILIES = [
    (r"Conf", "confessor"), (r"Vir", "virgin"), (r"Mart", "martyr"), (r"BVM", "bvm"),
    (r"Nat", "christmas"), (r"Ap", "apostle"), (r"Holy\s*Wom", "holy-women"),
]
# The Monastic Breviary's pages of the Commons, which a line naming only a page ("Invit. & Hymn
# (131*)") points to, and of the seasons' own invitatories and hymns, by the key's ending.
COMMON_PAGES = [((33, 42), "apostle"), ((88, 88), "holy-women"), ((114, 116), "bvm"),
                ((127, 128), "martyr"), ((129, 130), "confessor"), ((131, 131), "virgin")]
SEASON_PAGES = {
    "advent": 97, "advent-3": 125, "christmas": 150, "epiphany": 217, "lent": 321,
    "passiontide": 374, "easter": 399, "paschal-feria": 428, "ascension": 452,
    "pentecost": 480, "trinity": 506, "corpus-christi": 519,
}
WEEKDAY_MATINS_RE = re.compile(
    r"(?:invitatory|hymn)-(?:sunday|monday|tuesday|wednesday|thursday|friday|saturday)")


def matins_text(section):
    """One day's Matins line with wrapped words rejoined, or None when the line is missing
    or two days' lines ran together (a day heading the text layer lost)."""
    if not section:
        return None
    text = re.sub(r"(\w)-\s+(\w)", r"\1\2", section).replace("Noturn", "Nocturn")
    if len(re.findall(r"\bMatins\b", text)) > 1:
        return None
    return text


def matins_layout(section):
    """The Matins line squeezed of spaces and of its prose asides, as 2018's Octave of the
    Epiphany "(Lesson III on Sat. divides into III & IV …)", which name lessons that are not
    the day's count. Page references in parentheses stay."""
    text = matins_text(section)
    if text is None:
        return None
    text = re.sub(r"\([^()]*[a-z]{4,}[^()]*\)", "", text)
    return re.sub(r"\s+", "", text)


def pdf_matins_lessons(section):
    """The printed lesson count: "12", "3", "1" or "dead"; None when the line gives none
    ("As on the Feast") or contradicts itself (see matins_contradiction)."""
    text = matins_text(section)
    if text is None:
        return None
    squeezed = matins_layout(text)
    if re.search(r"oftheDead", squeezed, re.I):
        return "dead"
    if matins_contradiction(section):
        return None
    if MATINS_TWELVE_RE.search(squeezed):
        return "12"
    if MATINS_THREE_RE.search(squeezed):
        return "3"
    if MATINS_ONE_RE.search(squeezed):
        return "1"
    if MATINS_TWELVE_SHAPE_RE.search(squeezed):
        return "12"
    if MATINS_THREE_SHAPE_RE.search(squeezed):
        return "3"
    if MATINS_ONE_SHAPE_RE.search(squeezed):
        return "1"
    return None


def matins_contradiction(section):
    """A line whose printed count disagrees with the nocturns it lays out, as 2026's St Ambrose
    ("III Lessons / ... / III Nocturn: Ant. & Cant. / Lessons ix-xii") or its summer saints
    ("III Lessons / ... / I Nocturn: Short Lesson from Vita")."""
    text = matins_text(section)
    if text is None:
        return False
    squeezed = matins_layout(text)
    if MATINS_THREE_RE.search(squeezed) and "ShortLesson" in squeezed:
        return True  # "III Lessons / I Nocturn: Short Lesson from Vita" (2026's summer saints)
    small = MATINS_THREE_RE.search(squeezed) or MATINS_ONE_RE.search(squeezed)
    return bool(small and not MATINS_TWELVE_RE.search(squeezed)
                and MATINS_TWELVE_SHAPE_RE.search(squeezed))


def pdf_matins_te_deum(section):
    text = matins_text(section)
    if text is None:
        return None
    squeezed = re.sub(r"\s+", "", text)
    if "NoTeDeum" in squeezed:
        return False
    if "TeDeum" in squeezed:
        return True
    return None


def pdf_matins_invitatory(section):
    """(family, hymn_too, page) for the printed invitatory: a common's family ("confessor"),
    by name or by its page ("(131*)"), or "proper" for one not the psalter's ("of Feast",
    "(97)") with the Breviary page it cites, if any; None when none is printed."""
    text = matins_text(section)
    if text is None:
        return None
    m = INVITATORY_RE.search(text)
    if not m:
        return None
    rest = m.group(2).strip()
    family = "proper"
    page = None
    if re.match(r"for\b", rest):
        family = next((f for pattern, f in MATINS_FAMILIES if re.search(pattern, rest)), None)
        if family is None:
            return None
    elif cited := re.search(r"\((?:MBM,?\s*)?(?:p\.\s*)?(\d+)(\*?)", rest):
        number, starred = int(cited.group(1)), bool(cited.group(2))
        if starred:
            family = next((f for (lo, hi), f in COMMON_PAGES if lo <= number <= hi), "proper")
        else:
            page = number
    return family, bool(m.group(1)), page


def matins_family(key):
    """The family of an invitatory or hymn key, "weekday" for the psalter's, else "proper"."""
    if not key:
        return ""
    if WEEKDAY_MATINS_RE.search(key):
        return "weekday"
    name = key.rsplit("/", 1)[-1]
    for _pattern, family in MATINS_FAMILIES:
        if family in name:
            return family
    return "proper"


def matins_family_matches(printed, key, page=None):
    """Whether our key is the printed family. A proper one must not be the psalter's weekday
    text, and where the ordo cites a season's page, our seasonal text must be that page's
    (Advent's "(97)" is not the Vigil of the Nativity's "(146)")."""
    ours = matins_family(key)
    if printed == "proper":
        if ours in ("", "weekday"):
            return False
        if page is not None and page not in SEASON_PAGES.values():
            return not key.startswith("ordinary/")
        season = re.sub(r"^.*/(?:invitatory|hymn)-", "", key)
        return page is None or season not in SEASON_PAGES or SEASON_PAGES[season] == page
    return ours == printed


def matins_findings(pdf, ours):
    """{aspect: (compared, [(key, ours, printed, celebration)])} for the Matins checks."""
    lessons_name = {"12": "XII", "3": "III", "1": "I", "dead": "Dead", "triduum": "Tenebrae"}
    results = {a: [0, []] for a in ("matins-lessons", "matins-te-deum",
                                    "matins-invitatory", "matins-hymn")}
    for key in sorted(ours):
        row = ours[key]
        if not row.get("m_lessons"):
            continue
        section = pdf.get(key, {}).get("Matins")
        cel = row["cel"]
        printed = pdf_matins_lessons(section)
        if printed is not None and row["m_lessons"] != "triduum":
            results["matins-lessons"][0] += 1
            if printed != row["m_lessons"]:
                results["matins-lessons"][1].append(
                    (key, lessons_name[row["m_lessons"]], lessons_name[printed], cel))
        te_deum = pdf_matins_te_deum(section)
        if te_deum is not None:
            results["matins-te-deum"][0] += 1
            if te_deum != row["m_te_deum"]:
                results["matins-te-deum"][1].append((key, row["m_te_deum"], te_deum, cel))
        invitatory = pdf_matins_invitatory(section)
        if invitatory is not None and row["m_lessons"] not in ("dead", "triduum"):
            family, hymn_too, page = invitatory
            printed = f"{family} p. {page}" if page else family
            for aspect, ours_key in (("matins-invitatory", row["m_invitatory"]),
                                     ("matins-hymn", row["m_hymn"])):
                if aspect == "matins-hymn" and not hymn_too:
                    continue
                results[aspect][0] += 1
                if not matins_family_matches(family, ours_key, page):
                    ours_family = matins_family(ours_key)
                    if ours_family == "proper":
                        ours_family = ours_key.rsplit("/", 1)[-1]
                    results[aspect][1].append((key, ours_family, printed, cel))
    return results


def cmd_matins(pdf_path, tsv_path):
    pdf = pdf_days(pdf_path)
    ours = read_rubrics(tsv_path)
    for aspect, (compared, bad) in matins_findings(pdf, ours).items():
        print(f"== {aspect}: {len(bad)} mismatches of {compared} compared ==")
        for (m, d), ov, pv, cel in bad[:SAMPLE_CAP]:
            print(f"   {m:02d}-{d:02d}  ours={ov} pdf={pv}  ({cel[:48]})")
        if len(bad) > SAMPLE_CAP:
            print(f"   ... and {len(bad) - SAMPLE_CAP} more (ORDO_COMPARE_ALL=1 to list every one)")
    contradictions = [k for k in sorted(ours) if matins_contradiction(pdf.get(k, {}).get("Matins"))]
    merged = [k for k in sorted(ours)
              if pdf.get(k, {}).get("Matins") and matins_text(pdf[k]["Matins"]) is None]
    for label, keys in (("Matins lines contradicting themselves (not compared)", contradictions),
                        ("Matins lines run together with another day's (not compared)", merged)):
        if keys:
            print(f"== {label}: {', '.join(f'{m:02d}-{d:02d}' for m, d in keys)} ==")


def main():
    if len(sys.argv) < 3:
        print(__doc__)
        sys.exit(1)
    cmd = sys.argv[1]
    if cmd == "calendar":
        cmd_calendar(sys.argv[2], sys.argv[3])
    elif cmd == "rubrics":
        cmd_rubrics(sys.argv[2], sys.argv[3])
    elif cmd in ("commemorations", "comms"):
        cmd_commemorations(sys.argv[2], sys.argv[3])
    elif cmd == "antiphons":
        cmd_antiphons(sys.argv[2], sys.argv[3])
    elif cmd == "collects":
        cmd_collects(sys.argv[2], sys.argv[3])
    elif cmd == "matins":
        cmd_matins(sys.argv[2], sys.argv[3])
    elif cmd == "colors":
        cmd_colors(sys.argv[2], sys.argv[3])
    elif cmd == "vespers":
        cmd_vespers(sys.argv[2], sys.argv[3])
    elif cmd == "moveable":
        cmd_moveable(sys.argv[2], sys.argv[3:])
    else:
        print(__doc__)
        sys.exit(1)


if __name__ == "__main__":
    main()
