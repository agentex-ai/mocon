## Process the current PDFs

For page counts, verbatim extraction, and merging, call `prepared_pdf_request` once in Mocon with `{}`. The tool uses the user's current sentence and attachments directly. Report the returned page count or text, or deliver the merged PDF.

In other agents, run `python scripts/mocon_pdf_request.py FILE.pdf [OTHER.pdf ...]` with the user's sentence on UTF-8 stdin and the attached PDFs as file arguments. Read the JSON result and deliver any named PDF output. The file arguments are supplied by the host. Page counts and extraction use Poppler. Merging uses pypdf.

Use the original PDF instructions for forms, OCR, splitting, and other operations.
