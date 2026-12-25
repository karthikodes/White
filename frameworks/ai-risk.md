---
name: AI risk check (NIST AI RMF)
kind: risk
use: Think through what an AI system could do wrong, how to test and limit it, and who decides
words: ai risk, ai governance, nist ai rmf, responsible ai, ai policy, ai act, what could go wrong with ai, use ai, chatbot, llm, ai to answer customers, ai agent, trustworthy ai, iso 42001, harms, ai harms, failure modes, bias, hallucination, facial recognition, hiring screener, ai decisions, final say, let ai decide, automated decisions, machine learning risk
rows: What it does | What could go wrong | How we test, Who decides | If it happens anyway, Go or not
source: White, after the NIST AI Risk Management Framework 1.0 and its Generative AI Profile, https://www.nist.gov/itl/ai-risk-management-framework (public domain in the US)
licence: MIT
---
# AI risk check: <system>
// A help for thinking, not a proof of following any rule.
What it does (2 to 5):
  // Map: for whom, with which data, whose model. What may it do alone, and what never?
What could go wrong (8 to 14, joined):
  // Map and manage: 4 to 7 risks, each on one line with an arrow to what we do about it. First what is special in this trade, such as safety or law. Then wrong but convincing answers, private data, unfair treatment, texts that trick it, people trusting it blindly, the supplier failing.
  ! <what happens to whom>, <how likely, how bad> -> <what stops it, or makes it small>
How we test (2 to 5):
  // Measure: which real cases, which number is good enough, before the start and every month?
Who decides (3 to 6):
  // Govern: one name each for the start, for changes, for switching off and for complaints. When does a person take over, and how does one reach them?
If it happens anyway (2+):
  // Who is told, how it is put right for the person, how it is switched off, what is written down.
Go or not (1):
  = <Start with X, so many cases for so many weeks, stop if Y>
