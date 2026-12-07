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


if __name__ == '__main__':
    unittest.main()
