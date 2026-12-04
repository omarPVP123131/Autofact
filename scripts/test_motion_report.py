#!/usr/bin/env python3
"""Regression: the HTML report must render data as semantic HTML, not raw Markdown."""
import re
import unittest
from html.parser import HTMLParser
from motion_report_html import document_start, document_end

class Structure(HTMLParser):
    def __init__(self):
        super().__init__(); self.tags=[]; self.text=[]; self.ids=[]
    def handle_starttag(self, tag, attrs):
        self.tags.append(tag)
        self.ids.extend(v for k,v in attrs if k=='id')
    def handle_data(self, data):self.text.append(data)

class ReportTests(unittest.TestCase):
    def report(self):
        checks={k:{'passed':v,'checks':v}for k,v in [('rust-linux',243),('rust-wine',246),('estados-linux',9),('estados-wine',9),('partida-linux',31),('partida-wine',31)]}
        return document_start(3.532095,3.665260,3.77,checks)+'</section><section><details><summary>Registro original</summary><pre>{"example": 1}</pre></details>'+document_end()
    def test_semantic_sections_table_and_no_literal_markdown(self):
        s=self.report();p=Structure();p.feed(s)
        self.assertEqual(p.tags.count('h1'),1)
        self.assertGreaterEqual(p.tags.count('h2'),6)
        self.assertEqual(p.tags.count('table'),1)
        self.assertGreaterEqual(p.tags.count('li'),7)
        self.assertEqual(p.tags.count('pre'),1) # only a genuine technical record
        self.assertNotRegex('\n'.join(p.text),r'(?m)^#{1,6}\s')
        self.assertNotIn('**',s);self.assertNotIn('`',s)
        self.assertEqual(len(p.ids),len(set(p.ids)))
    def test_numbers_limits_and_self_contained_document(self):
        s=self.report()
        for value in ['243','246','31','3.5321','3.6653','+3.77','6,5 %','No se declara cerrada']:
            self.assertIn(value,s)
        self.assertNotRegex(s,r'<(?:script|link)\b')
        self.assertIn('name="viewport"',s)
        self.assertTrue(s.endswith('</html>'))

if __name__=='__main__':unittest.main()
