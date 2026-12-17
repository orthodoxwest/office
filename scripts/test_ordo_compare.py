#!/usr/bin/env python3
"""Focused tests for the ordo comparison parser and normalization."""

import importlib.util
import pathlib
import tempfile
import datetime
import unittest


SCRIPT = pathlib.Path(__file__).with_name("ordo-compare.py")
SPEC = importlib.util.spec_from_file_location("ordo_compare", SCRIPT)
ORDO_COMPARE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(ORDO_COMPARE)


class CommemorationComparisonTest(unittest.TestCase):
    def test_calendar_listing_is_separate_from_office_and_monastic_lines(self):
        with tempfile.TemporaryDirectory() as directory:
            path = pathlib.Path(directory) / "ordo.txt"
            path.write_text("""MAY
 19  Tue     Feria                                            w
           St Pudentiana, Virgin (com)
           Rogation Tuesday (Comm)
           Lauds   w · Ben. It behoved Christ to suffer
               Com. St Pudentiana, Virgin
""")
            day = ORDO_COMPARE.our_ordo_days(path)[5, 19]
            self.assertEqual(day["title"], "Feria")
            self.assertEqual(day["coms"], ["St Pudentiana, Virgin"])
            self.assertNotIn("monastic", day)

    def test_pdf_commemorations(self):
        cases = [
            ('Lauds W / Ppr. / Comm. Innocents (“These are they” & Col. 202) '
             '& Comm. Titus (“Well done” 3*; Col. 454) / No Suff.', ["Innocents", "Titus"]),
            ('Vespers V / Col. / Comm. Venantius (“O ye holy” 20*) '
             '& Pudentiana (“Come thou Bride” 4*) / No Comm. HC', ["Venantius", "Pudentiana"]),
            # Some pdftotext rows leave the outer parenthesis unbalanced; the
            # inner page-reference close still separates the items.
            ('Vespers W / Comm. Innocents (“These are they” (221; Col. 202) '
             '& Titus (“O thou priest” 3*; Col. 454) / No Suff.', ["Innocents", "Titus"]),
            # Stops before a positive suffrage and trailing rubrics.
            ('Lauds V / Comm. Walburga (“The kingdom” 4*) / Suff. (42f) '
             'Blessing & distribution of ashes (violet)', ["Walburga"]),
            # May 9, 2026: the second name is both unprefixed and abbreviated.
            ('Vespers / Comm. Gregory (\u201cO Teacher\u201d 35*; Col. 37*) '
             '/ Gordian &c. (\u201cLight perpetual\u201d 2*; Col. 526)/ Comm. HC (146f)', ["Gregory", "Gordian &c."]),
            ('Vespers / Comm. Gregory (\u201cO Teacher\u201d 35*; Col. 37*) '
             '/ Comm. Gordian &c. (\u201cLight perpetual\u201d 2*; Col. 526)/ Comm. HC (146f)', ["Gregory", "Gordian &c."]),
            ('Lauds / Comm. Comm. Walburga (\u201cThe kingdom\u201d 4*) / Suff.', ["Walburga"]),
            # The Holy Cross flag is not a name-column commemoration.
            ('Lauds / Comm. HC (“O Cross” 12*) / No Suff.', []),
            # Explicit "No Comm." is distinct from an unparsed row (None).
            ("Lauds / No Comm. / No Suff.", []),
            ("Lauds / Ppr. / No Suff.", None),
            (None, None),
            # An ordinary slot is never inferred to be a commemoration.
            ('Lauds / Ben. Ant. \u201cThe Lord\u201d / Col. (371)', None),
            ('Vespers / Ant. (\u201cThe Lord\u201d 2*; Col. suppl.)', None),
            ('Lauds / Polycarp (32)', None),
            ('Lauds / Polycarp (\u201cHe that hateth\u201d 1*)', None),
        ]
        # Printed appointments without a Comm. prefix: 2026 ordo pp. 32, 37,
        # 56, 61. In particular, the HC flag must not hide the preceding name.
        for name, quotation, ending in [
            ("Polycarp", "He that hateth", "Suff. (42f)"),
            ("Martyrs", "For theirs", "Suff. (145f)"),
            ("Soter & Caius", "Daughters of Jerusalem", "Comm. HC (43)"),
            ("Boniface", "O thou Priest", "No Comm. HC"),
        ]:
            cases.append((f'Lauds W / Col. (371) / {name} (\u201c{quotation}\u201d 2*; Col. suppl.) / {ending}', [name]))
        for section, expected in cases:
            with self.subTest(section=section):
                self.assertEqual(ORDO_COMPARE.pdf_commemorations(section), expected)

    def test_normalizes_style_and_abbreviations(self):
        pairs = [
            ("St Sylvester, Bishop & Confessor", "St. Sylvester I, Pope"),
            ("Ss Peter & Paul, App.", "Ss. Peter and Paul, Apostles"),
            ("Sun.", "IV Sunday after Pentecost"),
            ("Fer.", "Friday after Lent III"),
            ("Oct.", "Day IV within the Octave of Easter"),
            ("Khashas", "Ss Nicholas & Habib Khasha, Martyrs"),
            ("Dorothea", "St Dorothy, Virgin & Martyr"),
            ("Alexius", "St Alexis Toth, Priest & Confessor"),
            ("Fer.", "IV Sunday of Advent"),
            ("Sun.", "Monday after Advent IV"),
            ("Sa- turinus", "St Saturninus, Bishop & Martyr"),
            ("Mechiades", "St Melchiades, Bishop & Martyr"),
            ("Tibertius &c.", "Ss Tiburtius & Susanna, Martyrs"),
            ("St Savior", "Dedication of the Basilica of St Saviour"),
            ("Alexan- der &c.", "Ss. Alexander, Eventius & Theodulus, Martyrs"),
            ("BVM", "Saturday Office of the B.V.M."),
            ("BMV", "Saturday Office of the B.V.M."),
            ("B.V.M.", "Saturday Office of the BVM"),
            ("B.M.V.", "Saturday Office of the BVM"),
        ]
        for printed, ours in pairs:
            with self.subTest(printed=printed, ours=ours):
                self.assertGreaterEqual(
                    ORDO_COMPARE.commemoration_similarity(printed, ours), 0.6
                )

        self.assertLess(
            ORDO_COMPARE.commemoration_similarity("BVM", "Annunciation of the B.V.M."),
            0.6,
        )
        self.assertLess(ORDO_COMPARE.commemoration_similarity("Sun.", "Monday after Advent III"), 0.6)

    def test_reports_missing_and_extra_names(self):
        missing, extra = ORDO_COMPARE.match_commemorations(
            ["Titus", "Innocents"],
            ["St. Titus, Bishop & Confessor", "St. Paul, Apostle"],
        )
        self.assertEqual(missing, ["Innocents"])
        self.assertEqual(extra, ["St. Paul, Apostle"])

    def test_bvm_shorthand_uses_the_printed_feast_context(self):
        section = 'Vespers / Comm. BVM ("O ever blessed"; Col. 665) / No Suff.'
        title = "The Presentation of the B.V.M.                 Gd\nSt Gelasius M"
        self.assertEqual(ORDO_COMPARE.pdf_commemorations(section, title),
                         ["The Presentation of the B.V.M."])
        for title in ("", "Holy Guardian Angels                 Gd", "St Mary Magdalene",
                      "Solemnity of St Joseph, Spouse of the Blessed Virgin Mary",
                      "St Anne, Mother of the B.V.M."):
            self.assertEqual(ORDO_COMPARE.pdf_commemorations(section, title), ["BVM"])
        names = ORDO_COMPARE.pdf_commemorations(section, "The Most Holy Name of Mary")
        self.assertEqual(ORDO_COMPARE.match_commemorations(names, ["Presentation of the B.V.M."]),
                         (["The Most Holy Name of Mary"], ["Presentation of the B.V.M."]))


