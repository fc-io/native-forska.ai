# Welcome to Forska

Forska is an app for systematic analysis of any kind of data record using
LLMs. It's like putting scientists in a data center.

Forska can be used as a hyper-advanced deep research agent for finding drug
targets, for real-time generation of systematic reviews on any topic, for
finding and extracting data from internal databases, or for screening news
and social media. It supports plugins and can be modified to support data
extraction and analysis of any kind.

Compared to similar tools, Forska allows for the processing of millions of
records. Another important feature is that Forska is open source and nothing
about how Forska works is hidden. This puts you in control. You can pick what
AI models should be used and what system prompts to apply.

## Getting started

The 🔬 tab holds your project as rows, from the top down: each row takes
the records the row above it gives.

1. On the first row, click *Add Data Source* and switch on a source, such
   as Europe PMC PubMed Mirror.
2. On the AI Classifiers row, click *Add AI Classifier* and include the
   prompts that label the records against your criteria.
3. On the AI analysis row, click *Add AI analysis* and pick the *AI filter*,
   which keeps the records that meet your criteria.
4. Press play in the page's top left corner to run the rows.
5. Press `{}` in the top right corner to see the rows as JSON. Editing the
   JSON edits the rows.
6. Ask the agent in the left panel about what your project holds.

With PubMed, a study design classifier and the AI filter, the JSON reads:

```json
{
  "rows": [
    {
      "id": 1,
      "name": "1 Ascorbic Karolinska",
      "kind": "data_sources",
      "data_sources": [
        "/api/datasources/import/pubmed"
      ]
    },
    {
      "id": 2,
      "name": "2 Retinol Uppsala",
      "kind": "ai_classifier",
      "prompts": [
        "4530d7df-19f1-42ad-8d60-7d2e6498c29a"
      ]
    },
    {
      "id": 3,
      "name": "3 Niacin Oxford",
      "kind": "ai_analysis",
      "analysis": "ai_filter"
    }
  ]
}
```
