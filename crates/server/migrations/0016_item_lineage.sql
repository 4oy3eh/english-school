-- Which item of an earlier version an item is a copy of (step 3.3c2), so
-- "Add this answer to the key" finds the question of a student's answer in
-- the exam's draft: a draft copies every item with new ids.

-- The item the copies descend from: the first of the line, kept by every
-- copy of a version. NULL: the item is the first itself (imported, added in
-- the editor, or copied before this migration). Read as
-- `COALESCE(lineage, id)`, and compared only within one exam: a copy of an
-- exam keeps it too. Not a foreign key: it is only compared.
ALTER TABLE exam_items ADD COLUMN lineage bigint;