class ReferenceParsingTest(unittest.TestCase):
    def test_octave_weekday_names_preserve_day_and_season(self):
        for number, weekday in zip(("II", "III", "IV", "V", "VI", "VII"),
                                   ("Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday")):
            for season in ("Easter", "Pentecost"):
                numbered = f"Day {number} within the Octave of {season}"
                named = f"{weekday} in Easter Week" if season == "Easter" else f"Ember {weekday} in Pentecost"
                self.assertTrue(ORDO_COMPARE.calendar_titles_match(numbered, named))
                self.assertTrue(ORDO_COMPARE.calendar_titles_match(numbered, f"{weekday} within the Octave of {season}"))
                self.assertFalse(ORDO_COMPARE.calendar_titles_match(numbered, "Feria"))
        self.assertTrue(ORDO_COMPARE.calendar_titles_match("EASTER MONDAY", "Monday in Easter Week"))
        self.assertTrue(ORDO_COMPARE.calendar_titles_match("EASTER TUESDAY", "Tuesday in Easter Week"))
        self.assertTrue(ORDO_COMPARE.calendar_titles_match(
            "Day VII within the Octave of Easter", "Saturday before Low Sunday (Sabbato in Albis)"))
        self.assertFalse(ORDO_COMPARE.calendar_titles_match(
            "Day IV within the Octave of Easter", "Friday in Easter Week"))
        self.assertFalse(ORDO_COMPARE.calendar_titles_match(
            "Day IV within the Octave of Easter", "Ember Wednesday in Pentecost"))

    def parse(self, text, year=None):
        with tempfile.TemporaryDirectory() as directory:
            path = pathlib.Path(directory) / "reference.txt"
            path.write_text(text)
            return ORDO_COMPARE.pdf_days(path, year=year)

    def test_december_typo_and_next_year_boundary(self):
        # Synthetic offices exercise the layout without embedding a book page.
        text = "Pro Anno Domini MMXXVI\n" + "\n".join(ORDO_COMPARE.MONTHS) + "\n"
        for day in range(1, 24):
            weekday = datetime.date(2026, 12, day).strftime("%a")
            text += f"{day} {weekday} Feria\nHours Preces\nVespers / II of prec. / No Comm.\n"
        text += ("23 Thu Vigil of the Nativity of Our Lord    V1\n"
                 "Hours No Preces\nVespers / I of fol. / No Comm.\n")
        for day in range(25, 32):
            weekday = datetime.date(2026, 12, day).strftime("%a")
            text += f"{day} {weekday} Feast\nVespers / No Comm.\n"
        text += "JANUARY\n1 Fri Next year\nVespers / Comm. Somebody\nAppendix\n"
        days = self.parse(text)
        self.assertEqual(len(days), 31)
        self.assertIn("Hours Preces", days[12, 23]["Hours"])
        self.assertIn("Hours No Preces", days[12, 24]["Hours"])
        self.assertEqual(days[12, 31]["Vespers"], "Vespers / No Comm.")
        self.assertNotIn((12, 24), self.parse(text, year=2025))

    def test_default_office_excludes_optional_scope_and_page_furniture(self):
        text = ("JANUARY\n1 Thu Feria\n"
                "Lauds / Comm. HC\n    25\n\fJANUARY\nP\n"
                "Announcements Remembrances Seasonal Notes\nA table\n"
                "2 Fri Feast\nHours Preces // Solemnity: No Preces\n"
                "Vespers / Suff. // Solem-\nnity: No Suff.\n")
        days = self.parse(text)
        self.assertEqual(ORDO_COMPARE.pdf_commemorations(days[1, 1]["Lauds"]), [])
        self.assertEqual(days[1, 2]["Hours"], "Hours Preces")
        self.assertEqual(days[1, 2]["Vespers"], "Vespers / Suff.")

    def test_recovers_title_above_date(self):
        days = self.parse("JANUARY\n1 Thu A feast\nVespers / No Comm.\n"
                          "     Day II within the Octave    Sd\n2 Fri\nLauds / No Comm.\n")
        self.assertEqual(ORDO_COMPARE.clean_title(days[1, 2][""]), "Day II within the Octave")
        self.assertNotIn("Day II", days[1, 1]["Vespers"])

    def test_normalization_does_not_hide_special_feria(self):
        self.assertTrue(ORDO_COMPARE.is_ferial("L§ Feria"))
        self.assertFalse(ORDO_COMPARE.is_ferial("Friday after the Octave of Ascension"))
        self.assertEqual(ORDO_COMPARE.clean_title("Lord's Feast"), "Lord's Feast")

    def test_unclosed_quote_and_extraneous_parenthesis(self):
        for text in ['Vespers / Mag. Ant. “The king (123) / Col. Another',
                     'Vespers / Mag. Ant. (“The king” (123) / Col. Another']:
            self.assertEqual(ORDO_COMPARE.antiphon_incipit(text, "Mag"), "The king")

    def test_incipit_matching(self):
        for printed, ours, expected in [
            ("He remem- bered", "He remembered his mercy", True),
            ("Ask…a much longer fragment", "Ask now", False),
            # A leading "O" interjection is ignored on one side, compared on both.
            ("King of glory", "O King of glory, * thou Lord of Sabaoth, who triumphing to-day", True),
            ("O King of glory", "King of glory, thou Lord of Sabaoth", True),
            ("O Teacher right excellent", "O Teacher right excellent, * O light of Holy Church", True),
            ("O right excellent Teacher", "O Teacher right excellent, * O light of Holy Church", False),
            ("When Elizabeth", "When Elisabeth * heard the salutation of Mary", True),
            ("Come, Bride of Christ", "All generations shall call me blessed", False),
        ]:
            with self.subTest(printed=printed):
                self.assertEqual(ORDO_COMPARE.incipit_matches(printed, ours), expected)

    def test_slash_ampersand_commemoration_and_specific_matching(self):
        names = ORDO_COMPARE.pdf_commemorations(
            'Vespers / Comm. Oct. (“Today” 123) / & Damasus (“Well done” 4*) / No Suff.')
        self.assertEqual(names, ["Oct.", "Damasus"])
        self.assertEqual(ORDO_COMPARE.pdf_commemorations(
            'Vespers / Comm. Oct. (“All they” 228; Col. 225) &. Hyginus (“This is” 1*) / No Suff.'),
            ["Oct.", "Hyginus"])
        self.assertEqual(ORDO_COMPARE.match_commemorations(
            ["Oct.", "Sun."], ["Sunday within the Nativity Octave"]), (["Oct."], []))
        self.assertEqual(ORDO_COMPARE.match_commemorations(
            ["Oct.", "Sun."], ["Sunday within the Nativity Octave", "Day IV within the Nativity Octave"]), ([], []))


