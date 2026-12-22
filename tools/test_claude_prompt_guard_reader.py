import re
import unittest

import claude_prompt_guard as guard


class SnapshotReaderTests(unittest.TestCase):
    predicate = b'function isSnapshot(row){return row.type==="attachment"&&row.attachment.type==="prompt_snapshot"}'

    def reader(self, expression, stamped=False):
        condition = b'||snapshot.cppHeronGuard!==1' if stamped else b''
        return (self.predicate + b'function read(rows){let snapshot=' + expression
                + b'.findLast(isSnapshot)?.attachment;if(snapshot===void 0'
                + condition + b')return;return snapshot}')

    def test_direct_and_filtered_inputs_keep_the_original_prefix(self):
        for expression in [b'rows', b'filtered(rows,"prompt_snapshot")']:
            for stamped in [False, True]:
                match = guard.snapshot_reader(self.reader(expression, stamped))
                self.assertIsNotNone(match)
                self.assertIn(expression + b'.findLast(isSnapshot)', match[1])
                self.assertEqual(match[3], b'snapshot')

    def test_foreign_inputs_and_attachment_types_are_rejected(self):
        for expression in [b'other', b'filtered(other,"prompt_snapshot")',
                           b'filtered(rows,"model")', b'filtered(rows', b'rows,"prompt_snapshot")']:
            self.assertIsNone(guard.snapshot_reader(self.reader(expression)))

    def test_duplicate_readers_are_rejected(self):
        with self.assertRaises(ValueError):
            guard.snapshot_reader(self.reader(b'rows') + self.reader(b'filtered(rows,"prompt_snapshot")'))

    def test_dollar_identifiers_preserve_reader_bindings(self):
        source = self.reader(b'filtered(rows,"prompt_snapshot")')
        for name in [b'isSnapshot', b'row', b'rows', b'read', b'snapshot', b'filtered']:
            source = re.sub(rb'\b' + name + rb'\b', lambda match: b'$' + match[0] + b'$', source)
        self.assertIsNotNone(guard.snapshot_reader(source))
        self.assertIsNone(guard.snapshot_reader(source.replace(b'if($snapshot$===', b'if($other$===')))


class HeronGetterTests(unittest.TestCase):
    getter = (
        b'function get(){let value=client()?.tengu_heron_brook;'
        b'if(typeof value==="string"&&value.trim()!=="")'
        b'return{value:value.trim(),fromClientData:!0};'
        b'let fallback=config("tengu_heron_brook","");'
        b'if(fallback.trim()!=="")return{value:fallback.trim(),fromClientData:!1};return null}'
    )

    def test_dollar_identifiers_match_the_complete_getter(self):
        for prefix, suffix in [(b'', b''), (b'$', b''), (b'', b'$'), (b'v$', b's')]:
            with self.subTest(prefix=prefix, suffix=suffix):
                source = self.getter
                for name in [b'get', b'client', b'config', b'value', b'fallback']:
                    source = re.sub(rb'\b' + name + rb'\b(?!:)', lambda match: prefix + match[0] + suffix, source)
                match = guard.GETTER.fullmatch(source)
                self.assertIsNotNone(match)
                self.assertEqual(match[1], prefix + b'get' + suffix)

    def test_getter_bindings_and_field_names_must_agree(self):
        for old, new in [(b'value.trim()', b'other.trim()'),
                         (b'if(fallback.trim()', b'if(other.trim()'),
                         (b'tengu_heron_brook', b'tengu_other')]:
            self.assertIsNone(guard.GETTER.search(self.getter.replace(old, new)))

    def test_dollar_identifiers_preserve_the_entire_registration(self):
        for call in [b'', b'$getter$()']:
            source = b'$register$("heron_brook",()=>$read$(' + call + b')??$fallback$($model$,$options$))'
            self.assertEqual(guard.SECTION.findall(source), [source])


if __name__ == '__main__':
    unittest.main()
