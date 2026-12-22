---
title: Mocon Skill Builder
sdk: docker
app_port: 7860
---

The worker behind the [Mocon Skill wrapping site](https://mocon.cc/prepared/) uses Qwen3.5-2B Q4 and a read-only Time and GNU date inventory. The site sends a source ZIP to an authenticated endpoint. The worker checks proposed operations against the tool contracts and runs sample calls before returning a preview ZIP.

To deploy, use this directory as the Docker build context and add four files from the Mocon repository.

| Copy from | Destination |
| --- | --- |
| `prepared/prepare.py` | `prepare.py` |
| `prepared/run.py` | `run.py` |
| `api/skill-wrap.py` | `skill-wrap.py` |
| `prepared/skill-bridges/datefmt-lite/mocon-prepared/date_mcp.py` | `date_mcp.py` |

Set `MOCON_SKILL_BUILD_TOKEN` as a secret on the worker and the website. Set the website's `MOCON_SKILL_BUILD_URL` to the worker HTTPS URL followed by `/build`. A GET to the worker root reports readiness.