class CollectCitationTest(unittest.TestCase):
    def test_collect_citation(self):
        items = ORDO_COMPARE.pdf_commemoration_items(
            'Lauds G / Comm. Ignatius (“He that hateth,” & Col. 22*) & Bridget '
            '(“The kingdom of Heaven” 4*; Col. 468) & Paul (“I will liken” 4*; Col. “We be- seech” 45*) '
            '& Brothers &c. (“The very hairs” 2*; Col. suppl.) / No Suff.')
        cites = [ORDO_COMPARE.collect_citation(part) for _, part in items]
        self.assertEqual(cites, [("22*", ""), ("468", ""), ("45*", "We be- seech"), None])

    def test_collect_citation_forms(self):
        cases = {
            'Col. “Grant”, 22*': ("22*", "Grant"),
            'Col. (“We beseech” 45*)': ("45*", "We beseech"),
            'Col., 549': ("549", ""),
            'Col. (MD 559)': ("559", ""),
            'Col. only (MD p. 22*)': ("22*", ""),
            'Col. p. (450)': ("450", ""),
            '& Col. 639f)': ("639-640", ""),
            'Col. 194ff': ("194-196", ""),
        }
        for text, want in cases.items():
            self.assertEqual(ORDO_COMPARE.collect_citation(text), want, text)
        self.assertIsNone(ORDO_COMPARE.collect_citation("Epistle Col. 3:12-17"))
        self.assertIsNone(ORDO_COMPARE.collect_citation("Col. suppl."))

    def test_page_cites(self):
        self.assertTrue(ORDO_COMPARE.page_cites("640", "639-640"))
        self.assertTrue(ORDO_COMPARE.page_cites("277, 278", "277-278"))
        self.assertFalse(ORDO_COMPARE.page_cites("641", "639-640"))
        self.assertTrue(ORDO_COMPARE.page_cites("480–481", "481"))
        self.assertTrue(ORDO_COMPARE.page_cites("66*, 67*", "67*"))
        self.assertFalse(ORDO_COMPARE.page_cites("22*", "22"))
        self.assertFalse(ORDO_COMPARE.page_cites("26*", "27*"))
        self.assertFalse(ORDO_COMPARE.page_cites("", "450"))

    def test_incipit_agrees(self):
        self.assertTrue(ORDO_COMPARE.incipit_agrees("We be- seech", "We beseech thee, O Lord"))
        self.assertTrue(ORDO_COMPARE.incipit_agrees("", "Anything"))
        self.assertFalse(ORDO_COMPARE.incipit_agrees("O God", "Almighty God, mercifully look"))

    def test_pairs_keep_generic_names_apart(self):
        # "Martyrs" must not take the single martyr matched by name (2026-02-03).
        pairs = ORDO_COMPARE.pair_commemorations(
            ["Joseph", "Martyrs"], ["St Joseph of Aleppo, Martyr", "The New Martyrs of Russia"])
        self.assertEqual(pairs, {0: 0, 1: 1})


