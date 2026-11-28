-- How the exam is shown (PRD 005): `paper` = the whole paper on one page
-- (astraJLPT reader), `focus` = one question per screen with a numbered
-- navigator (LyraPhi's exam layout). Can be switched while taking the exam.
ALTER TABLE exam_sessions ADD COLUMN view TEXT NOT NULL DEFAULT 'paper';
