---
name: Data platform in layers
kind: data
use: Explain or plan a data platform from the sources to the people who use the data
words: data platform, lakehouse, databricks, snowflake, fabric, medallion, bronze silver gold, data lake, data warehouse, data architecture, data pipeline, etl, data flow, unity catalog, raw data, cleaned data, layers, raw to report, analytics platform, reporting platform, ingestion, warehouse, dashboards from many sources
rows: Sources, Bronze, Silver, Gold, Used by | Who may see what, Kept running, Words | Start with
source: White, from common practice. Seen: https://docs.databricks.com/aws/en/lakehouse/medallion
licence: MIT
---
# Data platform: <company or team>
// Join only the layers, as in the last line. Arrows between single tables make it unreadable.
Sources (2 to 6):
  // Which systems, how often data comes, who owns each.
Bronze (1 to 3):
  // How each source gets here: connector, copy or mail. Kept as it came, so it can be read again.
Silver (1 to 4):
  // Cleaned, without duplicates, joined on the same keys.
Gold (1 to 4):
  // Ready for one business question each, with agreed numbers.
Used by (2 to 5):
  // Who uses it for what: reports, apps, AI.
Who may see what (2 to 5):
  // Who owns a table, who gives access, how personal data is hidden, where it is written down.
Kept running (2 to 5):
  // Test and production apart, what happens when data is late, wrong or does not match, alarms, limits on cost.
Start with (1 to 4, joined):
  // One use case from source to user first. Then what?
Words (optional):
  // For new people: each new word in one plain sentence.
Sources -> Bronze -> Silver -> Gold -> Used by