class MatinsComparisonTest(unittest.TestCase):
    def test_lesson_counts(self):
        cases = [
            ("Matins Ppr. Off. / XII Lessons (150f; 195-200)", "12"),
            ("Matins Fri. Off. (72-82) / III Lessons from Fri. (247)", "3"),
            ("Matins Mon. Off. (24-39) / Short Lesson (33) / Chp. &c. (39)", "1"),
            # Counts given only by the line's structure.
            ("Matins Fer. Off. / Invit. & Hymn for Martyr (MBM, p. 127*) / Lessons I & II "
             "from Thu. / Vita for Les- son III / II Nocturn (MBM, p. 127*)", "3"),
            ("Matins Fer. Off. / Invit. & Hymn for Conf. (MBM, p. 129*) / I Nocturn from "
             "Vita / Resp. (MBM, p. 129*) / II Nocturn (MBM, p. 130*)", "1"),
            ("Matins Sat. Off. BVM (121*) / Fer. Ps. (82-94) / I Nocturn: May Lesson (123*) "
             "/ Resp. (121*) / II Nocturn: Chp (94) / Col. (122*)", "1"),
            ("Matins Oct. Off. (217f) / I Nocturn: Ant. I (227) / Wed. Ps. (51-61) / "
             "Day II Lessons (230-1) / Wed. + (229)", "3"),
            ("Matins As on the Feast, except: / Nocturn II & III Lessons (541f)", "12"),
            # A vigil's responsory "from Nocturn III" does not make twelve lessons.
            ("Matins III Lessons / Sat. Ps. (82-94) / Lessons (48*) / Resp. from Nocturn III "
             "(546) / Chp. &c. (39)", "3"),
            ("Matins Off. of the Dead beginning with the Invitatory (MD 81*-99*)", "dead"),
            ("Matins As on the Feast (847f)", None),
            # A prose aside naming a lesson is not the day's count (2018, Octave of Epiphany).
            ("Matins As on Feast, except: / Noturn I Lessons I-IV from Sat. (Lesson III on Sat. "
             "divides into III & IV) / Nocturn III Lessons (238-240)", "12"),
            (None, None),
        ]
        for text, want in cases:
            with self.subTest(text=text):
                self.assertEqual(ORDO_COMPARE.pdf_matins_lessons(text), want)

    def test_self_contradicting_and_merged_lines_are_not_compared(self):
        ambrose = ("Matins III Lessons / m.t.v. / I Nocturn: Com. of Bp. Conf. (66*) / "
                   "Lessons i-vi & Resp. (109f) / III Nocturn: Ant. & Cant. (70*) / "
                   "Lessons ix-xii & Resp. (76*f) / Te Deum (22)")
        summer = ("Matins III Lessons / Invit. & Hymn for Bp. Conf. (129*) / Fri. Ps. (72-82) "
                  "/ I Noc- turn: Short Lesson from Vita")
        merged = "Matins Sun. Off. / XII Lessons / No Te Deum Matins Fer. Off. in Lent / III Lessons"
        for text in (ambrose, summer):
            self.assertTrue(ORDO_COMPARE.matins_contradiction(text))
            self.assertIsNone(ORDO_COMPARE.pdf_matins_lessons(text))
        self.assertIsNone(ORDO_COMPARE.pdf_matins_lessons(merged))
        self.assertIsNone(ORDO_COMPARE.pdf_matins_te_deum(merged))

    def test_te_deum(self):
        self.assertFalse(ORDO_COMPARE.pdf_matins_te_deum("Matins Sun. Off. / XII Lessons / No Te Deum"))
        self.assertTrue(ORDO_COMPARE.pdf_matins_te_deum("Matins Ppr. Off. / XII Lessons / Gospel / Te Deum"))
        self.assertIsNone(ORDO_COMPARE.pdf_matins_te_deum("Matins Ppr. Off. / XII Lessons"))

    def test_invitatory_families(self):
        read = ORDO_COMPARE.pdf_matins_invitatory
        self.assertEqual(read("Matins III Lessons / Invit. & Hymn for Bp. Conf. (129*) / Wed. Ps."),
                         ("confessor", True, None))
        self.assertEqual(read("Matins Fer. Off. / Invit. & Hymn (m.t.v.) for Bp. & Conf. (MBM, p. 129*)"),
                         ("confessor", True, None))
        self.assertEqual(read("Matins III Lessons / Invit. for Martyr (127*)"), ("martyr", False, None))
        self.assertEqual(read("Matins Ppr. Off. / Invit. & Hymn of Feast (150f)"), ("proper", True, 150))
        self.assertIsNone(read("Matins Sun. Off. / XII Lessons"))
        # A page of the Commons names its common; a season's page is kept to check the text.
        self.assertEqual(read("Matins XII Lessons / Invit. & Hymn (131*) / I Nocturn"), ("virgin", True, None))
        self.assertEqual(read("Matins III Lessons / Invit. (146) / Hymn (97)"), ("proper", False, 146))
        matches = ORDO_COMPARE.matins_family_matches
        self.assertTrue(matches("confessor", "ordinary/matins/invitatory-common-confessors"))
        self.assertTrue(matches("martyr", "ordinary/matins/hymn-common-martyr"))
        self.assertTrue(matches("proper", "ordinary/matins/invitatory-advent"))
        self.assertFalse(matches("proper", "ordinary/matins/invitatory-tuesday"))
        self.assertFalse(matches("martyr", "ordinary/matins/hymn-tuesday"))
        # Advent's invitatory is not the Vigil of the Nativity's (p. 146), nor the Paschal
        # ferias' Easter's (p. 399).
        self.assertTrue(matches("proper", "ordinary/matins/invitatory-advent", 97))
        self.assertFalse(matches("proper", "ordinary/matins/invitatory-advent", 146))
        self.assertFalse(matches("proper", "ordinary/matins/invitatory-paschal-feria", 399))
        # An unstarred proper page (769 Annunciation) is not answered by a Common/ordinary key.
        self.assertFalse(matches("proper", "ordinary/matins/invitatory-common-bvm", 769))
        self.assertTrue(matches("proper", "proper/annunciation/invitatory", 769))

    def test_findings_read_the_rubrics_columns(self):
        header = ("date\tcelebration\tlauds_preces\tlauds_suffrage\tlauds_comms\thours_preces"
                  "\tvespers_preces\tvespers_suffrage\tvespers_comms\tbenedictus_ant"
                  "\tmagnificat_ant\tlauds_comm_collects\tvespers_comm_collects\tmatins_lessons"
                  "\tmatins_te_deum\tmatins_invitatory\tmatins_hymn\n")
        row = ("2026-05-02\tSt Athanasius\tfalse\tfalse\t\tfalse\tfalse\tfalse\t\t\t\t\t\t1"
               "\tfalse\tordinary/matins/invitatory-common-confessors\tordinary/matins/hymn-common-confessor\n")
        with tempfile.TemporaryDirectory() as tmp:
            path = pathlib.Path(tmp) / "rubrics.tsv"
            path.write_text(header + row)
            ours = ORDO_COMPARE.read_rubrics(path)
        pdf = {(5, 2): {"Matins": "Matins III Lessons / Invit. & Hymn for Martyr (127*) / Fri. Ps."}}
        results = ORDO_COMPARE.matins_findings(pdf, ours)
        self.assertEqual(results["matins-lessons"][0], 1)
        self.assertEqual(results["matins-lessons"][1], [((5, 2), "I", "III", "St Athanasius")])
        self.assertEqual(results["matins-invitatory"][1], [((5, 2), "confessor", "martyr", "St Athanasius")])
        self.assertEqual(results["matins-hymn"][0], 1)
        self.assertEqual(results["matins-te-deum"][0], 0)


if __name__ == "__main__":
    unittest.main()
