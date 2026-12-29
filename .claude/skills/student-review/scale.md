# The Cambridge English Scale

How the skill turns raw marks into a level. Researched on 2026-12-29 from
Cambridge's own documents (sources below).

## How it changed

| Period | How the result was given | C1 (Grade C) | Grade B | Grade A (C2) |
|---|---|---|---|---|
| 2008–2014 | a standardised score 0–100 for the whole exam | 60 | 75 | 80 |
| 2015–2018 | the Cambridge English Scale, 142–210, per skill; the overall score is their average | 180 | 193 | 200 |
| 2019 | the exam renamed C1 Advanced; the conversion table unchanged | 180 | 193 | 200 |
| 2026 | the Statement of Results factsheet: the same bands, lowest reported 142 | 180 | 193 | 200 |

The pattern has held for more than fifteen years: **about 60% of the marks
is C1, about 85% is C2**. In 2015 only the packaging changed.

## C1 Advanced: raw mark to scale

Cambridge's table for practice tests, identical in the 2015 and 2019
editions. `scripts/scale.py` holds the same points.

| Paper (max) | 142 | 160 (B2) | 180 (C1) | 200 (C2) | 210 |
|---|---|---|---|---|---|
| Reading (50) | 17 | 23 | 32 (64%) | 43 (86%) | 50 |
| Use of English (28) | 8 | 11 | 16 (57%) | 23 (82%) | 28 |
| Writing (40) | 10 | 16 | 24 (60%) | 34 (85%) | 40 |
| Listening (30) | 11 | 13 | 18 (60%) | 26 (87%) | 30 |
| Speaking (75) | 17 | 30 | 45 (60%) | 66 (88%) | — |

Reading at 210 is assumed to be the full 50 marks: the table stops at 200.

## Caveats, said on every page

- Cambridge publishes only these points. Between two of them the skill
  interpolates in a straight line, as third-party calculators do.
- Cambridge calls ±3 around a boundary borderline: 177–183 for C1.
- Our tests are not official Cambridge practice tests, so a level is
  approximate.
- Without Speaking, the overall score is the average of four papers.
- A paper below 142 has no score on the scale; in the average it counts
  as 142.
- Rounding follows Cambridge: a whole score per paper, then the average
  of those, rounded half up.

## Sources

- [Converting Cambridge English: Advanced practice test scores (Cambridge, 2015)](https://www.cambridgeenglish.org/pt/Images/225857-converting-cambridge-english-advanced-practice-test-scores.pdf)
- [Converting practice test scores to Cambridge English Scale scores (UCLES 2019)](https://www.cambridgeenglish.org/jp/Images/210434-converting-practice-test-scores-to-cambridge-english-scale-scores.pdf)
- [C1 Advanced Statement of Results factsheet (2026)](https://www.cambridgeenglish.org/images/664448-c1-statement-of-results-factsheet.pdf)
- [CAE: Understanding your Statement of Results (UCLES 2013)](https://www.cambridgeenglish.org/images/24914-cae-understanding-statement-of-results.pdf)
- [C1 Advanced Handbook for teachers: the Writing assessment scale](https://www.cambridgeenglish.org/images/167804-c1-advanced-handbook.pdf)
- [Cambridge English Scale (Wikipedia)](https://en.wikipedia.org/wiki/Cambridge_English_Scale)
